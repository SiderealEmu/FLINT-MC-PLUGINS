// A Bedrock player looks at the waves and is carried by one, on a running Flint server with
// groundswell.wasm (set up as tools/groundswell_bot.py says, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/groundswell_bedrock.js <port> <console file>
// It needs a Flint that draws models at any size on Bedrock.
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

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedWave', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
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
  check('every pack arrives whole', asked > 0 && Object.values(coming).every(x => x.got === x.size), coming)
  const run = async (command, ms) => {
    got.text = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 400)
    return got.text.map(t => t.message)
  }
  fs.appendFileSync(consoleFile, 'op BedWave\n')
  await sleep(700)
  await run('/gamemode creative', 200)
  // The client moves by itself and tells the server where it is.
  let at = { x: 200.5, y: 30, z: 200.5 }, tick = 1000n
  const timer = setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 180, position: at, move_vector: { x: 0, z: 0 }, head_yaw: 180,
    input_data: [], input_mode: 'game_pad', play_mode: 'normal', interaction_model: 'crosshair',
    interact_rotation: { x: 0, z: 0 }, tick: tick++, delta: { x: 0, y: 0, z: 0 },
    transaction: undefined, item_stack_request: undefined, block_action: undefined,
    vehicle_rotation: undefined, predicted_vehicle: undefined,
    analogue_move_vector: { x: 0, z: 0 }, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: { x: 0, z: 0 },
  }), 50)
  c.on('move_player', p => { if (p.mode === 'teleport' || p.mode === 'reset') at = p.position })
  await run(`/tp ${at.x} ${at.y} ${at.z}`, 1000)
  got.add_entity = []
  got.move_entity = []
  await sleep(25000)
  const waves = (got.add_entity || []).filter(e => e.entity_type.startsWith('groundswell:') && !e.entity_type.includes('spray'))
  check('a Bedrock player is shown waves', waves.length >= 20, waves.length)
  const size = e => (e.metadata.find(m => m.key === 'scale') || {}).value
  check('they are as large as on Java', waves.length > 0 && waves.every(e => size(e) === 4), waves.slice(0, 3).map(size))
  // The middle of a model is 5.5 blocks over the still sea (-1 + 8/9), its foot 2 lower.
  check('they stand on the water', waves.length > 0 && waves.every(e => Math.abs(e.position.y - (-1 + 8 / 9 + 5.5 - 2)) < 0.01), waves.slice(0, 3).map(e => e.position))
  const ids = new Set(waves.map(e => e.runtime_id))
  const moves = (got.move_entity || []).filter(m => ids.has(m.runtime_entity_id))
  check('they roll on', moves.length > 50, moves.length)
  console.log(failed ? `${failed} failed` : 'all passed')
  clearInterval(timer)
  c.close()
  process.exit(failed ? 1 : 0)
}

main()
