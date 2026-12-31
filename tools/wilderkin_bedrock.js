// What a Bedrock player sees of the animals of Wilderkin and does with them, on a running Flint server
// with wilderkin.wasm (offline mode, flat world, rcon on):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/wilderkin_bedrock.js <port> <rcon port> [rcon password]
// A scripted client reads every packet but draws nothing: how the animals look needs a real device
// (the tests "Wilderkin: animals" and "Wilderkin: friends" in the Test Bench).
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const net = require('net')
const [port, rport, rpass] = [+process.argv[2], +process.argv[3], process.argv[4] || 'x']
const NAME = 'BedZoo'
const sleep = ms => new Promise(r => setTimeout(r, ms))
let bad = 0
const text = v => JSON.stringify(v, (k, x) => typeof x === 'bigint' ? String(x) : x)
const check = (what, ok, got) => { if (!ok) bad++; console.log(ok ? 'PASS' : 'FAIL', what, ok ? '' : (text(got) || '').slice(0, 600)) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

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
  const me = { c, at: null, held: [], links: [], said: [], mobs: new Map(), moves: [], forms: [], known: '' }
  c.on('packet', d => {
    const { name: n, params: p } = d.data
    if (n === 'set_entity_link') me.links.push(p.link)
    if (n === 'add_entity') me.mobs.set(String(p.runtime_id), p)
    if (n === 'available_entity_identifiers') me.known = text(p)
    if (n === 'set_entity_data') me.moves.push(p)
    if (n === 'modal_form_request') me.forms.push(p)
    if (n === 'set_title' || n === 'text') me.said.push(text(p))
  })
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (n, params) => { if (n !== 'resource_pack_client_response') write(n, params) }
  const answer = (status, n, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: n, resourcepackids: ids || [] })
  let info, chunks = 0
  me.pack = []
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    if (packs.length) answer('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answer('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { info = p; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    me.pack.push(p.payload)
    if (++chunks < info.chunk_count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: chunks })
    else answer('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answer('completed', 'resourcepackstackfinished'))
  // (The library does not know the newest layout of the packet that takes a text away.)
  c.on('error', e => { if (!/Read error/.test(e && e.message)) { bad++; console.log('ERR', e && e.message) } })
  // The library asks for chunks half a second after it joins, which is too early while the pack
  // is still on its way. The game asks once it has started.
  c.once('start_game', p => { me.start = p; me.at = p.player_position; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  c.on('move_player', p => { if (me.start && String(p.runtime_id) === String(me.start.runtime_entity_id)) me.at = p.position })
  await new Promise((resolve, reject) => { c.once('spawn', resolve); setTimeout(() => reject(new Error('no spawn after 40 s')), 40000) })
  c.queue('set_local_player_as_initialized', { runtime_entity_id: me.start.runtime_entity_id })
  let tick = 1000n
  const still = { x: 0, z: 0 }
  me.timer = setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 0, position: me.at, move_vector: me.stick || still, head_yaw: 0, input_data: ['vertical_collision', ...me.held], input_mode: 'game_pad', play_mode: 'normal',
    interaction_model: 'crosshair', interact_rotation: still, tick: tick++, delta: { x: 0, y: 0, z: 0 }, transaction: undefined, item_stack_request: undefined,
    block_action: undefined, vehicle_rotation: undefined, predicted_vehicle: undefined, analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still,
  }), 50)
  const none = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  const send = (type, data) => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: type, actions: [], transaction_data: data } })
  me.use = () => send('item_use', { action_type: 'click_air', trigger_type: 'player_input', block_position: { x: 0, y: 0, z: 0 }, face: 255, hotbar_slot: 0, hand: 'main_hand', held_item: none,
    player_pos: me.at, click_pos: { x: 0, y: 0, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' })
  me.touch = id => send('item_use_on_entity', { entity_runtime_id: id, action_type: 'interact', hotbar_slot: 0, hand: 'main_hand', held_item: none, player_pos: me.at, click_pos: { x: 0, y: 1, z: 0 } })
  return me
}

async function main() {
  const r = await rcon()
  const me = await player(NAME)
  await sleep(1500)
  const y = Math.round(me.at.y - 1.62)
  const list = fs.readFileSync(`${__dirname}/../plugins/wilderkin/assets/mobs/list.txt`, 'utf8').trim().split('\n').map(l => l.split(' ')[0])
  const files = Buffer.concat(me.pack).toString('latin1')
  check('every shape is in the pack', list.every(k => files.includes(k)), list.filter(k => !files.includes(k)))
  check('the game knows every animal', list.every(k => me.known.includes(`wilderkin:mob_${k}`)), list.filter(k => !me.known.includes(`wilderkin:mob_${k}`)))

  const fresh = async () => {
    for (const l of ['kill @e[type=!player]', `clear ${NAME}`, `gamemode survival ${NAME}`, `effect clear ${NAME}`, `tp ${NAME} 0.5 ${y} 0.5 0 0`]) await r.cmd(l)
    await sleep(500)
  }
  const mob = k => [...me.mobs.values()].filter(m => m.entity_type === `wilderkin:mob_${k}`).pop()
  const bring = async (k, away) => {
    me.mobs.clear()
    await r.cmd(`summon wilderkin:${k} 0.5 ${y} ${0.5 + (away || 2.5)} {Tags:["t"],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}`)
    await sleep(600)
    return mob(k)
  }
  const hold = async (item, n) => { await r.cmd(`item replace entity ${NAME} weapon.mainhand with ${item} ${n || 1}`); await sleep(250) }
  const touch = async m => { me.said = []; me.touch(m.runtime_id); await sleep(500); return me.said.join(' ').replace(/§./g, '') }
  const tame = async k => {
    const m = await bring(k)
    await hold('wilderkin:animal_treat', 16)
    let said = ''
    for (let i = 0; i < 8 && !said.includes('your companion'); i++) said = await touch(m)
    await r.cmd(`clear ${NAME}`)
    await sleep(250)
    return [m, said]
  }
  // (The game is told a number: two for each movement of the shape, taken in turn.)
  const names = k => Object.keys(JSON.parse(fs.readFileSync(`${__dirname}/../plugins/wilderkin/assets/mobs/${k}.animation.json`)).animations).map(n => n.split('.').pop()).sort()
  const does = (m, k) => me.moves.filter(d => String(d.runtime_entity_id) === String(m.runtime_id)).flatMap(d => d.properties.ints.filter(i => i.index === 0 && i.value > 0)).map(i => names(k)[(i.value - 1) >> 1])

  await r.cmd('gamerule spawn_mobs false'); await r.cmd('gamerule advance_time false'); await r.cmd('time set noon')
  await sleep(1500)
  await fresh()
  me.mobs.clear()
  for (const [i, k] of list.entries()) await r.cmd(`summon wilderkin:${k} ${i % 20 - 9.5} ${y} ${6 + 4 * Math.floor(i / 20)} {NoAI:1b}`)
  await sleep(1500)
  check('and is shown each as it is', list.every(mob), list.filter(k => !mob(k)))

  await fresh()
  let [m, said] = await tame('raccoon')
  check('a raccoon becomes a friend', said.includes('now your companion'), said)
  check('and is glad', does(m, 'raccoon').includes('glad'), does(m, 'raccoon'))
  said = await touch(m)
  check('a touch tells it to stay', said.includes('stays right here'), said)
  me.moves = []
  await hold('minecraft:stick')
  await touch(m)
  check('a stick has it show a trick', does(m, 'raccoon').some(a => a !== 'glad'), does(m, 'raccoon'))

  await fresh();
  [m] = await tame('griffin')
  await hold('minecraft:saddle')
  await touch(m)
  await r.cmd(`clear ${NAME}`); await sleep(300)
  me.links = []
  said = await touch(m)
  check('a griffin carries its friend', me.links.length > 0 && said.includes('jump'), [me.links, said])
  const high = async () => +((await r.cmd('data get entity @e[tag=t,limit=1] Pos')).match(/-?\d+\.\d+/g) || [0, -99])[1]
  me.held = ['jump_down', 'jumping', 'want_up']
  await sleep(3000)
  const up = await high()
  check('and rises with the jump button', up > y + 6, [y, up])
  me.held = []
  await sleep(1500)
  const down = await high()
  check('and glides when it is let go', down < up - 1, [up, down])
  await r.cmd(`ride ${NAME} dismount`)

  // The game is told that a yak walks, and it strolls fast enough for whole steps (GOES in tools/wilderkin/kit.py).
  await fresh()
  me.moves = []
  for (const x of [-9, -3, 3, 9]) await r.cmd(`summon wilderkin:yak ${x} ${y} 10 {Tags:["yak"]}`)
  const places = async () => Object.fromEntries(((await r.cmd('execute as @e[tag=yak] run data get entity @s Pos')).match(/\[[^\]]*\]/g) || []).map((p, i) => [i, p.match(/-?\d+\.\d+/g).map(Number)]))
  let fastest = 0, was = await places(), when = Date.now()
  for (let i = 0; i < 40; i++) {
    await sleep(500)
    const now = await places(), t = Date.now(), ticks = (t - when) / 50
    for (const k in now) if (was[k]) fastest = Math.max(fastest, Math.hypot(now[k][0] - was[k][0], now[k][2] - was[k][2]) / ticks);
    [was, when] = [now, t]
  }
  const walks = me.moves.some(d => d.properties.ints.some(i => i.index === 1 && i.value === 1))
  console.log(`     a yak strolls ${fastest.toFixed(3)} blocks a tick`)
  check('a yak that strolls is told to walk', walks)
  check('and takes whole steps', Math.min(1, fastest * 4 * 8) > .9, fastest)

  await fresh()
  await hold('wilderkin:field_notes')
  me.forms = []
  me.use()
  await sleep(1000)
  const form = me.forms.pop()
  check('the field notes open', form && form.data.includes('flint:'), form)

  await r.cmd('kill @e[type=!player]')
  console.log(bad ? `${bad} FAILED` : 'all passed')
  process.exit(bad ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e.message); process.exit(1) })
