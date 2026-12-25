// What a Bedrock player's game is told of an eruption, on a running Flint server with caldera.wasm
// (set up as tools/caldera_bot.py says, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/caldera_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
const short = v => (JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x) || 'nothing').slice(0, 400)
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${short(detail)})`) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'LavaBed', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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
  const seen = {}, count = (what, n = 1) => { seen[what] = (seen[what] || 0) + n }
  const others = new Set(), flung = new Map()
  c.on('packet', d => {
    const { name, params } = d.data
    if (name === 'spawn_particle_effect') count(params.particle_name)
    else if (name === 'camera_shake') count('shake')
    else if (name === 'play_sound') count(params.name)
    else if (name === 'player_fog') count(params.stack.length ? `fog ${params.stack.join()}` : 'fog gone')
    else if (name === 'add_entity') { count(params.entity_type); if (/smoke_(clot|great)/.test(params.entity_type)) flung.set(String(params.runtime_id), 0) }
    else if (/animate_entity|set_entity_data|move_entity|move_entity_delta/.test(name)) for (const id of [params.runtime_entity_id, params.runtime_id, ...(params.runtime_entity_ids || [])]) if (flung.has(String(id))) flung.set(String(id), flung.get(String(id)) + 1)
    else if (/partic|level_event|fog|shake|sound/.test(name)) others.add(name)
  })
  await con('op LavaBed', 'gamerule spawn_mobs false', 'time set 3000', 'gamemode creative LavaBed', 'tp LavaBed 0.5 -20 0.5 0 0')
  await con('execute as LavaBed at @s run fill ~-2 ~-1 ~-2 ~2 ~-1 ~2 glass')
  await run('/volcano raise lesser', 25000)
  await run('/volcano erupt giant', 60000)
  const named = re => Object.keys(seen).filter(k => re.test(k)).reduce((n, k) => n + seen[k], 0)
  check('smoke of blocks is shown', named(/smoke_lump/) > 100, seen)
  check('it bursts into crumbs and has embers in it', named(/smoke_crumbs/) > 20 && named(/smoke_embers/) > 20, [named(/smoke_crumbs/), named(/smoke_embers/)])
  check('embers too', named(/caldera:ember/) > 10, others.size)
  check('clots of lava leap out', named(/smoke_clot/) > 30, named(/smoke_clot/))
  check('a great rock flies, with embers in it', named(/smoke_great_boulder/) > 0 && named(/smoke_great_glow/) > 0, named(/smoke_great/))
  const moves = [...flung.values()]
  check('they move on along their way', moves.filter(n => n > 4).length > moves.length / 2, moves.slice(0, 40))
  check('rocks fly', named(/falling_block/) > 5, seen['minecraft:falling_block'])
  check('the ground shakes', seen.shake > 1, seen.shake)
  check('it rumbles and blasts', named(/caldera.rumble/) > 1 && named(/caldera.eruption/) > 0, 0)
  check('the air is thick with ash', named(/^fog .*caldera:ash/) > 0, Object.keys(seen).filter(k => k.startsWith('fog')))
  await con('volcano calm', 'tp LavaBed 900.5 -20 0.5')
  await sleep(5000)
  check('and clear again far away', seen['fog gone'] > 0, 0)
  c.close()
  process.exit(failed ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e); process.exit(1) })
