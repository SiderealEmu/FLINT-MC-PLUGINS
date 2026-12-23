// The minimap of a Bedrock player, on a running Flint server with maps.wasm (offline mode, a
// new world, the player BedMap an operator):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/maps_bedrock.js <port> [out folder]
// The map on the screen (a title that only the server's pack understands), beside real
// titles, and the map to hold. In the out folder: the packs, and the last map as text.
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const port = +process.argv[2], out = process.argv[3]
const sleep = ms => new Promise(r => setTimeout(r, ms))
const short = v => JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x).slice(0, 400)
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

  // A real title has the screen to itself: the map waits, and goes on after it.
  await run('/title BedMap times 5 40 5')
  titles.length = 0
  await run('/title BedMap title "Hello"', 100)
  for (let i = 0; i < 12; i++) await run('/tp BedMap ~8 ~ ~', 300)
  const hello = titles.find(t => t[2].includes('Hello')), after = maps().find(t => hello && t[0] >= hello[0])
  check('a real title is not cut short by the map', hello && after && after[0] - hello[0] >= 2600, hello && after && after[0] - hello[0])

  // The client has one set of times for titles: the map's and the real ones each get theirs.
  await until(() => rows(last()).length >= 50)
  await run('/title BedMap title "Again"', 3500)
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
