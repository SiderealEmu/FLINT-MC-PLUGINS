// A Bedrock player sows, picks and reads the almanac with the Homegrown plugin on, on a running Flint
// server (offline mode, flat world, spawn_protection = 0, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/homegrown_bedrock.js <port> <console file>
// A scripted client reads every packet but draws nothing: how it looks needs a real device (the
// test "Homegrown: crops" in the Test Bench).
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const NAME = 'BedFarm'
const sleep = ms => new Promise(r => setTimeout(r, ms))
const short = v => String(JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x)).slice(0, 500)
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${short(detail)})`) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedFarm', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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
  const own = (((got.item_registry || [])[0] || {}).itemstates || []).map(i => i.name)
  check('seeds, fruit and dishes are real Bedrock items', ['corn_seeds', 'tomato', 'pizza', 'almanac', 'weather_glass', 'sprinkler'].every(n => own.includes(`homegrown:${n}`)), own.filter(n => n.startsWith('homegrown:')).length)

  const con = async (line, ms) => { fs.appendFileSync(consoleFile, line + '\n'); await sleep(ms || 120) }
  // Told by the console, as only operators may ask.
  await con(`op ${NAME}`, 600)
  const run = async (command, ms) => {
    got.text = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 400)
    return got.text.map(t => t.message + ' ' + (t.parameters || []).join(' '))
  }
  const is = async (x, y, z, block) => /pass|success/i.test((await run(`/execute if block ${x} ${y} ${z} ${block}`)).join(' '))
  const y = Math.round(start.player_position.y - 1.62)
  const at = { x: 0.5, y: y + 1.62, z: 0.5 }
  for (const l of ['gamerule random_tick_speed 0', 'gamerule spawn_mobs false', `fill -6 ${y} -3 6 ${y + 4} 6 air`, `fill -6 ${y - 1} 2 6 ${y - 1} 2 farmland[moisture=7]`,
    `gamemode survival ${NAME}`, `tp ${NAME} 0.5 ${y} 0.5`, `clear ${NAME}`, 'tell_plugins seasons:now {"season":"summer","biomes":["minecraft:plains"]}']) await con(l)
  await sleep(800)
  const empty = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  const use = (type, x, by, z, slot, item) => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
    transaction_data: { action_type: type, trigger_type: 'player_input', block_position: { x, y: by, z }, face: type === 'click_block' ? 1 : 255, hotbar_slot: slot, hand: 'main_hand', held_item: item,
      player_pos: at, click_pos: { x: 0.5, y: 1, z: 0.5 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
  const hold = async item => {
    await con(`clear ${NAME}`, 300)
    got.inventory_slot = []
    await con(`item replace entity ${NAME} hotbar.0 with ${item}`, 600)
    const s = (got.inventory_slot || []).filter(p => p.item && p.item.network_id).pop()
    return s ? s.item : empty
  }
  const form = async (act, ms) => {
    got.modal_form_request = []
    await act()
    await sleep(ms || 800)
    const f = (got.modal_form_request || []).pop()
    return f ? { id: f.form_id, ...JSON.parse(f.data) } : null
  }
  const answer = (id, data) => form(() => c.queue('modal_form_response', { form_id: id, has_response_data: true, data: JSON.stringify(data), has_cancel_reason: false }))

  let item = await hold('homegrown:tomato_seeds 4')
  use('click_block', 0, y - 1, 2, 0, item)
  await sleep(600)
  check('seeds are planted', await is(0, y, 2, 'homegrown:tomato_seeds[age=0]'), item.network_id)
  await con(`setblock 1 ${y} 2 homegrown:strawberry_seeds[age=3]`)
  await con(`setblock 2 ${y} 2 homegrown:corn_seeds[age=3]`)
  await hold('air')
  // A held button clicks again and again.
  for (let i = 0; i < 4; i++) { use('click_block', 1, y, 2, 0, empty); await sleep(60) }
  await sleep(700)
  check('a held click picks strawberries once', await is(1, y, 2, 'homegrown:strawberry_seeds[age=1]'))
  use('click_block', 2, y, 2, 0, empty)
  await sleep(800)
  check('corn is planted again', await is(2, y, 2, 'homegrown:corn_seeds[age=0]'))

  item = await hold('homegrown:almanac')
  let f = await form(() => use('click_block', 0, y, 2, 0, item))
  const body = f && [f.title, f.content, ...(f.buttons || []).map(b => b.text)].join(' ')
  check('the almanac tells of a plant', body && body.includes('Tomatoes') && body.includes('summer'), f)
  c.queue('modal_form_response', { form_id: f ? f.id : 0, has_response_data: false, has_cancel_reason: true, cancel_reason: 'closed' })
  await sleep(500)
  f = await form(() => run('/crops'))
  const names = f ? (f.buttons || []).map(b => b.text) : []
  check('/crops opens it, with a picture for every crop', ['Lettuce', 'Corn', 'Coffee'].every(n => names.some(t => t.includes(n))) && names.filter(t => t.startsWith('items/homegrown/')).length >= 15, f)
  if (process.argv[4]) fs.writeFileSync(`${process.argv[4]}/almanac.json`, JSON.stringify(f))
  const n = names.findIndex(t => t.includes('Corn'))
  if (n >= 0) f = await answer(f.id, n)
  check('a crop has its page', f && short(f).includes('summer and autumn'), f)

  for (const l of [`fill 3 ${y} 3 5 ${y + 2} 5 glass`, `setblock 4 ${y} 4 homegrown:weather_glass`, `setblock 4 ${y + 1} 4 air`]) await con(l, 200)
  await sleep(1200)
  check('a tiny greenhouse of glass counts', await is(4, y, 4, 'homegrown:weather_glass[shows=mild]'))
  c.close()
  console.log(failed ? `${failed} FAILED` : 'all passed')
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 60000)
main()
