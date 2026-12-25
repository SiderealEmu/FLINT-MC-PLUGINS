// What a Bedrock player's game is told of moving light, on a running Flint server with torchlight.wasm
// (set up as tools/torchlight_bot.py says, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/torchlight_bedrock.js <port> <console file>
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedLamp', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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
  // Every block the player is told of, by place: the first layer, and the second, which wets it.
  const cells = [new Map(), new Map()]
  c.on('update_block', p => cells[p.layer === 0 ? 0 : 1].set([p.position.x, p.position.y, p.position.z].join(), p.block_runtime_id))
  const Y = -60, Z = 40
  await con('op BedLamp', 'gamerule spawn_mobs false', 'gamerule advance_time false', 'time set 18000', 'clear BedLamp', `tp BedLamp 0.5 ${Y} ${Z}.5`)
  await con(`setblock 3 ${Y + 4} ${Z} light[level=14]`, `setblock 4 ${Y + 4} ${Z} light[level=15]`, `setblock 5 ${Y + 4} ${Z} stone`, `setblock 6 ${Y} ${Z + 9} water`)
  await sleep(500)
  const of = (x, y, z, layer) => cells[layer || 0].get([x, y, z].join())
  const [fourteen, fifteen, stone, water] = [of(3, Y + 4, Z), of(4, Y + 4, Z), of(5, Y + 4, Z), of(6, Y, Z + 9)]
  await con(`fill 3 ${Y + 4} ${Z} 5 ${Y + 4} ${Z} air`, `setblock 6 ${Y} ${Z + 9} air`)
  const air = of(3, Y + 4, Z)
  check('every kind has a number of its own', new Set([fourteen, fifteen, stone, water, air]).size === 5 && fourteen !== undefined, [fourteen, fifteen, stone, water, air])
  const lights = () => [...cells[0]].filter(([, id]) => id === fourteen || id === fifteen).map(([at]) => at)
  check('nothing gives light at first', lights().length === 0, lights())
  await con('item replace entity BedLamp weapon.mainhand with torch')
  check('a torch in the hand lights up the place', lights().join('|') === `0,${Y + 1},${Z}` && of(0, Y + 1, Z) === fourteen, lights())
  await con(`tp BedLamp 5.5 ${Y} ${Z}.5`)
  await sleep(300)
  check('it goes along, and is gone where it was', lights().join('|') === `5,${Y + 1},${Z}` && of(0, Y + 1, Z) === air, lights())
  await con(`setblock 5 ${Y + 1} ${Z} stone`)
  check('a block that comes there is seen', of(5, Y + 1, Z) === stone, of(5, Y + 1, Z))
  await con(`setblock 5 ${Y + 1} ${Z} air`, 'item replace entity BedLamp weapon.mainhand with sea_lantern', `fill 3 ${Y} ${Z - 2} 7 ${Y + 3} ${Z + 2} water`)
  await sleep(1000)
  check('under water the water stays beside the light', of(5, Y + 1, Z) === fifteen && of(5, Y + 1, Z, 1) === water, [of(5, Y + 1, Z), of(5, Y + 1, Z, 1)])
  await con('clear BedLamp')
  check('then it is plain water again', of(5, Y + 1, Z) === water && of(5, Y + 1, Z, 1) === air, [of(5, Y + 1, Z), of(5, Y + 1, Z, 1)])
  await con(`fill 3 ${Y} ${Z - 2} 7 ${Y + 3} ${Z + 2} air`, `setblock 5 ${Y + 1} ${Z + 1} stone`, `summon item_frame 5 ${Y + 1} ${Z} {Facing:2b,Item:{id:"minecraft:apple"}}`)
  await sleep(1000)
  const frame = of(5, Y + 1, Z)
  await con('item replace entity BedLamp weapon.mainhand with torch')
  await sleep(500)
  check('an item frame is not hidden by a light', frame !== air && of(5, Y + 1, Z) === frame && lights().length <= 1, [frame, of(5, Y + 1, Z), lights()])
  await con('kill @e[type=item_frame]', `setblock 5 ${Y + 1} ${Z + 1} air`)
  await run('/lights off', 700)
  check('/lights off', lights().length === 0, lights())
  await run('/lights on', 700)
  check('/lights on', lights().length === 1, lights())
  console.log(failed ? `${failed} failed` : 'all passed')
  c.close()
  process.exit(failed ? 1 : 0)
}

main()
