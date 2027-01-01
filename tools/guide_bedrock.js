// A Bedrock player reads the Guide's menu, and as an operator switches Maps off and on, on a
// running Flint server with guide.wasm, emotes.wasm, create.wasm and maps.wasm (offline mode, reading
// console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/guide_bedrock.js <port> <console file> [folder for the forms]
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const panel = require('./panel_form')
const [port, consoleFile, out] = [+process.argv[2], process.argv[3], process.argv[4]]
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedGuide', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
  c.on('error', e => console.log('ERR', e && e.message))
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  let info, size = 0, chunks = 0
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    if (packs.length) answerPack('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { info = p; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    size += p.payload.length
    if (++chunks < info.chunk_count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: chunks })
    else answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  let start
  // The library asks for chunks half a second after it joins, which is too early while a
  // bigger pack is still on its way. The game asks once it has started.
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise(r => c.once('spawn', r))
  await sleep(1000)
  check('the player is in the world', start !== undefined, size)
  const run = async (command, ms) => {
    got.text = []
    got.modal_form_request = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 700)
  }
  // The last form that was shown, and its answer.
  let shown
  const read = () => { const f = (got.modal_form_request || []).pop(); shown = f ? { id: f.form_id, ...JSON.parse(f.data) } : undefined; return shown }
  const answer = async (value, ms) => {
    got.modal_form_request = []
    c.queue('modal_form_response', { form_id: shown.id, has_response_data: true, data: JSON.stringify(value), has_cancel_reason: false })
    await sleep(ms === undefined ? 700 : ms)
    return read()
  }
  // A panel's places: rows, tabs, buttons below; panel_form.js reads them.
  const labels = () => panel.read(shown).buttons.map(b => b ? b.name.split(' - ')[0] : '')
  const pick = async (text, ms) => answer(shown.buttons.findIndex((b, n) => labels()[n].startsWith(text)), ms)
  const title = () => { const p = panel.read(shown); return shown && `flint:${p.kind}:${p.title}` }
  const save = name => out && fs.writeFileSync(`${out}/${name}.json`, JSON.stringify(shown))
  // A form that comes by itself.
  const wait = async want => { for (let i = 0; i < 100; i++) { await sleep(200); if ((got.modal_form_request || []).length && read() && title() === want) return } }

  // The Menu item, which every player gets, and what it opens.
  const none = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  c.queue('mob_equipment', { runtime_entity_id: start.runtime_entity_id, item: none, slot: 8, selected_slot: 8, window_id: 'inventory' })
  await sleep(5000)
  got.modal_form_request = []
  c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
    transaction_data: { action_type: 'click_air', trigger_type: 'player_input', block_position: { x: 0, y: 0, z: 0 }, face: 255, hotbar_slot: 8, hand: 'main_hand', held_item: none,
      player_pos: start.player_position, click_pos: { x: 0, y: 0, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
  await sleep(1000)
  read()
  check('the Menu item opens the main menu', title() === 'flint:list:Menu' && labels().includes('Minimap'), [title(), labels()])
  save('menu')
  await pick('Shortcuts')
  check('the ways to it are told, without the key that Bedrock does not have', title() === 'flint:text:Shortcuts' && !shown.content.includes('G key'), shown && shown.content)
  check('so is the emote, with a switch', shown && shown.content.includes('Emote Shortcut') && labels().includes('Disable emote'), labels())

  const emote = async () => {
    got.text = []
    got.modal_form_request = []
    c.queue('emote', { entity_id: start.runtime_entity_id, emote_id: '4c8ae710-df2e-47cd-814d-cc7bf21a3d67', emote_length_ticks: 60, xuid: '', platform_id: '', flags: 0 })
    await sleep(1500)
    read()
  }
  const told = word => (got.text || []).some(t => JSON.stringify(t, (k, x) => typeof x === 'bigint' ? x.toString() : x).includes(word))
  await emote()
  check('an emote opens the main menu, and says how to stop that', title() === 'flint:list:Menu' && told('/menu emote off'), [title(), got.text])
  await emote()
  check('it says so only once', title() === 'flint:list:Menu' && !told('/menu emote off'), [title(), got.text])
  await pick('Shortcuts')
  got.text = []
  await pick('Disable emote')
  check('the button switches it off', told('no longer'), got.text)
  await emote()
  check('then an emote opens nothing', shown === undefined, title())
  await run('/menu emote on')
  await emote()
  check('/menu emote on brings it back', title() === 'flint:list:Menu', title())

  await run('/menu')
  read()
  await pick('Minimap', 1500)
  check("a button opens the plugin's own screen", shown && /minimap/i.test(shown.title), shown && shown.title)

  await run('/guide')
  read()
  check('the list opens as a drawn form', title() && title().startsWith('flint:list:Plugins') && labels().includes('Create'), [title(), labels()])
  save('guide')
  await pick('Create')
  check('a plugin has a page', title() === 'flint:text:Create' && shown.content.includes('Features') && labels().slice(5, 8).join() === 'Back,Tutorials,Commands (1)', [title(), labels()])
  save('create')
  await pick('Spoilers')
  check('spoilers ask first', title() === 'flint:text:Spoilers' && labels().includes('View spoilers'), [title(), labels()])
  await pick('View spoilers')
  check('then show titles', labels().includes('Secret clocks and the haunted bell'), labels())
  await pick('Secret clocks and the haunted bell')
  check('then the spoiler', shown && shown.content.includes('explosion'), shown && shown.content)

  fs.appendFileSync(consoleFile, 'op BedGuide\n')
  await sleep(700)
  await run('/guide')
  read()
  save('guide_owner')
  await run('/guide maps')
  read()
  check('an operator may switch it off', labels().includes('Disable'), labels())
  await pick('Disable')
  save('switch')
  await pick('Disable', 0)
  await wait('flint:text:Maps')
  check('the menu comes back with it off', title() === 'flint:text:Maps' && labels().includes('Enable'), [title(), labels()])
  await pick('Enable')
  await pick('Enable', 0)
  await wait('flint:text:Maps')
  check('and on again', title() === 'flint:text:Maps' && labels().includes('Disable'), [title(), labels()])
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 90000)
main()
