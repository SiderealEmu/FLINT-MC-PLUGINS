// A Bedrock player who dies and takes everything back out of the grave, with the Gravestones plugin on, on a
// running Flint server (offline mode, flat world, rcon on):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/gravestones_bedrock.js <port> <rcon port> [rcon password]
// A scripted client reads every packet but draws nothing: how it looks needs a real device
// (the test "Gravestones: die once" in the Test Bench).
const bedrock = require('bedrock-protocol')
const net = require('net')
const [port, rport, rpass] = [+process.argv[2], +process.argv[3], process.argv[4] || 'x']
const NAME = 'BedGrave'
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
    if ((n === 'add_entity' || n === 'set_entity_data') && /was killed|died/.test(text(p))) me.words = true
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
  const all = async l => { for (const c of l) await r.cmd(c) }
  const ok = async t => /passed/i.test(await r.cmd('execute ' + t))
  await all(['gamerule spawn_mobs false', 'gamerule respawn_radius 0', `gamemode survival ${NAME}`, `clear ${NAME}`, `tp ${NAME} 50.5 ${y} 50.5 0 0`])
  await sleep(800)
  const fit = async () => all([`item replace entity ${NAME} hotbar.0 with iron_sword[damage=9]`, `item replace entity ${NAME} hotbar.4 with bread 7`, `item replace entity ${NAME} armor.head with golden_helmet`, `item replace entity ${NAME} weapon.offhand with shield`])
  const back = async () => {
    let missing = []
    for (const [s, i] of [['hotbar.0', 'iron_sword[damage=9]'], ['hotbar.4', 'bread[count=7]'], ['armor.head', 'golden_helmet'], ['weapon.offhand', 'shield']]) if (!await ok(`if items entity ${NAME} ${s} ${i}`)) missing.push(s)
    return missing
  }
  const stone = (x, z) => ok(`if block ${x} ${y} ${z} gravestones:gravestone`)
  const die = async () => {
    await fit()
    await sleep(300)
    await r.cmd(`kill ${NAME}`)
    await sleep(700)
    const id = me.start.runtime_entity_id, nowhere = { x: 0, y: 0, z: 0 }
    me.c.queue('respawn', { position: nowhere, state: 2, runtime_entity_id: id })
    me.c.queue('player_action', { runtime_entity_id: id, action: 'respawn', position: nowhere, result_position: nowhere, face: 0 })
    await sleep(1200)
  }

  await die()
  check('a stone stands where they died', await stone(50, 50))
  check('nothing lies on the ground', !await ok('if entity @e[type=item]'))
  check('they are told where', me.said.some(t => /gravestone keeps your things at/.test(t)), me.said.slice(-4))
  await r.cmd(`tp ${NAME} 50.5 ${y} 52.5 180 0`)
  await sleep(2300)
  check('its words are there', me.words, [...me.stands.values()].length)
  me.click(50, y, 50)
  await sleep(600)
  check('one click gives it all back, each thing in its place', !(await back()).length && !await stone(50, 50), await back())

  await r.cmd(`tp ${NAME} 60.5 ${y} 50.5 0 0`)
  await sleep(600)
  await die()
  await r.cmd(`tp ${NAME} 60.5 ${y} 52.3 180 0`)
  await sleep(600)
  me.held = ['start_sneaking', 'sneaking', 'sneak_down']
  await sleep(200)
  me.held = ['sneaking', 'sneak_down']
  await sleep(1400)
  check('sneaking beside it does it too', !(await back()).length && !await stone(60, 50), await back())
  me.held = []
  clearInterval(me.timer)
  me.c.close()
  r.end()
  console.log(bad ? `FAILED: ${bad}` : 'PASS: all of it')
  process.exit(bad ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e); process.exit(1) })
