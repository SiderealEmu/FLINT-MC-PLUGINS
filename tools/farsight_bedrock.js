// What a Bedrock player's game is told while they look through a spyglass, on a running Flint server with
// farsight.wasm on a flat world (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/farsight_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
const short = v => JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x).slice(0, 400)
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${short(detail)})`) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

// The angle of view that a camera instruction asks for, or 'clear'.
function angle(buffer) {
  for (let i = 2; i + 4 <= buffer.length; i++) {
    const v = buffer.readFloatLE(i)
    if (v >= 30 && v <= 110 && Math.abs(v - Math.round(v)) < 1e-4) return Math.round(v)
  }
  return 'clear'
}

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'Bed Glass', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
  // The library cannot read a camera instruction with an ease, so it is read here: packet 300, the angle of view
  // a float in it. Its errors for these are expected.
  const angles = []
  const readPacket = c.readPacket.bind(c)
  c.readPacket = buffer => {
    if (((buffer[0] & 0x7f) | (buffer[1] & 0x7f) << 7) % 1024 === 300) return angles.push(angle(buffer))
    readPacket(buffer)
  }
  c.on('error', e => console.log('ERR', e && e.message))
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  let asked = 0
  const coming = {} // Flint may send a pack of its own beside the plugins' one
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    asked = packs.length
    if (packs.length) answerPack('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { coming[p.pack_id] = { size: Number(p.size), count: p.chunk_count, got: 0, chunks: 0 }; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    const pack = coming[p.pack_id]
    pack.got += p.payload.length
    if (++pack.chunks < pack.count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: pack.chunks })
    else if (Object.values(coming).length === asked && Object.values(coming).every(x => x.chunks >= x.count)) answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  let start
  // The library asks for chunks half a second after it joins, which is too early while a
  // bigger pack is still on its way. The game asks once it has started.
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise(r => c.once('spawn', r))
  await sleep(1000)
  const me = start.runtime_entity_id, eye = { ...start.player_position }
  const con = async (...lines) => { fs.appendFileSync(consoleFile, lines.join('\n') + '\n'); await sleep(700) }
  let sneaking = false, slot = 0, tick = 0n
  setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 0, position: eye, move_vector: { x: 0, z: 0 }, head_yaw: 0,
    input_data: sneaking ? ['vertical_collision', 'sneaking'] : ['vertical_collision'], input_mode: 'mouse', play_mode: 'normal', interaction_model: 'crosshair',
    interact_rotation: { x: 0, z: 0 }, tick: tick++, delta: { x: 0, y: 0, z: 0 },
    transaction: undefined, item_stack_request: undefined, block_action: undefined,
    vehicle_rotation: undefined, predicted_vehicle: undefined,
    analogue_move_vector: { x: 0, z: 0 }, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: { x: 0, z: 0 },
  }), 50)
  const transaction = (type, data) => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: type, actions: [], transaction_data: data } })
  const look = async () => {
    transaction('item_use', { action_type: 'click_air', trigger_type: 'player_input', block_position: { x: 0, y: 0, z: 0 }, face: 255, hotbar_slot: slot, hand: 'main_hand',
      held_item: { network_id: 0 }, player_pos: eye, click_pos: { x: 0, y: 0, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' })
    await sleep(500)
  }
  const letGo = async () => {
    transaction('item_release', { action_type: 'release', hotbar_slot: slot, held_item: { network_id: 0 }, head_pos: eye, hand: 'main_hand' })
    await sleep(500)
  }
  const hold = async n => {
    slot = n
    c.queue('mob_equipment', { runtime_entity_id: me, item: { network_id: 0 }, slot: n, selected_slot: n, window_id: 'inventory' })
    await sleep(500)
  }
  const tap = async ms => { sneaking = true; await sleep(ms || 150); sneaking = false; await sleep(400) }
  const toggle = async () => { sneaking = !sneaking; await sleep(800) }
  const told = () => angles.splice(0)
  const bar = () => { const t = (got.text || []).concat(got.set_title || []).map(short).filter(t => t.includes('Sneak') || t.includes('x')); got.text = []; got.set_title = []; return t }
  const is = (what, want) => { const a = told(); check(what, short(a) === short(want), a) }

  await con('gamemode survival @a', 'item replace entity @a hotbar.0 with minecraft:spyglass', 'item replace entity @a hotbar.1 with minecraft:stone')
  await hold(1)
  await hold(0)
  told(); bar()
  await look()
  is('a spyglass is as ever at first', [])
  const said = bar()
  check('its strength is said', said.some(t => t.includes('Sneak to change')), said)
  await tap()
  is('a sneak makes it stronger', [40])
  await tap()
  is('and again', [30])
  await letGo()
  is('letting go: the usual view', ['clear'])
  await look()
  is('it is as strong as it was left', [30])
  await tap()
  is('after the strongest comes the weakest', [100])
  await tap()
  is('then the usual one, by the usual angle', ['clear'])
  await toggle()
  is('a press that begins to sneak, on a controller', [40])
  await toggle()
  is('and the one that ends it', [30])
  await hold(1)
  is('another item in the hand: the usual view', ['clear'])
  await tap()
  is('sneaking without it does nothing in survival', [])
  await hold(0)
  await look()
  is('looking again', [30])
  await con('kill @a')
  is('dead: the usual view', ['clear'])
  c.queue('respawn', { position: { x: 0, y: 0, z: 0 }, state: 2, runtime_entity_id: me })
  c.queue('player_action', { runtime_entity_id: me, action: 'respawn', position: { x: 0, y: 0, z: 0 }, result_position: { x: 0, y: 0, z: 0 }, face: 0 })
  await sleep(1500)
  await con('gamemode creative @a', 'item replace entity @a hotbar.0 with minecraft:spyglass')
  told()
  await look()
  is('after coming back it is as strong as before', [30])
  await con('plugins reload farsight')
  await sleep(1000)
  const last = told()
  check('the plugin stops: the usual view', last[0] === 'clear', last)
  await letGo()
  told()
  await look()
  is('a reload forgets no strength', [30])
  await letGo()
  await hold(1)
  told()
  await tap(100)
  await sleep(1500)
  is('one sneak in creative does nothing', [])
  sneaking = true; await sleep(150); sneaking = false; await sleep(150); sneaking = true; await sleep(150); sneaking = false; await sleep(800)
  is('two quick ones zoom', [30])
  await hold(0)
  await look()
  const both = told()
  check('the spyglass ends that and has its own angle', both.at(-1) === 30, both)
  await letGo()
  is('and the usual view after it', ['clear'])
  console.log(failed ? `${failed} failed` : 'All passed')
  process.exit(failed ? 1 : 0)
}
main()
