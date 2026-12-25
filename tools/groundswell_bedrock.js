// A Bedrock player looks at the moving sea on a running Flint server with
// groundswell.wasm (set up as tools/groundswell_bot.py says, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/groundswell_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
const short = v => JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x).slice(0, 400)
let failed = 0
// How much memory the device says it has (1 a weak one, 2 a middling one, 3 and 4 a strong one): MEMORY=1 node ...
const MEMORY = process.env.MEMORY ? { MemoryTier: Number(process.env.MEMORY) } : {}
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${short(detail)})`) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedWave', raknetBackend: 'jsp-raknet', version: '1.26.70', skinData: MEMORY })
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
  // Every block the player is told of, by place. (Of the first layer: the second is what wets a block.)
  const cells = new Map(), names = {}
  // (Where foam is taken away the real air is told of at once, without the mark.)
  // Whether a change is to be drawn at once (`priority`, 8), or the sea has holes where the cubes meet that the game draws.
  const urged = { next: 0, late: 0, near: 0, none: 0, far: 0 }, flagged = p => !!p.flags.unused
  let told = 0, bytes = 0
  // What the ids of the blocks are that the sea is made of, from placing one of each.
  const learn = async block => {
    const id = new Promise(r => c.on('update_block', function hear(p) { if (p.layer === 0 && p.position.y === 40 && p.position.x === 200 && p.position.z === 200) { c.off('update_block', hear); r(p.block_runtime_id) } }))
    await run(`/setblock 200 40 200 ${block}`, 0)
    return Promise.race([id, sleep(3000)])
  }
  await run(`/tp ${at.x} ${at.y} ${at.z}`, 3000)
  // (In a box, so that it does not run out into the sea.)
  await run('/fill 199 39 199 201 41 201 stone', 500)
  const water = await learn('water'), half = await learn('water[level=4]')
  await run('/setblock 200 40 200 stone', 500)
  const air = await learn('air')
  const foam = []
  for (const over of ['whole', 'half']) for (const look of ['flecks', 'foam', 'cap']) foam.push(await learn(`groundswell:foam[look=${look}_${over}]`))
  await run('/setblock 200 40 200 stone', 500)
  check('water, half water and air are three blocks', new Set([water, half, air]).size === 3 && ![water, half, air].includes(undefined), [water, half, air])
  c.on('update_block', p => { if (p.position.y > 20) return; if (p.layer === 0) { cells.set([p.position.x, p.position.y, p.position.z].join(), p.block_runtime_id); names[p.block_runtime_id] = 1 }; told++; const far = Math.hypot(p.position.x - at.x, p.position.z - at.z); if (far < 40 && (flagged(p) || p.block_runtime_id !== air)) { urged[flagged(p) ? 'near' : 'none']++; if (far < 6) urged[flagged(p) ? 'next' : 'late']++ } else if (far > 90 && flagged(p)) urged.far++ })
  c.on('packet', d => { if (d.data.name === 'update_block') bytes += d.buffer.length })
  await run(`/tp ${at.x} ${at.y} ${at.z}`, 1000)
  await sleep(20000)
  const kinds = Object.keys(names).map(Number)
  check('it is shown nothing but water, air and foam', kinds.every(k => [water, half, air, ...foam].includes(k)), kinds)
  check('and there is foam on the crests', kinds.some(k => foam.includes(k)), foam)
  // (How far out goes by how strong the device is: at least the eight cubes next to the player.)
  check('what changes next to it is to be drawn at once, and not what is far', urged.next > 0 && !urged.late && !urged.far, urged)
  console.log(`within 40 blocks ${Math.round(100 * urged.near / (urged.near + urged.none))}% is drawn at once`)
  const high = (x, z) => { for (let up = 9; up > -9; up--) { const id = cells.get([x, -1 + up, z].join()); if (id === undefined ? up <= 0 : id !== air && !foam.includes(id)) return id === half ? up - 0.5 : up } return -9 }
  // (Where Flint can't look at the sea far away, the waves end 56 blocks from a Bedrock player.)
  const seen = []
  told = 0; bytes = 0
  for (let i = 0; i < 25; i++) {
    await sleep(1000)
    const now = []
    for (let x = 160; x <= 240; x += 5) for (let z = 160; z <= 240; z += 5) if (Math.hypot(x - 200, z - 200) < 44) now.push(high(x, z))
    seen.push(now)
  }
  console.log(`${Math.round(told / 25)} packets and ${(bytes / 25000).toFixed(1)} kB a second before packing`)
  const all = seen.flat(), low = Math.min(...all), top = Math.max(...all)
  check('a Bedrock player sees crests and troughs', low <= -2.5 && low >= -4 && top >= 3 && top <= 5, [low, top])
  const still = seen[0].filter((_, k) => new Set(seen.map(s => s[k])).size === 1).length
  check('and the water goes up and down everywhere', still <= seen[0].length * 0.01, [still, seen[0].length])
  // (Farther out on Bedrock not all chunks change in the same tick, so there may be a step where two meet.)
  const steps = []
  for (let x = 160; x < 240; x++) for (let z = 160; z <= 240; z += 7) if (Math.hypot(x - 200, z - 200) < 44) steps.push(Math.abs(high(x, z) - high(x + 1, z)))
  check('by half blocks', Math.max(...steps) <= 1.5 && steps.filter(s => s > 0.5).length < steps.length / 20, [Math.max(...steps), steps.filter(s => s > 0.5).length, steps.length])
  console.log(failed ? `${failed} failed` : 'all passed')
  clearInterval(timer)
  c.close()
  process.exit(failed ? 1 : 0)
}

main()
