// The minimap of a Bedrock player, on a running Flint server with maps.wasm (offline mode, a
// new world, the player BedMap an operator):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/maps_bedrock.js <port> [out folder]
// The map on the screen (a title that only the server's pack understands), beside real
// titles, the map that fills the screen, and the map to hold. In the out folder: the packs,
// and the maps as text.
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const port = +process.argv[2], out = process.argv[3]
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedMap', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
  c.on('error', e => console.log('ERR', e && e.message))
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  const packs = {}   // id_version -> { size, chunks }
  let offered = [], now
  c.once('resource_packs_info', p => {
    offered = p.texture_packs || []
    if (offered.length) answerPack('send_packs', 'downloading', offered.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => {
    now = packs[p.pack_id] = { size: Number(p.size), count: p.chunk_count, chunks: [] }
    write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 })
  })
  c.on('resource_pack_chunk_data', p => {
    now.chunks.push(p.payload)
    if (now.chunks.length < now.count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: now.chunks.length })
    else if (Object.keys(packs).length === offered.length) answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  let start
  // The library asks for chunks half a second after it joins, which is too early while a
  // bigger pack is still on its way. The game asks once it has started.
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise(r => c.once('spawn', r))
  await sleep(1000)
  const whole = Object.values(packs).map(p => [p.size, Buffer.concat(p.chunks).length])
  check('the packs arrive whole', whole.length === offered.length && whole.length >= 2 && whole.every(([a, b]) => a === b), whole)

  const run = async (command, ms) => {
    got.text = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 400)
    return got.text.map(t => t.message)
  }
  // Titles as they come, with their time.
  const titles = []
  c.on('set_title', p => titles.push([Date.now(), p.type, p.text, [p.fade_in_time, p.stay_time, p.fade_out_time]]))
  const maps = () => titles.filter(t => t[2].startsWith('flint_pic_'))
  const last = () => (maps().pop() || [0, '', ''])[2]
  const rows = t => t.slice(12).split('\n').filter(l => l)

  // (The name of the first biome shows for some seconds: the map comes after it.)
  const until = async ok => { for (let i = 0; i < 60 && !ok(); i++) await sleep(250) }
  await until(() => rows(last()).length >= 50)
  await sleep(2000)
  const map = last(), lines = rows(map)
  check('the map is on the screen, top right', map.startsWith('flint_pic_r_') && lines.length >= 50 && lines.every(l => l.length === lines[0].length && [...l].every(x => x >= '\uE800' && x <= '\uEFFF')), [lines.length, (lines[0] || '').length, map.length])
  check('of many colours', new Set(map).size > 20, new Set(map).size)
  if (out) {
    fs.mkdirSync(out, { recursive: true })
    Object.values(packs).forEach((p, i) => fs.writeFileSync(`${out}/pack${i}.zip`, Buffer.concat(p.chunks)))
    fs.writeFileSync(`${out}/map.txt`, map)
  }

  // A short title stands beside the map, which goes on: its words go as the subtitle, below the map's title.
  await run('/title BedMap times 5 40 5')
  await run('/title BedMap subtitle "New biome"')
  titles.length = 0
  await run('/title BedMap title "Plains"', 100)
  for (let i = 0; i < 12; i++) await run('/tp BedMap ~8 ~ ~', 300)
  const words = titles.findIndex(t => t[2] === 'flint_pic_t_Plains\n§rNew biome'), over = titles.findIndex((t, i) => i > words && t[1] === 'set_subtitle' && t[2] === '')
  const beside = titles.slice(words, over).filter(t => t[1] === 'set_title' && t[2].startsWith('flint_pic_r_') && rows(t[2]).length >= 50)
  check('a short title stands beside the map, which goes on', words >= 0 && over > words && new Set(beside.map(t => t[2])).size >= 4 && !titles.some(t => t[2] === 'Plains'), [words, over, beside.length])
  check('its words go when their time is over', over >= 0 && Math.abs(titles[over][0] - titles[words][0] - 2500) < 400, over >= 0 && titles[over][0] - titles[words][0])

  if (titles.some(t => t[2] === 'Plains')) console.log('NOTE the title went out alone: right for a Flint older than its PR 316 (the first public one with it is 630b2593), a fault in a newer one')

  // A long one has the screen to itself: the map waits, and goes on after it.
  await run('/title BedMap times 5 40 5')
  titles.length = 0
  await run('/title BedMap title "Hello, this has no room beside a map"', 100)
  for (let i = 0; i < 12; i++) await run('/tp BedMap ~8 ~ ~', 300)
  const hello = titles.find(t => t[2].includes('Hello')), after = maps().find(t => hello && t[0] >= hello[0])
  check('a long title is not cut short by the map', hello && after && after[0] - hello[0] >= 2600, hello && after && after[0] - hello[0])

  // The client has one set of times for titles: the map's and the real ones each get theirs.
  await until(() => rows(last()).length >= 50)
  await run('/title BedMap title "Again, this has no room beside a map"', 3500)
  const timesOf = ok => { const i = titles.findIndex(ok); return i < 0 ? [] : (titles.slice(0, i).filter(t => t[1] === 'set_durations').pop() || [])[3] }
  const own = timesOf(t => t[2].includes('Again')), drawn = timesOf(t => t[0] > after[0] - 1 && t[2].startsWith('flint_pic_'))
  check('titles and the map keep their own times', short([own, drawn]) === '[[5,40,5],[0,100,0]]', [own, drawn])

  // Each place it can stand, and off and on.
  await run('/minimap off')
  await until(() => last() === 'flint_pic_r_')
  check('/minimap off clears it', last() === 'flint_pic_r_', last().slice(0, 40))
  await run('/minimap on')
  await until(() => rows(last()).length >= 50)
  check('/minimap on brings it back', rows(last()).length >= 50, last().length)

  // The map that fills the screen: a picture with a mark of its own.
  let tick = 0n
  const st = { move: { x: 0, z: 0 }, flags: [], yaw: 0, pitch: 0, on: true, pos: start.player_position }
  c.on('move_player', p => { st.pos = p.position })
  const ticking = setInterval(() => st.on && c.queue('player_auth_input', {
    pitch: st.pitch, yaw: st.yaw, position: st.pos, move_vector: st.move, head_yaw: st.yaw,
    input_data: ['vertical_collision', ...st.flags], input_mode: 'game_pad', play_mode: 'normal', interaction_model: 'crosshair',
    interact_rotation: { x: 0, z: 0 }, tick: tick++, delta: { x: 0, y: 0, z: 0 },
    analogue_move_vector: st.move, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: st.move,
  }), 50)
  const big = () => titles.filter(t => t[2].startsWith('flint_pic_f_')).map(t => rows(t[2])).filter(r => r.length)
  // What is there once it stopped changing.
  const settled = async () => { await sleep(1800); const b = big(); return (b[b.length - 1] || []).join('\n') }
  const slot = n => c.queue('mob_equipment', { runtime_entity_id: start.runtime_entity_id, item: { network_id: 0 }, slot: n, selected_slot: n, window_id: 'inventory' })
  // Two maps are the same place when next to nothing differs: a leaf may have fallen.
  const same = (a, b) => a.length === b.length && [...a].filter((x, i) => x !== b[i]).length < a.length / 100
  const sneak = async () => {
    st.flags = ['sneak_down', 'sneaking', 'start_sneaking']
    await sleep(500)
    st.flags = ['stop_sneaking']
    await sleep(100)
    st.flags = []
  }
  // Sneaking before the map opens must not be the only time it hears of it.
  await sneak()
  slot(4)
  titles.length = 0
  await run('/map', 500)
  const first = await settled(), size = first.split('\n')
  check('/map fills the screen', size.length === 96 && size.every(l => l.length === 192), [size.length, (size[0] || '').length])
  check('with land on it', new Set(first).size > 12, new Set(first).size)
  check('the minimap is not drawn meanwhile', !titles.slice(-1)[0][2].startsWith('flint_pic_r_'), titles.length)
  if (out) fs.writeFileSync(`${out}/full.txt`, first)
  st.move = { x: -1, z: 0 }; st.flags = ['right']
  await sleep(1000)
  st.move = { x: 0, z: 0 }; st.flags = []
  const moved = await settled()
  check('the stick moves it', !same(moved, first), moved.length)
  st.yaw = 25
  const turned = await settled()
  check('looking about moves it', !same(turned, moved), turned.length)
  slot(3)
  const nearer = await settled()
  check('a slot to the left comes nearer', !same(nearer, turned), nearer.length)
  slot(4)
  const back = await settled()
// (New land may have been drawn meanwhile, where it was dark: at the right edge, as they came from the left.)
  const dark = turned.split('\n')[48].slice(-1)
  const other = [...turned].filter((x, i) => x !== dark && x !== back[i]).length
  check('and to the right goes back', back.length === turned.length && other < turned.length / 100, other)
  got.modal_form_request = []
  st.flags = ['jump_down', 'jumping', 'start_jumping']
  await sleep(300)
  st.flags = []
  await sleep(700)
  const form = got.modal_form_request.pop()
  check('jumping opens the menu', form && form.data.includes('Waypoint'), form)
  if (form) {
    if (out) fs.writeFileSync(`${out}/menu.json`, form.data)
    // The first button of the menu is a new waypoint: its form, filled in.
    c.queue('modal_form_response', { form_id: form.form_id, has_response_data: true, data: '0\n', has_cancel_reason: false })
    await sleep(700)
    const ask = got.modal_form_request.pop()
    const fields = ask ? JSON.parse(ask.data).content : []
    check('its form asks for a name', fields.some(f => f.type === 'input'), ask)
    if (ask) {
      const words = fields.map(f => f.type === 'input' ? 'Big rock' : f.type === 'label' ? null : f.type === 'toggle' ? false : 0)
      c.queue('modal_form_response', { form_id: ask.form_id, has_response_data: true, data: JSON.stringify(words) + '\n', has_cancel_reason: false })
      const marked = await settled()
      // Its name stands above, in the middle, where there was nothing.
      const name = m => new Set(m.split('\n').slice(1, 8).map(l => l.slice(60, 130)).join('')).size
      check('the waypoint is on the map', name(marked) > 1 && name(turned) === 1, [name(turned), name(marked)])
      if (out) fs.writeFileSync(`${out}/full-waypoint.txt`, marked)
      check('and in the list', (await run('/waypoint list')).some(t => t.includes('Big rock')), got.text)
    }
  }
  await sneak()
  await until(() => rows(last()).length >= 50 && last().startsWith('flint_pic_r_'))
  check('sneaking closes it, and the minimap is back', last().startsWith('flint_pic_r_') && rows(last()).length >= 50, last().slice(0, 30))
  await run('/waypoint remove Big rock')
  // The larger one, for a television: the last switch of the settings.
  got.modal_form_request = []
  await run('/minimap settings', 700)
  const set = got.modal_form_request.pop(), options = set ? JSON.parse(set.data).content : []
  check('the settings have a switch for a larger map', options.length && options[options.length - 1].text.includes('Large'), options.length)
  if (set) {
    c.queue('modal_form_response', { form_id: set.form_id, has_response_data: true, data: JSON.stringify(options.map((f, i) => i === options.length - 1 ? true : f.type === 'label' ? null : f.type === 'toggle' ? !!f.default : f.default || 0)) + '\n', has_cancel_reason: false })
    await sleep(500)
    titles.length = 0
    await run('/map', 500)
    const larger = await settled(), lines = larger.split('\n')
    check('and it comes', lines.length === 118 && lines.every(l => l.length === 236), [lines.length, lines[0].length])
    if (out) fs.writeFileSync(`${out}/full-large.txt`, larger)
    await sneak()
    await until(() => last().startsWith('flint_pic_r_'))
    check('sneaking closes it again', last().startsWith('flint_pic_r_'), last().slice(0, 30))
  }
  clearInterval(ticking)

  // The map to hold comes in the off hand, which the client only takes as a whole window.
  got.inventory_content = []; got.clientbound_map_item_data = []
  const said = await run('/minimap item', 1500)
  const off = got.inventory_content.filter(p => p.window_id === 'offhand').pop()
  check('/minimap item puts a map in the off hand at once', off && off.input[0].network_id !== 0, [said, off])
  check('and draws it', got.clientbound_map_item_data.some(p => (p.pixels || []).length > 0), got.clientbound_map_item_data.length)
  got.inventory_content = []
  await run('/minimap item')
  const gone = got.inventory_content.filter(p => p.window_id === 'offhand').pop()
  check('and takes it back', gone && gone.input[0].network_id === 0, gone)

  console.log(failed ? `${failed} failed` : 'all passed')
  c.close(); process.exit(failed ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e); process.exit(1) })
