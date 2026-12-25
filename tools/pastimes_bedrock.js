// A Bedrock player who sits down, knocks and holds up a hand with the Pastimes plugin on, on a
// running Flint server (offline mode, flat world, rcon on):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/pastimes_bedrock.js <port> <rcon port> [rcon password]
// A scripted client reads every packet but draws nothing: how it looks needs a real device
// (the test "Pastimes: seats" in the Test Bench).
const bedrock = require('bedrock-protocol')
const net = require('net')
const [port, rport, rpass] = [+process.argv[2], +process.argv[3], process.argv[4] || 'x']
const NAME = 'BedSit'
const sleep = ms => new Promise(r => setTimeout(r, ms))
let bad = 0
const text = v => JSON.stringify(v, (k, x) => typeof x === 'bigint' ? String(x) : x)
const check = (what, ok, got) => { if (!ok) bad++; console.log(ok ? 'PASS' : 'FAIL', what, ok ? '' : (text(got) || '').slice(0, 600)) }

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
  const me = { c, at: null, held: [], links: [], sounds: [], said: [], others: new Map(), stands: new Map() }
  c.on('packet', d => {
    const { name: n, params: p } = d.data
    if (n === 'set_entity_link') me.links.push(p.link)
    if (n === 'add_player') me.others.set(p.username, p)
    if (n === 'add_entity' && p.entity_type === 'minecraft:armor_stand') me.stands.set(String(p.runtime_id), p)
    if (n === 'remove_entity') me.stands.delete(String(p.entity_id_self))
    if (/sound/.test(n)) me.sounds.push(p)
    if (n === 'set_title' || n === 'text') me.said.push(text(p))
  })
  // (The library does not know the newest layout of the packet that takes a text away.)
  c.on('error', e => { if (!/Read error/.test(e && e.message)) { bad++; console.log('ERR', e && e.message) } })
  c.once('start_game', p => { me.start = p; me.at = p.player_position })
  c.on('move_player', p => { if (me.start && String(p.runtime_id) === String(me.start.runtime_entity_id)) me.at = p.position })
  await new Promise((resolve, reject) => { c.once('spawn', resolve); setTimeout(() => reject(new Error('no spawn after 20 s')), 20000) })
  c.queue('set_local_player_as_initialized', { runtime_entity_id: me.start.runtime_entity_id })
  let tick = 1000n
  const still = { x: 0, z: 0 }
  me.timer = setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 0, position: me.at, move_vector: still, head_yaw: 0, input_data: ['vertical_collision', ...me.held], input_mode: 'game_pad', play_mode: 'normal',
    interaction_model: 'crosshair', interact_rotation: still, tick: tick++, delta: { x: 0, y: 0, z: 0 }, transaction: undefined, item_stack_request: undefined,
    block_action: undefined, vehicle_rotation: undefined, predicted_vehicle: undefined, analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still,
  }), 50)
  const none = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  const send = (type, data) => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: type, actions: [], transaction_data: data } })
  me.click = (x, y, z) => send('item_use', { action_type: 'click_block', trigger_type: 'player_input', block_position: { x, y, z }, face: 1, hotbar_slot: 0, hand: 'main_hand', held_item: none,
    player_pos: me.at, click_pos: { x: 0.5, y: 0.5, z: 0.5 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' })
  me.touch = id => send('item_use_on_entity', { entity_runtime_id: id, action_type: 'interact', hotbar_slot: 0, hand: 'main_hand', held_item: none, player_pos: me.at, click_pos: { x: 0, y: 1, z: 0 } })
  return me
}

async function main() {
  const r = await rcon()
  const me = await player(NAME)
  await sleep(1000)
  const y = Math.round(me.at.y - 1.62)
  for (const l of ['gamerule spawn_mobs false', `gamemode survival ${NAME}`, `clear ${NAME}`, `fill -4 ${y} -4 6 ${y + 4} 10 air`, `tp ${NAME} 0.5 ${y} 0.5 0 0`,
    `setblock 0 ${y} 2 oak_stairs[facing=south]`, `setblock 0 ${y} 5 campfire`]) await r.cmd(l)
  await sleep(800)
  const pos = async () => ((await r.cmd(`data get entity ${NAME} Pos`)).match(/-?\d+\.\d+/g) || []).map(Number)
  const sits = async who => /passed/i.test(await r.cmd(`execute as ${who || NAME} on vehicle if entity @s[tag=pastimes_seat]`))
  // The button held down: Bedrock sends the click again and again.
  const hold = async (...a) => { for (let i = 0; i < 4; i++) { me.click(...a); await sleep(150) } }
  me.links = []
  await hold(0, y, 2)
  await sleep(400)
  let p = await pos()
  check('a held click on a chair sits one down', await sits(), p)
  const link = me.links.find(l => l && l.type !== 'none')
  check('the client is told so, once', link && me.links.filter(l => l && l.type !== 'none').length === 1, me.links)
  const stand = link && [...me.stands.values()].find(s => String(s.unique_id) === String(link.ridden_entity_id) || String(s.runtime_id) === String(link.ridden_entity_id))
  check('on something that is there, half a block up', stand && Math.abs(stand.position.y - y - 0.5) < 0.1, stand && stand.position)
  check('and how to get up is said', me.said.some(t => t.includes('Jump or sneak')), me.said)
  me.held = ['jump_down', 'jumping', 'start_jumping']
  await sleep(300)
  me.held = []
  await sleep(700)
  p = await pos()
  check('jumping gets them up, where they stood', !(await sits()) && Math.abs(p[2] - 0.5) < 0.1 && Math.abs(p[1] - y) < 0.1, p)
  me.click(0, y, 2)
  await sleep(700)
  check('they sit again', await sits())
  me.held = ['sneak_down', 'sneaking', 'start_sneaking']
  await sleep(300)
  me.held = ['stop_sneaking']
  await sleep(60)
  me.held = []
  await sleep(700)
  p = await pos()
  check('sneaking gets them up too', !(await sits()) && Math.abs(p[2] - 0.5) < 0.1, p)

  const pal = await player('BedPal')
  await sleep(800)
  await r.cmd(`tp BedPal 1.5 ${y} 0.5`)
  await sleep(800)
  me.said = []; me.sounds = []
  const ids = [pal.others.get(NAME), me.others.get('BedPal')].map(o => o && o.runtime_id)
  if (ids[0]) pal.touch(ids[0])
  await sleep(500)
  check('a hand held up is told of', me.said.some(t => t.includes('high five')), me.said)
  if (ids[1]) me.touch(ids[1])
  await sleep(500)
  check('and the other makes it a high five', me.said.some(t => t.includes('High five!')) && me.sounds.length > 0, [me.said, ids])
  console.log(bad ? `${bad} FAILED` : 'all passed')
  process.exit(bad ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e.message); process.exit(1) })
