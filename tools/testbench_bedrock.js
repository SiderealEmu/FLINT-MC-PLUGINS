// A Bedrock player who is an operator runs the wool row test of Test Bench and answers it with
// buttons, on a running Flint server with testbench.wasm on a flat world (offline mode, reading console
// commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/testbench_bedrock.js <port> <console file> <plugins folder> [folder for the forms]
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const panel = require('./panel_form')
const [port, consoleFile, plugins, out] = [+process.argv[2], process.argv[3], process.argv[4], process.argv[5]]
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedTester', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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

  const op = command => fs.appendFileSync(consoleFile, command + '\n')
  const results = () => { try { return fs.readFileSync(`${plugins}/testbench/results.jsonl`, 'utf8').trim().split('\n').map(JSON.parse).filter(r => r.player === 'BedTester') } catch { return [] } }
  const none = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  // The item is in the slot that /clear and /tests item leave it in: the first.
  const use = async () => {
    got.modal_form_request = []
    c.queue('mob_equipment', { runtime_entity_id: start.runtime_entity_id, item: none, slot: 0, selected_slot: 0, window_id: 'inventory' })
    await sleep(300)
    c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
      transaction_data: { action_type: 'click_air', trigger_type: 'player_input', block_position: { x: 0, y: 0, z: 0 }, face: 255, hotbar_slot: 0, hand: 'main_hand', held_item: none,
        player_pos: start.player_position, click_pos: { x: 0, y: 0, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
    await sleep(1000)
    return read()
  }

  op('deop BedTester')
  op('difficulty peaceful')
  op('clear BedTester')
  await sleep(1500)
  await run('/tests')
  check('a player who is no operator gets nothing', !read(), shown)
  op('give BedTester testbench:tests')
  await sleep(1000)
  check('not with the item either', !(await use()), shown)
  op('op BedTester')
  await sleep(1500)

  await use()
  check('the item opens the list', title() === 'flint:list:Tests' && labels().includes('Wool row') && labels().includes('Moving pictures'), [title(), labels()])
  save('list')
  await pick('Wool row')
  check('a test says what to look for', title() === 'flint:text:Wool row' && shown.content.includes('south side') && labels().includes('Start') && !labels().includes('Stop'), [title(), labels()])
  save('test')
  const seen = () => (got.add_entity || []).filter(e => e.entity_type === 'minecraft:fox').length
  got.add_entity = []
  await pick('Start', 2500)
  check('Start leaves the view free', !shown, shown)
  check('and the blocks are shown', seen() >= 7, seen())
  await use()
  check('the item then asks about the first wool', title() === 'flint:list:Red  1 of 8' && labels().includes('All right'), [title(), labels()])
  save('ask')
  await answer(null) // (Closing it loses nothing.)
  await use()
  for (const [n, a] of ['All right', 'All right', 'Wrong place', 'Not there', 'All right', 'All right', 'All right'].entries()) {
    check(`question ${n + 1}`, title().endsWith(`${n + 1} of 8`), title())
    await pick(a, 500)
  }
  await pick('Not there')
  check('after the last one it says thanks', title() === 'flint:text:Wool row' && shown.content.includes('All answered') && labels().includes('My answers'), shown && shown.content)
  const r = results()
  check('the answers are in the file', r.length === 8 && r[3].question === 'Green' && r[3].answer === 'Not there' && r[7].question === 'Black' && r[0].edition === 'bedrock' && r[0].test === 'look3', r)
  await pick('My answers')
  check('and can be looked over', title() === 'flint:list:My answers' && shown.buttons[2].text.includes('Wrong place'), shown && shown.buttons[2])
  save('answers')
  await pick('Yellow')
  await pick('All right')
  check('and changed', results().pop().question === 'Yellow' && results().pop().answer === 'All right', results().pop())
  got.remove_entity = []
  await pick('Stop', 1500)
  check('Stop clears it away', (got.remove_entity || []).length >= 7 && title() === 'flint:text:Wool row' && !labels().includes('Stop'), [(got.remove_entity || []).length, labels()])
  const old = shown
  op('deop BedTester')
  await sleep(1000)
  got.add_entity = []
  shown = old
  await pick('Start', 1500)
  check('an open screen starts nothing once they are no operator', seen() === 0, seen())
  c.close()
  console.log(failed ? `${failed} FAILED` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e.message); process.exit(1) })
