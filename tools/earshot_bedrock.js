// What a Bedrock player's game is told to play in Earshot's listening rooms, on a running Flint server with
// earshot.wasm and testbench.wasm (flat creative world, commands from a file, level 4 for BedEar):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/earshot_bedrock.js <port> <console file> [file for what was played, for tools/earshot_listen.py]
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedEar', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
  c.on('error', e => console.log('ERR', e && e.message))
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  let asked = 0
  const coming = {} // Flint may send a pack of its own beside the plugins' one
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    asked = packs.length
    if (packs.length) answerPack('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { coming[p.pack_id] = { size: Number(p.size), count: p.chunk_count, got: 0, chunks: 0 }; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    const pack = coming[p.pack_id]
    pack.got += p.payload.length
    if (++pack.chunks < pack.count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: pack.chunks })
    else if (Object.values(coming).length === asked && Object.values(coming).every(x => x.chunks >= x.count)) answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  let start
  // The library asks for chunks half a second after it joins, which is too early while a
  // bigger pack is still on its way. The game asks once it has started.
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise(r => c.once('spawn', r))
  await sleep(1000)
  check('every pack arrives whole', asked > 0 && Object.values(coming).every(x => x.got === x.size), coming)
  const run = async (command, ms) => {
    got.text = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 400)
    return got.text.map(t => t.message)
  }
  const con = async (...lines) => { fs.appendFileSync(consoleFile, lines.join('\n') + '\n'); await sleep(700) }
  let where = null, title = ''
  const heard = []
  c.on('move_player', p => { where = p.position })
  c.on('set_title', p => { if (p.type === 'set_title') title = p.text })
  c.on('play_sound', p => { if (p.name.startsWith('earshot')) heard.push({ mode: title.includes('Real') ? 'real' : 'normal', at: Date.now(), name: p.name, x: p.coordinates.x / 8, y: p.coordinates.y / 8, z: p.coordinates.z / 8, volume: p.volume, pitch: p.pitch }) })
  await con('op BedEar', 'gamerule spawn_mobs false', 'gamerule advance_time false', 'clear BedEar', 'tp BedEar 0.5 -60 40.5')
  const rounds = []
  const round = async () => { heard.length = 0; await sleep(20600); rounds.push({ ear: where, heard: [...heard] }); return { normal: heard.filter(h => h.mode === 'normal'), real: heard.filter(h => h.mode === 'real') } }
  const kinds = l => [...new Set(l.map(h => h.name.split('_')[1]))].sort().join()

  await run('/earshot wall', 1500)
  const began = where
  check('the player is put into the room', began && began.y > -40, began)
  const [ox, oy, oz] = [began.x - 4.5, began.y - 1 - 1.62, began.z - 5.5] // the room's corner
  let r = await round()
  check('Normal plays the plain sounds alone', kinds(r.normal) === 'plain' && r.normal.length >= 6 && r.normal.every(h => h.volume === 1), kinds(r.normal))
  check('behind the wall it is muffled', kinds(r.real).includes('deep') && !kinds(r.real).includes('plain'), r.real.filter(h => h.name.includes('anvil')))
  const door = r.real.find(h => h.name.endsWith('dull'))
  check('and comes from the opening, on the left', door && door.x > began.x + 2, door)
  check('all of one sound comes at once', r.real.filter(h => h.name.includes('groan')).every((h, i, l) => h.at - l[0].at < 40), r.real.length)
  await con(`tp BedEar ${ox + 11.5} ${oy + 1} ${oz + 8.5}`)
  r = await round()
  check('at the opening it is clear', r.real.some(h => h.name.endsWith('plain') && h.volume > 0.2), r.real.filter(h => h.name.includes('anvil')))
  await con(`tp BedEar ${ox + 6.5} ${oy + 1} ${oz + 15.5}`)
  r = await round()
  check('beside it nothing is muffled', kinds(r.real) === 'plain,room', kinds(r.real))
  await con('earshot stop')
  check('and back again', Math.abs(where.x - 0.5) < 0.1 && where.y < -55, where)

  await run('/earshot cave', 1500)
  check('the player is put into the hall', where.y > -40, where)
  r = await round()
  check('the hall echoes', kinds(r.real) === 'cave,plain', r.real.filter(h => h.name.includes('anvil')))
  await con('earshot stop')
  const before = heard.length
  await sleep(3000)
  check('it is quiet afterwards', heard.length === before, heard.length - before)
  await run('/tests run earshot:wall', 1500)
  check('the test is in the Tests item', where.y > -40, where)
  await run('/tests stop', 1000)
  check('its Stop ends it', where.y < -55, where)
  if (process.argv[4]) fs.writeFileSync(process.argv[4], JSON.stringify(rounds))
  console.log(failed ? `${failed} FAILED` : 'ALL PASS')
  process.exit(failed ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e); process.exit(1) })
