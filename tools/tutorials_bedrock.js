// A Bedrock player goes through every tutorial, on a running Flint server with guide.wasm and the
// plugins with tutorials (offline mode):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/tutorials_bedrock.js <port> [folder for the forms]
// `tools/panel_preview.py` checks the forms it keeps against the pack, and draws them.
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const panel = require('./panel_form')
const [port, out] = [+process.argv[2], process.argv[3]]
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedPupil', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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
  const answer = async value => {
    got.modal_form_request = []
    c.queue('modal_form_response', { form_id: shown.id, has_response_data: true, data: JSON.stringify(value), has_cancel_reason: false })
    for (let i = 0; i < 40 && !(got.modal_form_request || []).length; i++) await sleep(50)
    return read()
  }
  // A panel's places: rows, tabs, buttons below; panel_form.js reads them.
  const labels = () => panel.read(shown).buttons.map(b => b ? b.name.split(' - ')[0] : '')
  const pick = async text => answer(shown.buttons.findIndex((b, n) => labels()[n].startsWith(text)))
  const title = () => { const p = panel.read(shown); return shown && `flint:${p.kind}:${p.title}` }
  const save = name => out && fs.writeFileSync(`${out}/${name}.json`, JSON.stringify(shown))

  await run('/tutorial')
  read()
  check('/tutorial lists the plugins', title() === 'flint:list:Tutorials' && labels().includes('Create'), [title(), labels()])
  save('tutorials')
  await pick('Create')
  check('a plugin has lessons', title().startsWith('flint:lesson:Create') && labels().includes('Rotational Power'), [title(), labels()])
  save('lessons')
  // Every plugin with lessons, from its file's name, and all that `list.txt` says was drawn.
  const guide = `${__dirname}/../plugins/guide`
  const names = new Set()
  for (const file of fs.readdirSync(`${guide}/data/tutorials`)) {
    await run(`/tutorial ${file.replace('.toml', '')}`)
    if (!read()) { check(`/tutorial opens the lessons of ${file}`, false, got.text); continue }
    for (let n = 0; n < 200 && shown; n++) {
      const name = shown.buttons[shown.buttons.length - 1].text
      if (!shown.title.startsWith('flint:lesson:') || !/^[a-z0-9_]+$/.test(name) || !shown.content) { check('a step has its animation and its words', false, shown); break }
      if (names.has(name)) break // (Next leads on into the next plugin's lessons.)
      names.add(name)
      save(`scene_${name}`)
      if (!labels().some(l => l.startsWith('Next'))) break
      await pick('Next')
    }
  }
  const drawn = fs.readFileSync(`${guide}/assets/tutorials/list.txt`, 'utf8').split('\n').filter(l => l).map(l => l.split('|')[0])
  check('Next goes through all of them', drawn.length > 0 && drawn.every(n => names.has(n)), drawn.filter(n => !names.has(n)))
  await run('/tutorial belts')
  read()
  check('a lesson opens by its name', shown && title().startsWith('flint:lesson:Create') && /§e/.test(shown.buttons[labels().indexOf('Mechanical Belts')].text), title())
  await pick('All tutorials')
  check('and leads back to the list', title() === 'flint:list:Tutorials', title())
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 90000)
main()
