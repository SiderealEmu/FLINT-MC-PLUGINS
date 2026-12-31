// What a Bedrock player's game is told of the clouds, on a running Flint server with cumulus.wasm and
// online_mode off, reading console commands from a file or pipe:
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/cumulus_bedrock.js <port> <console file>
// With tempest.wasm beside it, and the word `tempest` at the end, it looks at the clouds of its storms instead.
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${JSON.stringify(detail)})`) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedCloud', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  c.on('error', e => console.log('ERR', e && e.message))
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  let asked = 0
  const coming = {}
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    asked = packs.length
    if (packs.length) answerPack('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { coming[p.pack_id] = { count: p.chunk_count, chunks: 0 }; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    const pack = coming[p.pack_id]
    if (++pack.chunks < pack.count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: pack.chunks })
    else if (Object.values(coming).length === asked && Object.values(coming).every(x => x.chunks >= x.count)) answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  // The clouds on the screen, by their ids, with what the game was told of each.
  const clouds = new Map()
  const move = q => [2, 3, 4].map(i => (q.floats.find(f => f.index === i) || {}).value || 0)
  const drawn = p => {
    if (!p.to) return move(p.properties)
    const part = p.takes ? Math.min((Date.now() - p.since) / 1000 / p.takes, 1) : 1
    return p.from.map((v, n) => v + (p.to[n] - v) * part)
  }
  let bytes = 0, told = 0, count = false, me
  c.on('add_entity', p => { if (p.entity_type.startsWith('cumulus:')) clouds.set(String(p.runtime_id), p) })
  c.on('remove_entity', p => clouds.delete(String(p.entity_id_self)))
  c.on('set_entity_data', p => {
    const s = clouds.get(String(p.runtime_entity_id))
    if (!s) return
    s.sent = p.properties
    // (On its way from where it is drawn now to where it was told to go.)
    const get = i => (p.properties.floats.find(f => f.index === i) || {}).value
    if (get(1) !== undefined) s.glide = get(1)
    if (get(2) !== undefined || get(4) !== undefined) {
      const from = drawn(s), last = s.to || move(s.properties)
      s.to = [2, 3, 4].map((i, n) => get(i) === undefined ? last[n] : get(i))
      Object.assign(s, { from, since: Date.now(), takes: s.glide || 0 })
    }
    ;(s.all = s.all || []).push(p.properties)
    if (count) { told++; bytes += 40 }
  })
  c.once('start_game', p => { me = p.player_position; c.queue('request_chunk_radius', { chunk_radius: 8 }) })
  c.on('move_player', p => { me = p.position })
  await new Promise(r => c.once('spawn', r))
  const con = async (line, ms) => { fs.appendFileSync(consoleFile, line + '\n'); await sleep(ms || 1500) }
  await con('weather clear')
  await con('gamemode creative BedCloud')
  await con('tp BedCloud 0 130 0', 4000)
  const away = p => Math.hypot(p.position.x - me.x, p.position.z - me.z)
  const all = () => [...clouds.values()]
  check('there are clouds', all().length > 5, all().length)
  check('their entities stand near the player', all().every(p => away(p) < 110), all().map(p => Math.round(away(p))))
  const scale = p => (p.metadata.find(m => m.key === 'scale') || {}).value
  check('and are drawn large', all().every(p => scale(p) === 64), scale(all()[0]))
  // (glide, x, y, z in sixteenths of a cloud's own size: `flint:glide` and `flint:move_*` are floats 1 to 4.)
  const num = p => Object.fromEntries((((p.sent && p.sent.floats) || (p.properties && p.properties.floats)) || []).map(f => [f.index, f.value]))
  // Of a model it has not drawn yet, the game takes move 2 for one that sets out from the entity's own place.
  const moves = p => [p.properties, ...(p.all || [])].map(q => ({ nth: ((q.ints || []).find(i => i.index === 5) || {}).value, glide: ((q.floats || []).find(f => f.index === 1) || {}).value }))
  check('they are on their way', all().filter(p => moves(p).some(m => m.glide === 7)).length > all().length / 2, all().slice(0, 2).map(moves))
  check('and none sets out from the ground', all().every(p => moves(p).every(m => m.nth !== 2 || !(m.glide > 0))), all().slice(0, 1).map(moves))
  // An entity in the ground is drawn black. (GROUND: the highest there is near 0, 0. A flat world's is -61.)
  const ground = +(process.env.GROUND || -61)
  check('their entities stand in the open', all().every(p => p.position.y >= ground + 7), all().map(p => Math.round(p.position.y)))
  if (process.argv[4] === 'tempest') {
    // Which model of its family, and where it is drawn.
    // (A family is in the order of its names as words: cloud0, cloud1, cloud10, ...)
    const names = [...Array(30).keys()].map(String).sort()
    const skin = p => +names[(p.properties.ints.find(i => i.index === 9) || {}).value]
    const at = p => { const m = drawn(p); return [p.position.x + m[0] * 4, p.position.y + m[1] * 4, p.position.z - m[2] * 4] }
    const dark = () => all().filter(p => skin(p) >= 10)
    check('a fair sky has white clouds only', dark().length === 0, all().map(skin))
    // None is new or goes in the middle of the sky: `near` has those that did, by how far away they were.
    let near = []
    const off = p => Math.round(Math.hypot(at(p)[0] - me.x, at(p)[2] - me.z))
    const seen = () => new Map(dark().map(p => [p, off(p)]))
    const watch = async secs => {
      near = []
      for (let had = seen(), n = 0; n < secs * 2; n++) {
        await sleep(500)
        const now = seen()
        for (const [p, d] of now) if (!had.has(p) && d < 400) near.push(d)
        for (const [p, d] of had) if (!now.has(p) && d < 400) near.push(-d)
        had = now
      }
    }
    await con('execute at BedCloud run tempest make rain 10 300', 6000)
    const first = dark().map(off)
    check('its clouds begin far away', first.every(d => d > 400), first)
    await watch(72)
    check('and roll in from there', near.length === 0, near)
    const above = dark().filter(p => Math.hypot(at(p)[0] - me.x, at(p)[2] - me.z) < 130)
    check('rain has its cover', dark().length > 6 && above.length > 0, [dark().length, above.map(p => at(p).map(Math.round))])
    check('40 blocks lower than fair clouds', dark().every(p => at(p)[1] > 214 && at(p)[1] < 225), dark().map(p => Math.round(at(p)[1])))
    const far = p => Math.hypot(p.position.x - me.x, p.position.y + 32 - me.y, p.position.z - me.z)
    check('and their entities near, also those overhead', dark().every(p => far(p) < 110), dark().map(p => Math.round(far(p))))
    count = true
    await sleep(15000)
    count = false
    console.log(`     in 15 s ${told} messages about ${clouds.size} clouds`)
    await con('tempest end', 100)
    await watch(110)
    check('they roll away with it', near.length === 0, near)
    check('until none is left', dark().length === 0, all().map(skin))
    console.log(failed ? `${failed} FAILED` : 'ALL PASS')
    process.exit(failed ? 1 : 0)
  }
  count = true
  await sleep(20000)
  count = false
  console.log(`     in 20 s ${told} messages about ${clouds.size} clouds`)
  const before = new Set(clouds.keys())
  await con('tp BedCloud 60 130 0', 3000)
  const kept = [...clouds.keys()].filter(k => before.has(k)).length
  check('after 60 blocks they have new entities, and none of the old stay', kept === 0 && clouds.size > 5, [kept, clouds.size])
  await con('execute as BedCloud run clouds far', 2500)
  check('the coloured ones', all().map(p => p.entity_type).sort().join() === ['blue', 'green', 'orange', 'purple', 'red', 'yellow'].map(n => 'cumulus:' + n).join(), all().map(p => p.entity_type))
  await con('execute as BedCloud run clouds fair', 2500)
  const fair = clouds.size
  await con('weather rain', 45000)
  check('rain brings more of them', clouds.size > fair, [fair, clouds.size])
  await con('execute as BedCloud run clouds off', 2500)
  check('off', clouds.size === 0, clouds.size)
  await con('weather clear')
  console.log(failed ? `${failed} FAILED` : 'ALL PASS')
  process.exit(failed ? 1 : 0)
}
main()
