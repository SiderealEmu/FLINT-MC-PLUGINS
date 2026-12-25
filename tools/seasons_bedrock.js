// What a Bedrock player's game is told of the seasons, on a running Flint server with seasons.wasm
// (set up as tools/seasons_bot.py says, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/seasons_bedrock.js <port> <console file>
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedYear', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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
  const defs = got.biome_definition_list[0], names = defs.string_list
  const of = name => defs.biome_definitions.find(d => names[d.name_index] === name)
  const looks = defs.biome_definitions.filter(d => names[d.name_index].startsWith('seasons:'))
  const ids = new Set(looks.map(d => d.biome_id))
  check('every look has an id of its own', looks.length === ids.size && looks.length >= 140 && Math.min(...ids) >= 30000, [looks.length, ids.size])
  const winter = of('seasons:winter/minecraft/plains'), autumn = of('seasons:autumn/minecraft/plains')
  check('winter is cold and autumn is not', winter && autumn && winter.temperature < 0.15 && autumn.temperature > 0.5, [winter && winter.temperature, autumn && autumn.temperature])
  // An id in a chunk's biome palette is a zigzag varint.
  const coded = id => { let z = id * 2; const out = []; while (z > 127) { out.push((z & 127) | 128); z >>>= 7 } out.push(z); return Buffer.from(out) }
  const wear = def => (got.level_chunk || []).filter(k => k.payload.includes(coded(def.biome_id))).length
  await con('op BedYear', 'gamerule spawn_mobs false', 'gamerule advance_time false', 'weather clear', 'tp BedYear 0.5 -54 0.5')
  const spring = of('seasons:spring/minecraft/plains')
  check('the land wears spring on joining', wear(spring) > 50, wear(spring))
  // What the ground is after a command, asked of the server.
  const snowy = async () => (await run('/execute if block 5 -60 5 minecraft:snow', 400)).join()
  for (const [words, def] of [['autumn 50', autumn], ['winter 50', winter]]) {
    got.level_chunk = []
    got.set_title = []
    await run(`/season set ${words}`, 11000)
    check(`${words}: the chunks come again and wear it`, wear(def) > 50, [wear(def), got.level_chunk.length])
    check(`${words}: a title says so`, got.set_title.some(p => JSON.stringify(p).toLowerCase().includes(words.split(' ')[0])), got.set_title.map(p => p.text))
  }
  const cold = await snowy()
  check('snow lies in winter', /passed/i.test(cold), cold)
  const said = (await run('/season', 500)).join(' ')
  check('/season tells of it', said.includes('Winter'), said)
  got.level_chunk = []
  await run('/season set summer 20', 9000)
  const warm = await snowy()
  check('and is gone in summer', /failed/i.test(warm), warm)
  const worn = looks.filter(l => wear(l) > 0).map(l => names[l.name_index])
  check('summer is the land as it is: the chunks come again without a look', got.level_chunk.length > 50 && !worn.length, [got.level_chunk.length, worn])
  console.log(failed ? `${failed} failed` : 'all passed')
  c.close()
  process.exit(failed ? 1 : 0)
}

main()
