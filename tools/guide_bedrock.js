// A Bedrock player reads the Guide's menu, and as an operator switches Maps off and on, on a
// running Flint server with guide.wasm, create.wasm and maps.wasm (offline mode, reading
// console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/guide_bedrock.js <port> <console file>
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
    await sleep(ms || 700)
    return read()
  }
  const pick = async (text, ms) => answer(shown.buttons.findIndex(b => b.text.startsWith(text)), ms)
  const labels = () => (shown && shown.buttons || []).map(b => b.text)
  const title = () => shown && shown.title
  // A form that comes by itself.
  const wait = async want => { for (let i = 0; i < 100; i++) { await sleep(200); if ((got.modal_form_request || []).length && read() && title() === want) return } }

  await run('/guide')
  read()
  check('the list opens as a form', shown && shown.type === 'form' && labels().some(l => l.startsWith('Create\n')) && !labels().includes('Manage plugins'), labels())
  await pick('Create')
  check('a plugin has a page', title() === 'Create' && shown.content.includes('What it adds'), title())
  await pick('Spoilers')
  check('spoilers ask first', shown && shown.type === 'modal' && shown.button1 === 'Show me', shown)
  await answer(true)
  check('then show titles', labels().includes('Two odd clocks and an odd bell'), labels())
  await pick('Two odd clocks')
  check('then the spoiler', shown && shown.content.includes('explosion'), shown)

  fs.appendFileSync(consoleFile, 'op BedGuide\n')
  await sleep(700)
  await run('/guide maps')
  read()
  check('an operator may switch it off', labels().includes('Switch off'), labels())
  await pick('Switch off')
  got.modal_form_request = []
  c.queue('modal_form_response', { form_id: shown.id, has_response_data: true, data: 'true', has_cancel_reason: false })
  await wait('Maps')
  check('the menu comes back with it off', title() === 'Maps' && labels().includes('Switch on'), [title(), labels()])
  await pick('Switch on')
  got.modal_form_request = []
  c.queue('modal_form_response', { form_id: shown.id, has_response_data: true, data: 'true', has_cancel_reason: false })
  await wait('Maps')
  check('and on again', title() === 'Maps' && labels().includes('Switch off'), [title(), labels()])
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 90000)
main()
