// What a Bedrock player gets to see of the creatures of Unique Mobs: their shapes in the pack, their
// movements, the giant's bar and webs, and the giant's test in Test Bench. On a running Flint server with
// uniquemobs.wasm and testbench.wasm on a flat world (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/uniquemobs_bedrock.js <port> <console file> <plugins folder>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile, plugins] = [+process.argv[2], process.argv[3], process.argv[4]]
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'MobBed', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
  c.on('error', e => console.log('ERR', e && e.message))
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  const pack = []
  let info, size = 0, chunks = 0
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    if (packs.length) answerPack('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { info = p; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    size += p.payload.length
    pack.push(p.payload)
    if (++chunks < info.chunk_count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: chunks })
    else answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  let start
  // The library asks for chunks half a second after it joins, which is too early while a
  // bigger pack is still on its way. The game asks once it has started.
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise(r => c.once('spawn', r))
  await sleep(1000)
  check('the player is in the world', start !== undefined, size)
  const run = async (command, ms) => {
    got.modal_form_request = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 700)
  }
  // The last form that was shown, and its answer.
  let shown
  const read = () => { const f = (got.modal_form_request || []).pop(); shown = f ? { id: f.form_id, ...JSON.parse(f.data) } : undefined; return shown }
  const answer = async (value, ms) => {
    got.modal_form_request = []
    c.queue('modal_form_response', { form_id: shown.id, has_response_data: true, data: JSON.stringify(value), has_cancel_reason: false })
    await sleep(ms === undefined ? 700 : ms)
    return read()
  }
  // A panel's places: rows, tabs, buttons below; a button's words come after 36 letters.
  const labels = () => (shown && shown.buttons || []).map(b => b.text.slice(36).replace(/§./g, '').split('\n')[0].split(' - ')[0])
  const pick = async (text, ms) => answer(shown.buttons.findIndex((b, n) => labels()[n].startsWith(text)), ms)
  const title = () => shown && shown.title.replace(/§./g, '').trim()
  const op = command => fs.appendFileSync(consoleFile, command + '\n')
  const none = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  // The item is in the slot that /clear and /tests item leave it in: the first.
  const use = async () => {
    got.modal_form_request = []
    c.queue('mob_equipment', { runtime_entity_id: start.runtime_entity_id, item: none, slot: 0, selected_slot: 0, window_id: 'inventory' })
    await sleep(300)
    c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
      transaction_data: { action_type: 'click_air', trigger_type: 'player_input', block_position: { x: 0, y: 0, z: 0 }, face: 255, hotbar_slot: 0, hand: 'main_hand', held_item: none,
        player_pos: start.player_position, click_pos: { x: 0, y: 0, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
    await sleep(1000)
    return read()
  }

  const near = command => op(`execute at MobBed run ${command}`)
  const came = kind => (got.add_entity || []).filter(e => e.entity_type === kind)
  // The movements a creature was told to make, and waiting for one.
  // (The game is told a number: two for each movement of the shape, taken in turn.)
  const names = k => Object.keys(JSON.parse(fs.readFileSync(`${__dirname}/../plugins/uniquemobs/assets/mobs/${k}.animation.json`)).animations).map(n => n.split('.').pop()).sort()
  const moves = e => (got.set_entity_data || []).filter(d => String(d.runtime_entity_id) === String(e.runtime_id)).flatMap(d => d.properties.ints.filter(i => i.index === 0 && i.value > 0))
    .map(i => names(e.entity_type.split(':mob_')[1])[(i.value - 1) >> 1] || `? ${i.value}`)
  const until = async (secs, f) => { for (let i = 0; i < secs * 5; i++) { if (f()) return true; await sleep(200) } return false }

  for (const line of ['gamerule spawn_mobs false', 'gamerule mob_griefing false', 'difficulty normal', 'time set midnight', 'kill @e[type=!player]', 'op MobBed', 'gamemode creative MobBed']) op(line)
  await sleep(1500)
  const files = Buffer.concat(pack).toString('latin1')
  const kinds = ['dreadweave', 'weaverling', 'mosscrawl', 'glowspin', 'dunestalk', 'rimecrawl', 'briarfuse', 'rimefuse', 'emberfuse', 'stormfuse', 'splitfuse', 'fuseling', 'gravecrawl', 'rattler']
  check('every shape is in the pack', kinds.every(k => files.includes(k)), kinds.filter(k => !files.includes(k)))
  const known = JSON.stringify((got.available_entity_identifiers || []).pop() || {})
  check('the game knows every creature', kinds.every(k => known.includes(`uniquemobs:mob_${k}`)), kinds.filter(k => !known.includes(`uniquemobs:mob_${k}`)))
  got.add_entity = []
  for (const [i, k] of kinds.slice(1).entries()) near(`summon uniquemobs:${k} ~${i - 6} ~ ~6 {NoAI:1b}`)
  await sleep(1500)
  check('and is shown them as they are', kinds.slice(1).every(k => came(`uniquemobs:mob_${k}`).length === 1), kinds.slice(1).filter(k => came(`uniquemobs:mob_${k}`).length !== 1))

  op('kill @e[type=!player]')

  // A creeper's fuse, seen.
  got.add_entity = []; got.set_entity_data = []
  op('gamemode survival MobBed'); op('effect give MobBed minecraft:resistance 600 4 true')
  near('summon uniquemobs:rimefuse ~2 ~ ~')
  await until(5, () => came('uniquemobs:mob_rimefuse').length && moves(came('uniquemobs:mob_rimefuse')[0]).length)
  const fuse = came('uniquemobs:mob_rimefuse')[0]
  check('a creeper swells before it goes off', fuse && moves(fuse).some(m => m.includes('swell')), fuse && moves(fuse))
  await sleep(2500)

  // The giant, out of its test in the Tests menu.
  op('gamemode creative MobBed')
  op('give MobBed testbench:tests')
  await sleep(1000)
  got.add_entity = []; got.set_entity_data = []; got.boss_event = []
  await use()
  check('the Tests menu has the giant spider', labels().includes('Giant spider') && labels().includes('Spiders and creepers'), labels())
  await pick('Giant spider')
  await pick('Start', 2500)
  const giant = came('uniquemobs:mob_dreadweave')[0]
  check('Start brings the giant', !!giant, giant && giant.entity_type)
  if (giant) {
    near('tp MobBed ~ ~ ~5')
    await until(45, () => ['spit', 'hang', 'cling', 'climb', 'slam'].every(w => moves(giant).some(m => m.includes(w))))
    check('it spits, climbs, goes up on its thread, clings to the ceiling and slams down', ['spit', 'hang', 'cling', 'climb', 'slam'].every(w => moves(giant).some(m => m.includes(w))), [...new Set(moves(giant))])
    check('its name is on the bar', (got.boss_event || []).some(b => JSON.stringify(b, (k, x) => typeof x === 'bigint' ? x.toString() : x).includes('Dread Weaver')), (got.boss_event || []).length)
    check('its balls are seen', came('minecraft:snowball').length > 0, came('minecraft:snowball').length)
    check('nobody is hurt', !(got.set_health || []).some(h => h.health < 20), got.set_health)
  }
  await use()
  check('the item asks about its shape', title() && title().endsWith('1 of 4'), [title(), labels()])
  for (const a of ['Yes, it looks great', 'Yes', 'Yes', 'Yes']) await pick(a, 500)
  await pick('Stop', 1500)
  check('Stop takes it away', !!giant && (got.remove_entity || []).some(r => String(r.entity_id_self) === String(giant.unique_id)), labels())
  c.close()
  console.log(failed ? `${failed} FAILED` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e.message); process.exit(1) })
