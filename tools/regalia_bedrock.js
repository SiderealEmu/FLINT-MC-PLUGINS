// A Bedrock player learns from Regalia's codex, wears its gear and casts, on a running Flint server with
// regalia.wasm on a flat world (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/regalia_bedrock.js <port> <console file>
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedRegalia', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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
  let eye = { ...start.player_position }
  const still = { x: 0, z: 0 }, once = []
  let tick = 0n, up = 0
  const floor = eye.y
  setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 0, position: { ...eye, y: floor + up }, move_vector: still, head_yaw: 0, input_data: [...(up ? [] : ['vertical_collision']), ...once.splice(0)], input_mode: 'mouse', play_mode: 'normal',
    interaction_model: 'crosshair', interact_rotation: still, tick: tick++, delta: { x: 0, y: 0, z: 0 }, transaction: undefined, item_stack_request: undefined,
    block_action: undefined, vehicle_rotation: undefined, predicted_vehicle: undefined, analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still,
  }), 50)
  const run = async command => {
    got.modal_form_request = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(700)
  }
  const read = () => { const f = (got.modal_form_request || []).pop(); return f && { id: f.form_id, ...JSON.parse(f.data) } }
  let form
  const words = () => form ? form.buttons.map(b => b.text.replace(/§./g, '')) : []
  // Presses the button that has these words on it, and reads the screen that follows.
  const pick = async what => {
    const n = words().findIndex(w => w.includes(what))
    if (n < 0) return check(`there is ${what}`, false, words())
    got.modal_form_request = []
    c.queue('modal_form_response', { form_id: form.id, has_response_data: true, data: String(n), has_cancel_reason: false })
    await sleep(800)
    form = read()
  }
  const none = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  const use = async () => {
    got.text = []; got.set_title = []
    c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
      transaction_data: { action_type: 'click_air', trigger_type: 'player_input', block_position: { x: 0, y: 0, z: 0 }, face: 255, hotbar_slot: 0, hand: 'main_hand', held_item: none,
        player_pos: eye, click_pos: { x: 0, y: 0, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
    await sleep(600)
    return [...got.text.map(t => t.message), ...got.set_title.map(t => t.text)].join(' ').replace(/§./g, '')
  }
  const hold = async item => {
    await con(`item replace entity @a hotbar.0 with regalia:${item}`)
    c.queue('mob_equipment', { runtime_entity_id: start.runtime_entity_id, item: none, slot: 0, selected_slot: 0, window_id: 'inventory' })
    await sleep(200)
  }

  await con('gamemode survival @a', 'difficulty peaceful', 'gamerule spawn_mobs false', 'clear @a', 'experience set @a 12 levels')
  await run('/regalia')
  form = read()
  check('the codex opens on its first circle', form && words().some(w => w.includes("Roamer's Set")) && words().some(w => w.includes('Essences')), words().map(w => w.split('___').pop().slice(0, 30)))
  const pictures = JSON.stringify(form || {}).match(/items\/regalia\/\w+/g) || []
  check('with pictures of the things', new Set(pictures).size >= 8, pictures)
  await pick("Gatherer's Knot")
  await pick('Learn')
  check('a click learns', form && JSON.stringify(form).includes('know this already'), form && form.content)
  await hold('gatherers_knot')
  check('using a talisman puts it into the pouch', (await use()).includes('in your pouch'), [got.text, got.set_title])
  await run('/regalia talismans')
  form = read()
  check('which shows it', words().some(w => w.includes("Gatherer's Knot") && w.includes('Worn')), words())

  await con('regalia teach all BedRegalia')
  await hold('runestaff')
  check('the staff casts', (await use()).includes('Spark'), [got.text, got.set_title])
  await hold('satchel')
  got.container_open = []
  await use()
  check('the satchel opens', (got.container_open || []).length, got.container_open)
  const w = (got.container_open.pop() || {}).window_id
  c.queue('container_close', { window_id: w, window_type: 'container', server: false })
  await sleep(400)

  got.update_abilities = []
  await con(...['head helmet', 'chest chestplate', 'legs leggings', 'feet boots'].map(s => s.split(' ')).map(([slot, piece]) => `item replace entity @a armor.${slot} with regalia:gale_${piece}`))
  await sleep(500)
  const may = () => { const p = (got.update_abilities || []).pop(); const l = p && p.abilities[0]; return l && l.enabled }
  let flags = may()
  check('the Gale Set lets them jump again', flags && flags.may_fly, flags)
  got.set_entity_motion = []; got.update_abilities = []
  up = 0.8; await sleep(150)
  once.push('start_flying'); await sleep(500)
  flags = may()
  check('the second jump throws them up', (got.set_entity_motion || []).some(m => m.velocity.y > 0.3), got.set_entity_motion)
  check('and they do not fly', flags && !flags.flying && !flags.may_fly, flags)
  up = 0; await sleep(600)
  flags = may()
  check('on the ground they have it again', flags && flags.may_fly, flags)
  console.log(failed ? `${failed} failed` : 'All passed')
  process.exit(failed ? 1 : 0)
}
main()
