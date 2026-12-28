// A Bedrock player sorts an inventory and a chest, on a running Flint server with tidy.wasm on a flat world
// (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/tidy_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
const short = v => String(JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x)).slice(0, 500)
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${short(detail)})`) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedTidy', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  // What the player's game shows: {window: [item]}, as the server told it.
  const held = {}
  const put = (window, slot, item) => { (held[window] = held[window] || [])[slot] = item }
  c.on('packet', d => {
    const { name, params: p } = d.data
    ;(got[name] = got[name] || []).push(p)
    if (name === 'inventory_content') p.input.forEach((item, n) => put(p.window_id, n, item))
    if (name === 'inventory_slot') put(p.window_id, p.slot, p.item)
  })
  c.on('error', e => console.log('ERR', e && e.message))
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  let info, chunks = 0
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    if (packs.length) answerPack('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { info = p; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    if (++chunks < info.chunk_count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: chunks })
    else answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  let start
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise(r => c.once('spawn', r))
  await sleep(1000)
  const con = async (...lines) => { fs.appendFileSync(consoleFile, lines.join('\n') + '\n'); await sleep(600) }
  const eye = start.player_position, still = { x: 0, z: 0 }
  let tick = 0n
  setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 0, position: eye, move_vector: still, head_yaw: 0, input_data: ['vertical_collision'], input_mode: 'mouse', play_mode: 'normal',
    interaction_model: 'crosshair', interact_rotation: still, tick: tick++, delta: { x: 0, y: 0, z: 0 }, transaction: undefined, item_stack_request: undefined,
    block_action: undefined, vehicle_rotation: undefined, predicted_vehicle: undefined, analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still,
  }), 50)
  const run = async command => {
    got.modal_form_request = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(700)
  }
  const counts = (window, from, to) => Array.from({ length: to - from }, (_, n) => { const i = (held[window] || [])[from + n]; return i && i.network_id ? i.count : 0 })
  const id = (window, slot) => { const i = (held[window] || [])[slot]; return (i && i.stack_id) || 0 }
  let request = -1
  // Moves a whole stack, as the game asks for it, and gives the number that stack has then.
  const move = async (type, n, from, to) => {
    const at = ([container, slot, stack]) => ({ slot_type: { container_id: container, dynamic_container_id: undefined }, slot, stack_id: stack })
    request -= 2
    const mine = request
    c.queue('item_stack_request', { requests: [{ request_id: mine, actions: [{ type_id: type, legacy_type_id: type === 'take' ? 0 : 1, count: n, source: at(from), destination: at(to) }], custom_names: [], cause: 'chat_public' }] })
    await sleep(350)
    const r = (got.item_stack_response || []).flatMap(p => p.responses).find(r => r.request_id === mine)
    if (!r || r.status !== 'ok') return check('a move is accepted', false, r)
    return r.containers.flatMap(x => x.slots.map(s => ({ in: x.slot_type.container_id, ...s }))).find(s => s.in === to[0]).item_stack_id
  }
  const upAndBack = async (container, slot, n, stack) => {
    const up = await move('take', n, [container, slot, stack], ['cursor', 0, 0])
    await move('place', n, ['cursor', 0, up], [container, slot, 0])
    await sleep(500)
  }
  const messy = ['clear @a', 'item replace entity @a hotbar.0 with stick 5', 'item replace entity @a inventory.2 with stick 3', 'item replace entity @a inventory.5 with stone 40', 'item replace entity @a inventory.16 with stone 30']
  const tidy = [64, 6, 3, 0, 0, 0]
  const main9 = () => counts('inventory', 9, 15)

  await con('gamemode survival @a', 'difficulty peaceful', 'gamerule spawn_mobs false', ...messy)
  check('the inventory is a mess', short(main9()) === short([0, 0, 3, 0, 0, 40]), main9())
  await run('/sort')
  check('/sort sorts it', short(main9()) === short(tidy) && counts('inventory', 0, 1)[0] === 5, main9())
  await con(...messy)
  await upAndBack('inventory', 14, 40, id('inventory', 14))
  check('a stack picked up and put back does too', short(main9()) === short(tidy), main9())

  // A chest beside the player.
  const [x, y, z] = [Math.floor(eye.x), Math.floor(eye.y - 1.5), Math.floor(eye.z) + 2]
  await con('clear @a', `setblock ${x} ${y} ${z} chest`, `item replace block ${x} ${y} ${z} container.2 with stick 3`, `item replace block ${x} ${y} ${z} container.5 with stone 40`, `item replace block ${x} ${y} ${z} container.20 with stone 40`)
  c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
    transaction_data: { action_type: 'click_block', trigger_type: 'player_input', block_position: { x, y, z }, face: 2, hotbar_slot: 0, hand: 'main_hand', held_item: { network_id: 0 },
      player_pos: eye, click_pos: { x: 0.5, y: 0.5, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
  await sleep(900)
  const open = (got.container_open || []).pop()
  check('the chest opens', open, open)
  const w = open && open.window_id
  await upAndBack('container', 5, 40, id(w, 5))
  check('a stack picked up and put back sorts the chest', short(counts(w, 0, 6)) === short([64, 16, 3, 0, 0, 0]) && counts(w, 20, 21)[0] === 0, counts(w, 0, 27))
  c.queue('container_close', { window_id: w, window_type: 'container', server: false })
  await sleep(500)

  // The screen.
  await run('/sort menu')
  const read = () => { const f = (got.modal_form_request || []).pop(); return f && { id: f.form_id, ...JSON.parse(f.data) } }
  let form = read()
  const words = () => form ? form.buttons.map(b => b.text.slice(36)).filter(Boolean) : []
  const answer = async n => {
    got.modal_form_request = []
    c.queue('modal_form_response', { form_id: form.id, has_response_data: true, data: String(n), has_cancel_reason: false })
    await sleep(700)
  }
  check('/sort menu shows the screen', words().length >= 5 && words()[4].includes('Off'), words())
  await answer(4)
  form = read()
  check('a switch turns, and the screen stays', words().length >= 5 && words()[4].includes('On'), words())
  await con(...messy)
  await answer(0)
  check('its first line sorts', short(main9()) === short(tidy), main9())
  check('and the screen goes', !read(), null)
  console.log(failed ? `${failed} failed` : 'All passed')
  process.exit(failed ? 1 : 0)
}
main()
