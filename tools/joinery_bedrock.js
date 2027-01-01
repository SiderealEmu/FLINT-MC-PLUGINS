// A Bedrock player who sits down, lays a table, fills a shelf and switches a lamp with the Joinery plugin on, on a
// running Flint server (offline mode, flat world, rcon on, spawn_protection = 0):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/joinery_bedrock.js <port> <rcon port> [rcon password]
// A scripted client reads every packet but draws nothing: how it looks needs a real device
// (the test "Joinery: Furniture" in the Test Bench).
const bedrock = require('bedrock-protocol')
const net = require('net')
const [port, rport, rpass] = [+process.argv[2], +process.argv[3], process.argv[4] || 'x']
const NAME = 'BedJoin'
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
  const me = { c, at: null, held: [], links: [], came: new Map(), opened: [] }
  c.on('packet', d => {
    const { name: n, params: p } = d.data
    if (n === 'set_entity_link') me.links.push(p.link)
    if (/^add_/.test(n) && p.position) me.came.set(String(p.runtime_id || p.runtime_entity_id || p.entity_id_self), { n, type: p.entity_type, position: p.position, item: p.item })
    if (n === 'remove_entity') me.came.delete(String(p.entity_id_self))
    if (n === 'container_open') me.opened.push(p)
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
  me.click = (x, y, z, face = 1, on = { x: 0.5, y: 1, z: 0.5 }) => send('item_use', { action_type: 'click_block', trigger_type: 'player_input', block_position: { x, y, z }, face, hotbar_slot: 0, hand: 'main_hand', held_item: none,
    player_pos: me.at, click_pos: on, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' })
  return me
}

async function main() {
  const r = await rcon()
  const me = await player(NAME)
  await sleep(1000)
  const y = Math.round(me.at.y - 1.62)
  const all = async lines => { for (const l of lines) await r.cmd(l) }
  await all(['gamerule spawn_mobs false', `gamemode survival ${NAME}`, `clear ${NAME}`, `fill -4 ${y} -4 8 ${y + 4} 10 air`, 'kill @e[type=item]', `tp ${NAME} 1.5 ${y} 0.5 0 0`,
    `setblock 0 ${y} 2 joinery:oak_table`, `setblock 1 ${y} 2 joinery:birch_display_shelf[facing=north]`, `setblock 2 ${y} 2 joinery:oak_cabinet[facing=north]`,
    `setblock 3 ${y} 2 joinery:table_lamp`, `setblock 0 ${y} 3 joinery:oak_chair[facing=north]`, `setblock 4 ${y} 2 joinery:lime_sofa[facing=north]`])
  await sleep(900)
  const is = async test => /passed/i.test(await r.cmd(`execute ${test}`))
  const give = item => r.cmd(item ? `item replace entity ${NAME} hotbar.0 with ${item}` : `clear ${NAME}`)
  const near = (x, z) => [...me.came.values()].filter(e => Math.abs(e.position.x - x - 0.5) < 0.6 && Math.abs(e.position.z - z - 0.5) < 0.6)
  // The button held down: Bedrock sends the click again and again.
  const hold = async (...a) => { for (let i = 0; i < 4; i++) { me.click(...a); await sleep(150) } }

  await give('bread 5')
  await sleep(300)
  me.click(0, y, 2)
  await sleep(600)
  check('bread lies on the table', await is(`if items block 0 ${y} 2 container.0 bread[count=1]`))
  check('the client is shown it, once', near(0, 2).length === 1, near(0, 2))
  await give('stone 3')
  await sleep(300)
  me.click(1, y, 2, 2, { x: 0.25, y: 0.9, z: 0 })
  await sleep(600)
  check('stone goes where the shelf was clicked', await is(`if items block 1 ${y} 2 container.1 stone[count=3]`), await r.cmd(`data get block 1 ${y} 2`))
  check('and is shown', near(1, 2).length === 1, near(1, 2))
  await give('')
  await sleep(300)
  me.click(0, y, 2)
  await sleep(600)
  check('an empty hand takes the bread', await is(`if items entity ${NAME} weapon.mainhand bread`) && near(0, 2).length === 0, near(0, 2))
  await give('')
  await sleep(300)
  me.click(3, y, 2)
  await sleep(500)
  check('a click switches the lamp off', await is(`if block 3 ${y} 2 joinery:table_lamp[lit=false]`))
  await give('red_dye')
  await sleep(300)
  me.click(4, y, 2)
  await sleep(500)
  check('dye colors a sofa', await is(`if block 4 ${y} 2 joinery:red_sofa`))
  await give('')
  await sleep(300)
  const before = me.links.length
  await hold(4, y, 2)
  await sleep(500)
  check('a held click on it sits one down, once', await is(`as ${NAME} on vehicle if entity @s`) && me.links.slice(before).filter(l => l && l.type !== 'none').length === 1, me.links)
  me.held = ['sneak_down', 'sneaking', 'start_sneaking']
  await sleep(300)
  me.held = ['stop_sneaking']
  await sleep(60)
  me.held = []
  await sleep(600)
  check('sneaking gets them up', !(await is(`as ${NAME} on vehicle if entity @s`)))
  me.click(2, y, 2, 2, { x: 0.5, y: 0.5, z: 0 })
  await sleep(600)
  check('the cabinet opens', me.opened.length === 1, me.opened)
  console.log(bad ? `${bad} FAILED` : 'all passed')
  process.exit(bad ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e.message); process.exit(1) })
