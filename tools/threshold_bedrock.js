// Bedrock players at linked doorways, with the Threshold plugin on, on a running Flint server (offline mode, a new flat
// world, rcon on):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/threshold_bedrock.js <port> <rcon port> [rcon password]
// Two scripted clients read every packet but draw nothing: how it looks needs a real device (the test "Threshold" in
// the Test Bench).
const bedrock = require('bedrock-protocol')
const net = require('net')
const [port, rport, rpass] = [+process.argv[2], +process.argv[3], process.argv[4] || 'x']
const sleep = ms => new Promise(r => setTimeout(r, ms))
let bad = 0
const text = v => JSON.stringify(v, (k, x) => typeof x === 'bigint' ? String(x) : x)
const check = (what, ok, got) => { if (!ok) bad++; console.log(ok ? 'PASS' : 'FAIL', what, ok ? '' : (text(got) || '').slice(0, 900)) }

function rcon() {
  const s = net.connect(rport, '127.0.0.1'), waiting = new Map()
  let buf = Buffer.alloc(0), next = 1
  s.on('data', d => {
    buf = Buffer.concat([buf, d])
    while (buf.length >= 4 && buf.length >= 4 + buf.readInt32LE(0)) {
      const n = buf.readInt32LE(0), w = waiting.get(buf.readInt32LE(4))
      waiting.delete(buf.readInt32LE(4))
      if (w) w(buf.slice(12, 2 + n).toString())
      buf = buf.slice(4 + n)
    }
  })
  const send = (type, line) => new Promise(resolve => {
    const id = next++, body = Buffer.from(line), b = Buffer.alloc(14 + body.length)
    b.writeInt32LE(10 + body.length, 0); b.writeInt32LE(id, 4); b.writeInt32LE(type, 8); body.copy(b, 12)
    waiting.set(id, resolve); s.write(b)
  })
  return send(3, rpass).then(() => ({ cmd: c => send(2, c), end: () => s.end() }))
}

async function player(name) {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: name, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const me = { c, at: null, others: new Map(), things: new Map(), blocks: new Map(), dimensions: 0, moves: [], packets: {} }
  const cell = p => `${p.x} ${p.y} ${p.z}`
  c.on('packet', d => {
    const { name: n, params: p } = d.data
    me.packets[n] = (me.packets[n] || 0) + 1
    if (n === 'add_player') me.others.set(String(p.runtime_id), p)
    if (n === 'add_entity') me.things.set(String(p.runtime_id), { kind: p.entity_type, at: p.position })
    if (n === 'add_item_entity') me.things.set(String(p.runtime_entity_id), { kind: 'item', at: p.position })
    if (n === 'add_painting') me.things.set(String(p.runtime_entity_id), { kind: 'painting', at: p.position ?? p.coordinates })
    if (n === 'remove_entity') { me.things.delete(String(p.entity_id_self)); me.others.delete(String(p.entity_id_self)) }
    if (n === 'update_block' && p.layer === 0) me.blocks.set(cell(p.position), p.block_runtime_id)
    if (n === 'update_subchunk_blocks') for (const b of p.blocks) me.blocks.set(cell(b.position), b.runtime_id)
    // (As an Xbox does it: once the loading screen is over the player looks straight ahead.)
    if (n === 'change_dimension') {
      me.dimensions++
      setTimeout(() => { me.pitch = 0; c.queue('serverbound_loading_screen', { type: 2, loading_screen_id: p.loading_screen_id }) }, 200)
    }
  })
  // (The library does not know the newest layout of every packet.)
  c.on('error', e => { if (!/Read error/.test(e && e.message)) { bad++; console.log('ERR', e && e.message) } })
  c.once('start_game', p => { me.start = p; me.at = { ...p.player_position } })
  c.on('move_player', p => { if (me.start && String(p.runtime_id) === String(me.start.runtime_entity_id)) { if (p.mode !== 'rotation') me.at = { ...p.position }; me.yaw = p.yaw; me.pitch = p.pitch; me.moves.push(p) } })
  await new Promise((resolve, reject) => { c.once('spawn', resolve); setTimeout(() => reject(new Error('no spawn after 20 s')), 20000) })
  c.queue('set_local_player_as_initialized', { runtime_entity_id: me.start.runtime_entity_id })
  let tick = 1000n
  me.yaw = 0
  me.pitch = 0
  me.step = { x: 0, z: 0 }
  const still = { x: 0, z: 0 }
  me.timer = setInterval(() => {
    const before = { ...me.at }
    me.at.x += me.step.x
    me.at.z += me.step.z
    c.queue('player_auth_input', {
      pitch: me.pitch, yaw: me.yaw, position: me.at, move_vector: still, head_yaw: me.yaw, input_data: ['vertical_collision'], input_mode: 'game_pad', play_mode: 'normal',
      interaction_model: 'crosshair', interact_rotation: still, tick: tick++, delta: { x: me.at.x - before.x, y: 0, z: me.at.z - before.z }, transaction: undefined, item_stack_request: undefined,
      block_action: undefined, vehicle_rotation: undefined, predicted_vehicle: undefined, analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still,
    })
  }, 50)
  const none = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  const send = (type, data) => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: type, actions: [], transaction_data: data } })
  me.click = (x, y, z) => send('item_use', { action_type: 'click_block', trigger_type: 'player_input', block_position: { x, y, z }, face: 1, hotbar_slot: 0, hand: 'main_hand', held_item: none,
    player_pos: me.at, click_pos: { x: 0.5, y: 0.5, z: 0.5 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' })
  me.touch = id => send('item_use_on_entity', { entity_runtime_id: BigInt(id), action_type: 'interact', hotbar_slot: 0, hand: 'main_hand', held_item: none, player_pos: me.at, click_pos: { x: 0, y: 1, z: 0 } })
  return me
}

async function main() {
  const r = await rcon()
  const me = await player('BedLooker'), other = await player('BedOther')
  await sleep(1500)
  const y = Math.round(me.at.y - 1.62), all = async l => { for (const c of l) await r.cmd(c) }
  const ok = async t => /passed/i.test(await r.cmd('execute ' + t))
  // A doorway of 3 by 3 along x at z = 0, and one along z at x = 40. What stands at x > 40 is seen behind the first.
  await all(['gamerule spawn_mobs false', 'gamerule advance_time false', 'time set noon', 'kill @e[type=!player]', 'gamemode creative BedLooker', 'gamemode creative BedOther',
    `fill 0 ${y} -20 60 ${y + 8} 20 air`, `fill 0 ${y} 0 4 ${y + 3} 0 stone`, `fill 1 ${y} 0 3 ${y + 2} 0 air`, `fill 40 ${y} 0 40 ${y + 3} 4 stone`, `fill 40 ${y} 1 40 ${y + 2} 3 air`,
    `fill 48 ${y} -3 48 ${y + 3} 7 gold_block`, 'give BedLooker threshold:key 2', `tp BedLooker 2.5 ${y} 3.5 180 0`, `tp BedOther 44.5 ${y} 3.5 90 0`])
  await sleep(1500)
  me.click(0, y + 1, 0)
  await sleep(500)
  await r.cmd(`tp BedLooker 43.5 ${y} 2.5 90 0`)
  await sleep(1500)
  me.click(40, y + 1, 0)
  await sleep(500)
  const list = await r.cmd('threshold list')
  check('two doorways are linked with the key', /1 linked/.test(list), list)
  await all([`summon armor_stand 45.5 ${y} 1.5 {equipment:{head:{id:"minecraft:diamond_helmet",count:1}}}`, `summon oak_boat 44.5 ${y} 0.5`, `summon item 44.5 ${y} 2.5 {Item:{id:"minecraft:emerald",count:1},PickupDelay:32767s}`,
    `summon item_frame 47 ${y + 1} 2 {Facing:4b,Item:{id:"minecraft:clock",count:1}}`, `summon painting 47 ${y + 1} 4 {facing:1b,variant:"minecraft:kebab"}`, `summon cow 46.5 ${y} 3.5 {NoAI:1b}`])
  await r.cmd(`tp BedLooker 2.5 ${y} 3.5 180 0`)
  me.blocks.clear()
  await sleep(2500)
  check('the other side is drawn behind the doorway', me.blocks.size > 200, [me.blocks.size, me.packets])
  const wall = new Set([y + 1, y + 2].map(h => me.blocks.get(`2 ${h} -8`)))
  check('with the golden wall 8 blocks behind it', wall.size === 1 && !wall.has(undefined), [...wall])
  // (Behind the first doorway: far from the real ones, which are 40 blocks away.)
  const near = m => [...m.values()].filter(e => { const p = e.at ?? e.position; return p && p.z < 0 && p.z > -12 && p.x > -8 && p.x < 12 })
  const kinds = () => near(me.things).map(e => e.kind)
  for (const kind of ['armor_stand', 'boat', 'painting', 'cow']) check(`the ${kind} is seen`, kinds().some(k => k.includes(kind)), [...me.things.values()])
  check('the dropped item is seen (Flint has foxes hold what floats)', kinds().some(k => /fox|item/.test(k)), kinds())
  // (A frame is a block here.)
  const [frame, air] = [`2 ${y + 1} -7`, `2 ${y + 2} -6`].map(at => me.blocks.get(at))
  check('the item frame is seen', frame !== undefined && frame !== air, [frame, air])
  check('the other player is seen', near(me.others).some(p => /BedOther/.test(text(p))), [...me.others.values()].map(p => [p.username, p.position]))
  // What really stands behind the frame is not on the other side, and only who looks through is not shown it.
  // (The other one stands where it is behind neither doorway.)
  await all([`summon pig 2.5 ${y} -6.5 {NoAI:1b}`, `tp BedOther 20.5 ${y} -15.5 0 0`])
  await sleep(1200)
  const pigs = m => near(m.things).filter(e => /pig/.test(e.kind)).length
  // (Another player neither. The scripted clients know each other by `add_player`, and lose them by `remove_entity`.)
  await r.cmd(`tp BedOther 2.5 ${y} -5.5 0 0`)
  await sleep(1200)
  check('nor is a player behind the frame', !near(me.others).some(p => /BedOther/.test(text(p))), near(me.others))
  await r.cmd(`tp BedOther 20.5 ${y} -15.5 0 0`)
  await sleep(1200)
  check('who is there again beside it', [...me.others.values()].some(p => /BedOther/.test(text(p))), [...me.others.keys()])
  check('a pig behind the frame is not seen in the picture', pigs(me) === 0, near(me.things))
  check('but by the others', pigs(other) === 1, near(other.things))
  const stand = [...me.things].find(([, e]) => /armor_stand/.test(e.kind) && e.at.z < 0)
  if (stand) me.touch(stand[0])
  await sleep(500)
  check('nothing can be taken from what is only seen', await ok('if entity @e[type=armor_stand,limit=1,tag=!threshold,nbt={equipment:{head:{id:"minecraft:diamond_helmet"}}}]'))
  check('there is one of everything but for its likeness', !await ok('if entity @a[nbt={Inventory:[{id:"minecraft:diamond_helmet"}]}]'))
  // Through it.
  me.moves = []
  me.pitch = 40
  me.step = { x: 0, z: -0.2 }
  for (let i = 0; i < 60 && !me.moves.length; i++) await sleep(50)
  me.step = { x: 0, z: 0 }
  await sleep(600)
  check('walking on leads to the other side', me.at.x > 40 && me.at.x < 43 && Math.abs(me.at.z - 2.5) < 0.6, me.at)
  check('looking on in the same way, turned with the doorway', Math.abs(((me.moves[0]?.yaw ?? 0) + 90 + 540) % 360 - 180) < 2, me.moves)
  check('and as far down as before', me.moves[0]?.pitch === 40 && me.moves[0].mode === 'teleport' && await ok('if entity @a[name=BedLooker,x_rotation=39..41]'), me.moves)
  check('without a change of dimension', me.dimensions === 0)
  check('without being put back again and again', me.moves.length <= 2, me.moves.length)
  await sleep(1500)
  check('the likenesses are gone', !await ok('if entity @e[tag=threshold,x=2,y=0,z=-5,distance=..70,type=armor_stand]') || near(me.things).length === 0, near(me.things))
  // Breaking a frame ends it.
  await r.cmd(`setblock 0 ${y + 1} 0 air`)
  await sleep(1500)
  const after = await r.cmd('threshold list')
  check('a broken frame unlinks them', /0 linked/.test(after), after)
  check('and the pig is there again', pigs(me) === 1, near(me.things))
  // A Nether portal that comes while somebody stands there, and that nobody has been through.
  await r.cmd(`tp BedLooker -38 ${y} 44.5 180 0`)
  await sleep(7000)
  await all([`fill -40 ${y} 40 -37 ${y + 4} 40 obsidian`, `fill -39 ${y + 1} 40 -38 ${y + 3} 40 nether_portal[axis=x]`])
  await sleep(300)
  me.blocks.clear()
  for (let i = 0; i < 50 && me.blocks.size < 200; i++) await sleep(500)
  check('a portal nobody has been through shows the Nether', me.blocks.size >= 200, me.blocks.size)
  await all([`fill -40 ${y} 41 -37 ${y} 46 stone`, `tp BedLooker -38 ${y + 1} 42.5 180 0`])
  await sleep(1000)
  me.pitch = 55
  me.step = { x: 0, z: -0.2 }
  for (let i = 0; i < 60 && !me.dimensions; i++) await sleep(50)
  me.step = { x: 0, z: 0 }
  await sleep(1000)
  check('and leads there', await ok('in the_nether if entity @a[name=BedLooker,distance=0..]'), me.at)
  check('looking as far down as before, though the game forgot that on the way', me.pitch === 55 && await ok('if entity @a[name=BedLooker,x_rotation=54..56]'), me.moves.slice(-4))
  for (const p of [me, other]) { clearInterval(p.timer); p.c.close() }
  r.end()
  console.log(bad ? `FAILED: ${bad}` : 'PASS: all of it')
  process.exit(bad ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e); process.exit(1) })
