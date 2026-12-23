// A Bedrock player gets advancements of the plugins and reads them in the Guide's screen, on a
// running Flint server with all plugins (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/advancements_bedrock.js <port> <console file> [folder for the forms]
const bedrock = require('bedrock-protocol')
const fs = require('fs')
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedFeats', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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
  // A panel's places: rows, tabs, buttons below; a button's words come after 36 letters.
  const labels = () => (shown && shown.buttons || []).map(b => b.text.slice(36).replace(/§./g, '').split('\n')[0].split(' - ')[0])
  const pick = async (text, ms) => answer(shown.buttons.findIndex((b, n) => labels()[n].startsWith(text)), ms)
  const title = () => shown && shown.title.replace(/§./g, '').trim()
  const save = name => out && fs.writeFileSync(`${out}/${name}.json`, JSON.stringify(shown))
  // A form that comes by itself.
  const wait = async want => { for (let i = 0; i < 100; i++) { await sleep(200); if ((got.modal_form_request || []).length && read() && title() === want) return } }

  // What a toast says, of those since the last look.
  const toasts = () => { const t = (got.toast_request || []).map(p => `${p.title} ${p.message}`.replace(/§./g, '')); got.toast_request = []; return t }
  await sleep(6000)
  const first = toasts()
  check('the start of a tab, which everybody has, brings no toast', !first.some(x => / (Skills|Waystones|Wildlands|Pangaea|Saga|Skywright)$/.test(x)), first)
  const give = async id => { fs.appendFileSync(consoleFile, `advancement grant BedFeats only ${id}\n`); await sleep(1200); return toasts() }
  let t = await give('armsmaster:combo')
  check('an advancement of a plugin brings one', t.length === 1 && t[0].includes('One, Two, Three'), t)
  t = await give('fathoms:deep/twilight')
  check('of any plugin', t.length === 1 && t[0].includes('Out of the Light'), t)
  t = await give('emberdeep:found/ashfall')
  check('a place that was found brings none: its name is shown already', !t.some(x => x.includes('Advancement')), t)
  t = await give('minecraft:story/mine_stone')
  check("nor do the game's own", !t.some(x => x.includes('Advancement')), t)

  await run('/advancements', 1500)
  read()
  check('/advancements opens a drawn list', title() && title().startsWith('flint:rows:ADVANCEMENTS') && ['Armsmaster', 'The Long Quiet', 'Wildlands'].every(n => labels().includes(n)), [title(), labels()])
  save('advancements')
  await pick('Armsmaster')
  check('a tab lists what there is to do', title() && title().startsWith('flint:rows:ARMSMASTER') && labels().includes('The Whole Rack'), [title(), labels()])
  save('advancements_tab')
  await pick('The Whole Rack')
  check('each has a page', title() === 'flint:text:THE WHOLE RACK' && shown.content.includes('Not done yet'), shown && shown.content)
  save('advancements_page')
  await pick('Back')
  await pick('Back')
  check('and the way back', title() && title().startsWith('flint:rows:ADVANCEMENTS'), title())
  await run('/menu')
  read()
  save('menu')
  check('the main menu has a button for it', labels().includes('Advancements'), labels())
  await pick('Advancements', 1500)
  check('which opens it', title() && title().startsWith('flint:rows:ADVANCEMENTS'), title())
  console.log(failed ? `${failed} failed` : 'all passed')
  c.close()
  process.exit(failed ? 1 : 0)
}
main()
