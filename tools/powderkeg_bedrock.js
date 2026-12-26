// Whether a Bedrock player can load and fire Powderkeg's guns and is shown what they do, on a running Flint server with
// powderkeg.wasm (set up as tools/powderkeg_bot.py says, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/powderkeg_bedrock.js <port> <console file>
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'PowderBed', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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
  const moved = new Map()
  let blocks = []
  c.on('packet', d => {
    const { name, params } = d.data
    if (name === 'spawn_particle_effect') count(params.particle_name)
    else if (name === 'camera_shake') count('shake')
    else if (name === 'play_sound') count(params.name)
    else if (name === 'update_block') blocks.push(params)
    else if (name === 'add_entity') { count(params.entity_type); if (/round_shot|ball/.test(params.entity_type)) moved.set(String(params.runtime_id), 0) }
    else if (/animate_entity|set_entity_data|move_entity|move_entity_delta/.test(name)) for (const id of [params.runtime_entity_id, params.runtime_id, ...(params.runtime_entity_ids || [])]) if (moved.has(String(id))) moved.set(String(id), moved.get(String(id)) + 1)
  })
  const named = re => Object.keys(seen).filter(k => re.test(k)).reduce((n, k) => n + seen[k], 0)
  // The items and blocks of ours the game was told of.
  const words = JSON.stringify([start, got.item_registry], (k, x) => typeof x === 'bigint' ? x.toString() : x)
  for (const what of ['musket', 'musket_loaded', 'blunderbuss', 'cannon', 'mortar', 'swivel_gun', 'rocket_rack', 'powder_keg', 'grenade']) check(`the game knows powderkeg:${what}`, words.includes(`powderkeg:${what}"`), 0)

  await con('op PowderBed', 'gamerule spawn_mobs false', 'gamemode survival PowderBed', 'tp PowderBed 0.5 100 0.5 0 0', 'effect give PowderBed resistance infinite 4 true')
  await con('fill -6 99 -6 6 99 40 stone', 'tp PowderBed 0.5 100 0.5 0 0', 'clear PowderBed')
  await sleep(1500)
  const feet = { x: 0.5, y: 101.62, z: 0.5 }
  const hand = async () => { const said = []; got.text = []; await run('/data get entity @s SelectedItem', 500); return short(got.text) }
  const none = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  const send = (type, data) => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: type, actions: [], transaction_data: data } })
  const use = () => send('item_use', { action_type: 'click_air', trigger_type: 'player_input', block_position: { x: 0, y: 0, z: 0 }, face: 255, hotbar_slot: 0, hand: 'main_hand', held_item: none,
    player_pos: feet, click_pos: { x: 0, y: 0, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' })
  const letGo = () => send('item_release', { action_type: 'release', hotbar_slot: 0, held_item: none, head_pos: feet, hand: 'main_hand' })
  const give = async (item, n = 1) => {
    await con(`item replace entity PowderBed hotbar.0 with powderkeg:${item} ${n}`)
    c.queue('mob_equipment', { runtime_entity_id: start.runtime_entity_id, item: none, slot: 0, selected_slot: 0, window_id: 'inventory' })
    await sleep(300)
  }

  await give('musket')
  await con('give PowderBed powderkeg:paper_cartridge 4')
  use()
  await sleep(3700)
  check('holding use loads a musket', /musket_loaded/.test(await hand()), await hand())
  await give('musket_loaded')
  use()
  await sleep(1200)
  letGo()
  await sleep(1200)
  const after = await hand()
  check('letting go fires it', /musket/.test(after) && !/musket_loaded/.test(after), after)
  check('with its sound', named(/powderkeg.*musket/) > 0, Object.keys(seen).filter(k => /powderkeg/.test(k)))
  check('and smoke of blocks', named(/smoke/) > 2, seen)
  const before = named(/smoke/)
  await con('setblock 0 100 5 powderkeg:cannon[facing=north]', `data merge block 0 100 5 {components:{"minecraft:custom_data":{"flint:plugins":{powderkeg:{gun:'{"load":"round_shot","n":1,"hot":0}'}}}}}`)
  blocks = []
  await con('setblock 0 100 4 redstone_block')
  await sleep(1500)
  check('a cannon fires', named(/powderkeg.cannon$/) > 0 && named(/smoke/) > before + 4, seen)
  check('its carriage and barrel are models of their own', named(/carriage/) > 0 && named(/barrel/) > 0, Object.keys(seen).filter(k => /carriage|barrel|shot|ball/.test(k)))
  check('its ball flies', [...moved.values()].some(n => n > 3), [...moved.values()])
  check('the view shakes', seen.shake > 0, seen.shake)
  c.close()
  process.exit(failed ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e); process.exit(1) })
