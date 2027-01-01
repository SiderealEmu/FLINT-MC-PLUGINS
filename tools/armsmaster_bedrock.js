// A Bedrock player rolls with keys, with a controller and on a touch screen, on a running Flint server with
// armsmaster.wasm on a flat world (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/armsmaster_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedRoller', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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
  c.on('resource_pack_data_info', p => { coming[p.pack_id] = { count: p.chunk_count, chunks: 0 }; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    const pack = coming[p.pack_id]
    if (++pack.chunks < pack.count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: pack.chunks })
    else if (Object.values(coming).length === asked && Object.values(coming).every(x => x.chunks >= x.count)) answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  let start
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 5 }) })
  await new Promise(r => c.once('spawn', r))
  await sleep(1000)
  const me = start.runtime_entity_id, eye = { ...start.player_position }
  const pushes = [], moves = []
  c.on('set_entity_motion', p => { if (p.runtime_entity_id === me) pushes.push(p.velocity) })
  c.on('animate_entity', p => moves.push(p.animation))
  c.on('move_player', p => { if (p.runtime_id === me) Object.assign(eye, p.position) })
  // The three arrows beside the hotbar: how many of their pixels are white, null once they are gone. (The
  // subtitle has nine rows over the hearts and nine over the hunger bar, then sixteen for what is beside the hotbar.
  // Each row of an arrow begins and ends white when it is filled.)
  const filled = []
  c.on('set_title', p => {
    if (p.type !== 'set_subtitle') return
    const rows = p.text.startsWith('flint_pic_b_') ? p.text.slice('flint_pic_b_'.length).split('\n').slice(18) : []
    const now = rows.length ? rows.join('').split('').filter(x => x === white).length : null
    if (now !== filled.at(-1)) filled.push(now)
  })
  // (As Flint's pack numbers its colours.)
  const white = String.fromCodePoint(0xE800 + 13 * 13 * 12 - 1)
  let sneaking = false, stick = { x: 0, z: 0 }, mode = 'mouse', tick = 0n
  setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 0, position: eye, move_vector: stick, head_yaw: 0,
    input_data: sneaking ? ['vertical_collision', 'sneaking'] : ['vertical_collision'], input_mode: mode, play_mode: 'normal', interaction_model: 'crosshair',
    interact_rotation: { x: 0, z: 0 }, tick: tick++, delta: { x: 0, y: 0, z: 0 },
    transaction: undefined, item_stack_request: undefined, block_action: undefined,
    vehicle_rotation: undefined, predicted_vehicle: undefined,
    analogue_move_vector: stick, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: stick,
  }), 50)
  const flip = async ms => { sneaking = !sneaking; await sleep(ms) }
  // Flips sneaking so many times, this long apart, and gives the pushes that came of it.
  const press = async (times, apart) => {
    await sleep(2200)
    pushes.length = moves.length = 0
    for (let i = 0; i < times; i++) await flip(apart)
    await sleep(500)
    return pushes.length
  }
  fs.appendFileSync(consoleFile, 'gamemode survival BedRoller\ndifficulty peaceful\n')
  await sleep(1000)
  const ahead = { x: 0, z: 1 }
  stick = ahead
  let n = await press(2, 150)
  check('with keys, one sneak does not roll', n === 0, n)
  n = await press(4, 90)
  check('two quick ones do', n === 1, n)
  await sleep(2000)
  filled.length = 0
  await flip(90); await flip(90); await flip(90); await flip(90)
  await sleep(2600)
  const grows = filled.slice(0, -1)
  check('after a roll the arrows fill up', grows.length >= 8 && grows.length <= 16 && grows[0] === 0 && grows.every((v, i) => !i || v > grows[i - 1]), filled)
  check('they are full at the end, and go', grows.at(-1) === 3 * (2 * 8 + 2 * 11) && filled.at(-1) === null, filled)
  for (const [name, m, apart] of [['a controller', 'game_pad', 300], ['a touch screen', 'touch', 500]]) {
    mode = m
    stick = ahead
    n = await press(1, 100)
    check(`with ${name}, one press does not roll`, n === 0, n)
    n = await press(1, 100)
    check('nor does another one later', n === 0, n)
    n = await press(2, apart)
    check('two quick presses do', n === 1 && moves[0].endsWith('.roll'), `${n}, ${moves}`)
    check('ahead, where the stick points', n === 1 && pushes[0].z > 0.5 && Math.abs(pushes[0].x) < 0.01, JSON.stringify(pushes))
    await press(1, 100)
    stick = { x: 1, z: 0 }
    n = await press(2, apart)
    check('and so they do for one who sneaks, to the left', n === 1 && pushes[0].x > 0.5, JSON.stringify(pushes))
    stick = { x: 0, z: 0 }
    n = await press(3, 200)
    check('nobody rolls on the spot', n === 0, n)
  }
  console.log(failed ? `${failed} failed` : 'All passed')
  process.exit(failed ? 1 : 0)
}
main()
