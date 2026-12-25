// What a Bedrock player hears with Earshot, on a running Flint server with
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
  c.on('play_sound', p => heard.push({ mode: title.includes('Real') ? 'real' : 'normal', at: Date.now(), name: p.name, x: p.coordinates.x / 8, y: p.coordinates.y / 8, z: p.coordinates.z / 8, volume: p.volume, pitch: p.pitch }))
  // How loud it is at the player's ears.
  const loud = h => h.volume * Math.max(0, 1 - Math.hypot(h.x - ear[0], h.y - ear[1], h.z - ear[2]) / 16)
  let ear = [0.5, -58.38, 40.5]
  await con('op BedEar', 'gamerule spawn_mobs false', 'gamerule advance_time false', 'clear BedEar', `tp BedEar 0.5 -60 40.5`)
  // Plays a chest at a place and says what comes of it.
  const chest = async (x, y, z) => {
    heard.length = 0
    await con(`playsound minecraft:block.chest.open block @a ${x} ${y} ${z} 1 1`)
    const all = heard.filter(h => h.name.includes('chest'))
    return { first: all[0], n: all.length, late: all.slice(1), loud: all[0] ? loud(all[0]) : 0, all }
  }
  await sleep(1500)
  await chest(0.5, -59, 48.5) // (Its blocks are looked at now.)
  await sleep(1000)

  const open = await chest(0.5, -59, 48.5)
  check('in the open a sound is as ever', open.n === 1 && open.first.volume === 1 && Math.abs(open.first.z - 48.5) < 0.2, open)
  await con('fill -20 -60 44 20 -50 45 stone')
  await sleep(1500)
  const wall = await chest(0.5, -59, 48.5)
  check('behind a wall it is quieter', wall.n === 1 && wall.loud > 0.02 && wall.loud < open.loud * 0.6, [open.loud, wall])
  await con('fill 4 -60 44 5 -57 45 air')
  await sleep(1500)
  const round = await chest(0.5, -59, 48.5)
  check('with an opening it comes from there', round.first && round.first.x > 2.5 && round.loud > wall.loud * 1.1 && round.loud < open.loud, [wall.loud, round])
  await con('fill -20 -60 44 20 -50 45 air')
  await sleep(1500)
  check('and is clear again without the wall', (await chest(0.5, -59, 48.5)).first.volume === 1, '')

  // A hall of stone.
  await con('fill -14 -61 26 15 -48 55 stone', 'fill -13 -60 27 14 -49 54 air')
  await sleep(3500)
  const hall = await chest(0.5, -59, 48.5)
  check('a hall echoes, softer and softer', hall.n === 4 && hall.first.volume === 1 && hall.late.every((h, i, l) => h.at - hall.first.at > 60 && (!i || loud(h) < loud(l[i - 1]))), hall.all.map(h => [h.at - hall.first.at, +loud(h).toFixed(3)]))
  heard.length = 0
  await con('summon tnt 0.5 -60 50.5 {fuse:1}', 'gamerule tnt_explodes true')
  await sleep(900)
  check('a blast rumbles on', heard.some(h => h.name.includes('explode')) && heard.filter(h => h.name.startsWith('earshot')).length === 4, heard.map(h => h.name))
  check('and is told of in Bedrock\'s way', (got.level_event_generic || []).length > 0, Object.keys(got).filter(k => k.includes('level')))
  const off = await run('/earshot', 800)
  check('who switches it off', off.some(t => t.includes('are off')), off)
  await con('fill -20 -60 44 20 -50 45 stone')
  await sleep(1500)
  const plain = await chest(0.5, -59, 48.5)
  check('hears the game\'s own', plain.n === 1 && plain.first.volume === 1, plain)
  await run('/earshot', 800)
  await sleep(1500)
  check('and has it back', (await chest(0.5, -59, 48.5)).loud < open.loud * 0.8, '')
  await con('fill -20 -61 26 20 -48 55 air', 'fill -20 -61 26 20 -61 55 grass_block', 'tp BedEar 0.5 -60 40.5')

  // The rooms to compare in.
  const rounds = []
  const listen = async () => { heard.length = 0; await sleep(20600); rounds.push({ ear: where, heard: [...heard] }); return { normal: heard.filter(h => h.mode === 'normal'), real: heard.filter(h => h.mode === 'real') } }
  await run('/earshot wall', 1500)
  const began = where
  check('the player is put into the room', began && began.y > -40, began)
  let r = await listen()
  check('Normal plays the plain sounds alone', r.normal.length >= 6 && r.normal.every(h => h.volume === 1), r.normal.length)
  const anvil = r.real.find(h => h.name.includes('anvil'))
  check('Realistic comes from the opening, on the left', anvil && anvil.x > began.x + 2, anvil)
  await con('earshot stop')
  check('and back again', Math.abs(where.x - 0.5) < 0.1 && where.y < -55, where)
  await run('/earshot cave', 1500)
  r = await listen()
  check('the hall echoes', r.real.length > r.normal.length * 2, [r.normal.length, r.real.length])
  await con('earshot stop')
  await sleep(700)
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
