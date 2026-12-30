// A Bedrock player meets the mobs of Mobwright and makes one in the workshop. On a running Flint server with
// mobwright.wasm on a flat world (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/mobwright_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const form = require('./panel_form')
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'MwBed', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
  c.on('error', e => console.log('ERR', e && e.message))
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  const pack = []
  let info, size = 0, chunks = 0
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    if (packs.length) answerPack('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { info = p; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    size += p.payload.length
    pack.push(p.payload)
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
  const op = async (...lines) => { fs.appendFileSync(consoleFile, lines.join('\n') + '\n'); await sleep(500) }
  let shown
  const read = () => { const f = (got.modal_form_request || []).pop(); shown = f ? { id: f.form_id, ...JSON.parse(f.data) } : undefined; return shown }
  const run = async (command, ms) => {
    got.modal_form_request = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 700)
    return read()
  }
  const answer = async value => {
    if (!shown) return undefined
    got.modal_form_request = []
    c.queue('modal_form_response', { form_id: shown.id, has_response_data: true, data: JSON.stringify(value), has_cancel_reason: false })
    await sleep(600)
    return read()
  }
  const names = () => (form.read(shown).buttons || []).map(b => b && b.name)
  const pick = async text => {
    const n = names().findIndex(b => b && b.startsWith(text))
    if (n < 0) check(`there is "${text}"`, false, names())
    return answer(n)
  }
  // Fills in a form: what is not named stays as it is.
  const fill = async values => {
    const all = (shown.content || []).map(f => {
      const key = Object.keys(values).find(k => (f.text || '').startsWith(k))
      if (key) { const v = values[key]; delete values[key]; return v }
      return f.type === 'label' ? null : f.default === undefined ? '' : f.default
    })
    if (Object.keys(values).length) check('the form has all its fields', false, [Object.keys(values), shown])
    return answer(all)
  }
  const came = kind => (got.add_entity || []).filter(e => e.entity_type.includes(kind))
  const until = async (secs, f) => { for (let i = 0; i < secs * 5; i++) { if (f()) return true; await sleep(200) } return !!f() }
  const said = () => short((got.text || []).map(t => t.message || (t.content && t.content.message) || t)).replace(/§./g, '')

  await op('gamerule spawn_mobs false', 'difficulty normal', 'time set midnight', 'op MwBed', 'gamemode creative MwBed')
  await sleep(700)
  const files = Buffer.concat(pack).toString('latin1')
  check('the shape is in the pack', files.includes('slaghulk'), size)
  got.add_entity = []; got.add_player = []; got.boss_event = []
  await run('/mobwright call frostking', 1500)
  const king = came('frostking')[0] || (got.add_player || [])[0]
  check('the Frost King is seen as he is', !!king, [king && king.entity_type, (got.add_entity || []).map(e => e.entity_type)])
  check('with his bar', (got.boss_event || []).some(b => short(b).includes('Frost King')), got.boss_event)
  await op('gamemode survival MwBed', 'effect give MwBed resistance 60 4 true')
  got.level_event = []; got.spawn_particle_effect = []
  await sleep(9000)
  const dust = [...(got.spawn_particle_effect || []), ...(got.level_event || [])].length
  check('rings and sparks are seen', dust > 20, dust)
  await op('mobwright clear', 'gamemode creative MwBed')
  got.add_entity = []; got.set_entity_data = []
  await run('/mobwright call slaghulk', 1200)
  const hulk = came('slaghulk')[0]
  check('the Slag Hulk is seen as he is', !!hulk, hulk && hulk.entity_type)
  await op('gamemode survival MwBed')
  const moves = () => (got.set_entity_data || []).filter(d => hulk && String(d.runtime_entity_id) === String(hulk.runtime_id)).flatMap(d => d.properties.ints.filter(i => i.value > 0).map(i => i.value))
  check('and makes his movements', await until(14, () => new Set(moves()).size > 1), [...new Set(moves())])
  await op('mobwright clear', 'gamemode creative MwBed')

  await run('/mobwright')
  check('the workshop', shown && names().some(n => n && n.startsWith('Frost King')) && names().includes('New mob'), shown && [form.read(shown).title, form.read(shown).look, names()])
  await pick('New mob')
  await fill({ 'Its id': 'bog_troll', 'Its name': 'Bog Troll', 'Under it': 'zombie' })
  check('a new mob is made', shown && form.read(shown).title.includes('Bog Troll'), shown && names())
  await pick('Strengths')
  await fill({ Health: '66', 'Size': 2 })
  await pick('Abilities')
  await pick('New ability')
  await pick('Slam')
  await fill({ 'Reach': 7, 'When': 2 })
  check('with an ability', shown && names().some(n => n && n.startsWith('Slam')), shown && form.read(shown).buttons.map(b => b && [b.name, b.value]))
  await pick('Slam')
  const reach = shown && (shown.content || []).find(f => (f.text || '').startsWith('Reach'))
  check('which it keeps', reach && reach.default === 7 && shown.content.find(f => f.type === 'dropdown').default === 2, shown && shown.content)
  await fill({ 'Take it out': true })
  check('and loses again', shown && !names().some(n => n && n.startsWith('Slam')), shown && names())
  await pick('Back')
  got.add_entity = []; got.text = []
  await pick('Call one')
  await sleep(500)
  check('it comes', came('minecraft:zombie').length === 1, [said(), (got.add_entity || []).map(e => e.entity_type)])
  await run('/mobwright')
  await pick('Bog Troll')
  await pick('Delete')
  await answer(typeof shown.button1 === 'string' ? true : 0)
  check('and is gone', shown && !names().some(n => n && n.startsWith('Bog Troll')), shown && names())
  c.close()
  console.log(failed ? `${failed} FAILED` : 'all passed')
  process.exit(failed ? 1 : 0)
}

main()
