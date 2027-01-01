// A Bedrock player puts a chest and a crafting table down at the Hearth, takes one away again, and marks out a
// plot of their own, on a running Flint server with saga.wasm (offline mode, a normal world where nobody has
// played yet, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/saga_home_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
const short = v => String(JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x)).slice(0, 400)
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${short(detail)})`) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedHome', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let at, held = { network_id: 0 }, said = []
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  let toCome = 0
  const packs = {}
  c.on('packet', d => {
    const { name, params: p } = d.data
    if (name === 'text') said.push(p.message || short(p))
    if (name === 'set_title') said.push(p.text)
    if (name === 'command_output') said.push(short(p))
    if (name === 'move_player' && at) at = p.position
    if (name === 'inventory_slot' && p.window_id === 'inventory' && p.slot === 0) held = p.item
    if (name === 'inventory_content' && p.window_id === 'inventory') held = p.input[0]
  })
  c.on('error', e => console.log('ERR', e && e.message))
  c.once('resource_packs_info', p => {
    const all = p.texture_packs || []
    toCome = all.length
    if (all.length) answerPack('send_packs', 'downloading', all.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => {
    packs[p.pack_id] = { pieces: p.chunk_count, got: 0 }
    write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 })
  })
  c.on('resource_pack_chunk_data', p => {
    const pack = packs[p.pack_id]
    if (++pack.got < pack.pieces) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: pack.got })
    else if (Object.keys(packs).length === toCome && Object.values(packs).every(k => k.got === k.pieces)) answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  c.once('start_game', p => { at = p.player_position; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise(r => c.once('spawn', r))
  await sleep(1000)
  const still = { x: 0, z: 0 }
  let tick = 0n, actions
  setInterval(() => {
    const input_data = ['vertical_collision']
    if (actions) input_data.push('block_action')
    c.queue('player_auth_input', {
      pitch: 60, yaw: 0, position: at, move_vector: still, head_yaw: 0, input_data, input_mode: 'touch', play_mode: 'normal',
      interaction_model: 'touch', interact_rotation: still, tick: tick++, delta: { x: 0, y: 0, z: 0 }, transaction: undefined, item_stack_request: undefined,
      block_action: actions, vehicle_rotation: undefined, predicted_vehicle: undefined, analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still,
    })
    actions = undefined
  }, 50)
  const run = async (command, ms) => {
    said = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 400)
    return said.join(' ')
  }
  const click = async (x, y, z, face = 1) => {
    said = []
    c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
      transaction_data: { action_type: 'click_block', trigger_type: 'player_input', block_position: { x, y, z }, face, hotbar_slot: 0, hand: 'main_hand', held_item: held,
        player_pos: at, click_pos: { x: 0.5, y: 1, z: 0.5 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
    await sleep(700)
  }
  const dig = async (x, y, z) => {
    const position = { x, y, z }
    actions = [{ action: 'start_break', position, face: 1 }]
    await sleep(600)
    actions = [{ action: 'predict_break', position, face: 1 }]
    await sleep(600)
  }
  const is = async (x, y, z, what) => /passed|success_count":[1-9]/.test(await run(`/execute if block ${x} ${y} ${z} ${what}`))
  const hold = item => run(`/item replace entity BedHome hotbar.0 with ${item}`, 500)

  fs.appendFileSync(consoleFile, 'op BedHome\n')
  await sleep(700)
  let hearth
  for (let i = 0; i < 90 && !hearth; i++) hearth = (await run('/saga hearth', 1000)).match(/at (-?\d+) (-?\d+) (-?\d+)\./)
  check('the Hearth stands', hearth, said)
  const [x, y, z] = hearth.slice(1).map(Number)
  for (const line of ['/saga reset', '/gamerule spawn_mobs false', '/time set 1000', '/gamemode survival', '/effect give BedHome haste 600 100 true']) await run(line)
  await run(`/tp BedHome ${x + 1.5} ${y + 1} ${z + 7.5}`, 2500)
  await hold('chest')
  await click(x + 3, y, z + 7)
  check('a chest can stand on the plaza', await is(x + 3, y + 1, z + 7, 'chest'), held)
  await hold('crafting_table')
  await click(x, y, z + 7)
  check('and a crafting table', await is(x, y + 1, z + 7, 'crafting_table'), held)
  await dig(x, y + 1, z + 7)
  check('which one can take away again', await is(x, y + 1, z + 7, 'air'), said)
  await dig(x + 2, y, z + 6)
  check('the plaza itself stays whole', !(await is(x + 2, y, z + 6, 'air')), said)

  await run('/saga goto own_house', 1500)
  await hold('saga:stakes')
  check('the stakes are a real item', held.network_id, held)
  await click(x + 2, y, z + 8)
  check('no plot beside the fire', /too close/i.test(said.join(' ')), said)
  let set
  for (const [dx, dz] of [[60, 0], [-60, 0], [0, 60], [0, -60], [45, 45], [-45, 45], [45, -45], [-45, -45]]) {
    await run(`/execute positioned ${x + dx} 100 ${z + dz} positioned over motion_blocking_no_leaves run tp BedHome ~0.5 ~ ~0.5`, 2500)
    const f = [at.x, at.y - 1.62, at.z].map(Math.floor)
    await click(f[0], f[1] - 1, f[2])
    set = /This plot is yours/.test(said.join(' '))
    if (set) break
    console.log(`  at ${f}: ${short(said)}`)
  }
  check('tapping the ground with the stakes sets the plot', set, said)
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 240000)
main()
