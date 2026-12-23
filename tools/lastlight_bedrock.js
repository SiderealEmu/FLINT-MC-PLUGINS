// A Bedrock player goes through Lastlight's End, holds its items and meets its bosses, on a
// running Flint server with lastlight.wasm (offline mode, flat overworld, rcon on):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/lastlight_bedrock.js <port> <rcon port> [rcon password]
// A scripted client is not a console: it reads every packet but draws nothing.
const bedrock = require('bedrock-protocol')
const net = require('net')
const [port, rport, rpass] = [+process.argv[2], +process.argv[3], process.argv[4] || 'x']
const NAME = 'BedLight'
const sleep = ms => new Promise(r => setTimeout(r, ms))
const show = v => String(JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x)).slice(0, 300)
let bad = 0
const check = (what, ok, detail) => { if (!ok) bad++; console.log(ok ? 'PASS' : 'FAIL', what, show(detail)) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

function rcon() {
  const s = net.connect(rport, '127.0.0.1'), waiting = new Map()
  let buf = Buffer.alloc(0), next = 1
  s.on('data', d => {
    buf = Buffer.concat([buf, d])
    while (buf.length >= 4 && buf.length >= 4 + buf.readInt32LE(0)) {
      const n = buf.readInt32LE(0), w = waiting.get(buf.readInt32LE(4))
      waiting.delete(buf.readInt32LE(4))
      if (w) w(buf.slice(12, 2 + n).toString())
      buf = buf.slice(4 + n)
    }
  })
  const send = (type, text) => new Promise(resolve => {
    const id = next++, body = Buffer.from(text), b = Buffer.alloc(14 + body.length)
    b.writeInt32LE(10 + body.length, 0); b.writeInt32LE(id, 4); b.writeInt32LE(type, 8); body.copy(b, 12)
    waiting.set(id, resolve); s.write(b)
  })
  return send(3, rpass).then(() => ({ cmd: c => send(2, c), end: () => s.end() }))
}

async function main() {
  const r = await rcon()
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: NAME, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let log = [], closed = null, start
  const of = name => log.filter(l => l[0] === name).map(l => l[1])
  c.on('packet', d => log.push([d.data.name, d.data.params]))
  c.on('error', e => { bad++; console.log('ERR', e && e.message) })
  c.on('close', () => { closed = closed || 'closed' })
  c.on('disconnect', p => { closed = p })
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answer = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  let sent = 0
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    sent = packs.length
    if (packs.length) answer('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answer('completed', 'resourcepackstackfinished')
  })
  // The plugins' pack and, on newer servers, one with Java's look.
  const packs = new Map()
  c.on('resource_pack_data_info', p => { packs.set(p.pack_id, { want: Number(p.size), of: p.chunk_count, size: 0, chunks: 0 }); write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    const k = packs.get(p.pack_id)
    k.size += p.payload.length
    if (++k.chunks < k.of) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: k.chunks })
    else if (packs.size === sent && [...packs.values()].every(q => q.chunks === q.of)) answer('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answer('completed', 'resourcepackstackfinished'))
  // The library asks for land half a second in, which big packs outlast: ask again.
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise((resolve, reject) => { c.once('spawn', resolve); setTimeout(() => reject(new Error('no spawn after 30 s')), 30000) })
  c.queue('set_local_player_as_initialized', { runtime_entity_id: start.runtime_entity_id })
  for (let n = 0; n < 50 && [...packs.values()].some(q => q.size < q.want); n++) await sleep(100)
  check('the packs arrive whole', packs.size === sent && [...packs.values()].every(q => q.size === q.want), [...packs.values()])
  const items = ((of('item_registry')[0] || {}).itemstates || []).filter(i => i.name.startsWith('lastlight:'))
  const wanted = ['star_ingot', 'dawnbreaker', 'starfall_bow', 'star_helmet', 'moth_honey', 'star_compass', 'stargrazer_spawn_egg']
  check('the items are Bedrock items', items.length >= 31 && wanted.every(w => items.some(i => i.name === `lastlight:${w}`)), items.length)

  await r.cmd(`op ${NAME}`)
  await r.cmd(`gamemode creative ${NAME}`)
  await r.cmd('gamerule spawn_mobs false')
  for (const i of items) {
    log = []
    const said = await r.cmd(`item replace entity ${NAME} weapon.mainhand with ${i.name}`)
    let seen = /Unknown item/.test(said) // a block that is no item of Java's
    for (let n = 0; n < 20 && !seen; n++) {
      await sleep(50)
      seen = of('inventory_slot').some(p => p.item && p.item.network_id === i.runtime_id)
    }
    if (!seen) check(`${i.name} reaches the hand`, false, of('inventory_slot'))
  }
  check('every item was put in the hand', !closed, items.length)

  // The land: each biome is found, and its chunks arrive as the End's.
  const IN = 'execute in minecraft:the_end '
  log = []
  await r.cmd(IN + `run tp ${NAME} 1500 150 0`)
  await sleep(3000)
  check('the End is one change of dimension', show(of('change_dimension').map(p => p.dimension)) === '[2]', of('change_dimension').map(p => p.dimension))
  let good = 0, titles = 0
  const names = ['void_reef', 'gloamwood', 'moonmoss_meadow', 'chorus_tangle', 'starfall_fields', 'glass_wastes', 'dust_sea', 'rimeglass_shelf', 'umbral_reach', 'lumen_hollows', 'aerie']
  for (const b of names) {
    const at = /\[(-?\d+), (-?\d+), (-?\d+)\]/.exec(await r.cmd(IN + `positioned 0 80 0 run locate biome lastlight:${b}`))
    if (!at) { check(`${b} is found`, false, at); continue }
    log = []
    await r.cmd(IN + `run tp ${NAME} ${at[1]} ${at[2]} ${at[3]}`)
    await sleep(2500)
    const near = of('level_chunk').filter(k => k.dimension === 2).length + of('subchunk').length
    if (near > 0 || of('network_chunk_publisher_update').length) good++
    if (of('set_title').length) titles++
    if (closed) break
  }
  check('all eleven lands are walked through', good === 11 && !closed, [good, titles, closed])
  check('the lands say their names', titles >= 8, titles)

  // The places.
  for (const place of ['wayfarers_rest', 'unwritten_archive', 'shattered_court', 'starfall_crown', 'cloud_cloister', 'lost_vault']) {
    const at = /\[(-?\d+), [^,]+, (-?\d+)\]/.exec(await r.cmd(IN + `positioned 1500 60 0 run locate structure lastlight:${place}`))
    log = []
    if (at) await r.cmd(IN + `run tp ${NAME} ${at[1]} 100 ${at[2]}`)
    await sleep(4000)
    const who = [...new Set(of('add_entity').map(e => e.entity_type))]
    check(`${place} is visited`, at && !closed, [at && at[0], who, closed])
  }

  // Every creature, and the bosses with their bars and a while of their powers.
  await r.cmd(`execute in minecraft:overworld run tp ${NAME} 200 200 200`)
  await sleep(2500)
  await r.cmd('execute in minecraft:overworld run fill 185 198 185 215 198 215 minecraft:stone')
  await r.cmd(`execute in minecraft:overworld run tp ${NAME} 200 199 200`)
  await r.cmd('difficulty normal')
  for (const mob of ['stargrazer', 'lanternmoth', 'drifter', 'gloamling', 'shardback', 'riftstalker', 'husher', 'voidwisp', 'shepherd', 'astronomer']) {
    log = []
    await r.cmd(`execute in minecraft:overworld run summon lastlight:${mob} 203 199 203`)
    await sleep(700)
    check(`a ${mob} is seen`, of('add_entity').some(e => e.entity_type === `lastlight:mob_${mob}`) && !closed, of('add_entity').map(e => e.entity_type))
    await r.cmd('kill @e[type=!player]')
  }
  for (const [boss, title] of [['vesper', 'Vesper'], ['nameless', 'Nameless Keeper'], ['shardqueen', 'Shard Queen']]) {
    await r.cmd(`gamemode survival ${NAME}`)
    await r.cmd(`effect give ${NAME} minecraft:resistance 60 4 true`)
    log = []
    c.queue('command_request', { command: `/lastlight boss ${boss}`, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(14000)
    check(`${title} comes`, of('add_entity').some(e => e.entity_type === `lastlight:mob_${boss}`), of('add_entity').map(e => e.entity_type))
    check('  with a bar', of('boss_event').some(b => show(b).includes(title)), of('boss_event')[0])
    check('  still connected', !closed, closed)
    await r.cmd('lastlight clear')
    await r.cmd('kill @e[type=!player]')
    await sleep(500)
  }
  console.log(bad ? 'SOME FAILED' : 'ALL PASS')
  c.close(); r.end()
  setTimeout(() => process.exit(bad ? 1 : 0), 300)
}
main().catch(e => { console.log('FAIL', e); process.exit(1) })
