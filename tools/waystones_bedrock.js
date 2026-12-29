// A Bedrock player builds two waystones, names them and travels between them by the forms
// they are shown, on a running Flint server with waystones.wasm (offline mode, flat world,
// spawn_protection = 0, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/waystones_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const panel = require('./panel_form')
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedWay', raknetBackend: 'jsp-raknet', version: '1.26.70' })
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
  const own = ((got.item_registry || [])[0] || {}).itemstates || []
  check('the stones and items are real Bedrock items', ['waystone', 'warp_plate', 'red_sharestone', 'warp_stone'].every(n => own.some(i => i.name === `waystones:${n}`)), own.filter(i => i.name.startsWith('waystones:')).length)

  const run = async (command, ms) => {
    got.text = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 400)
    return got.text.map(t => t.message)
  }
  fs.appendFileSync(consoleFile, 'op BedWay\n')
  await sleep(700)
  await run('/gamemode creative')
  const feet = Math.round(start.player_position.y - 1.62)
  let at = {}
  const go = async (x, z) => { at = { x: x + 0.5, y: feet + 1.62, z: z + 0.5 }; await run(`/tp BedWay ${x + 0.5} ${feet} ${z + 0.5}`, 1200) }
  const empty = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  const form = async (act, ms) => {
    got.modal_form_request = []; got.text = []
    await act()
    await sleep(ms || 700)
    const f = (got.modal_form_request || []).pop()
    return f ? { id: f.form_id, ...JSON.parse(f.data) } : null
  }
  const click = (x, y, z, slot, item) => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
    transaction_data: { action_type: 'click_block', trigger_type: 'player_input', block_position: { x, y, z }, face: 1, hotbar_slot: slot, hand: 'main_hand', held_item: item,
      player_pos: at, click_pos: { x: 0.5, y: 1, z: 0.5 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
  const answer = async (id, data, ms) => {
    got.text = []; got.move_player = []
    c.queue('modal_form_response', { form_id: id, has_response_data: true, data: JSON.stringify(data), has_cancel_reason: false })
    await sleep(ms || 700)
    return got.text.map(t => t.message)
  }
  const build = async (x, name) => {
    await go(x, 4)
    await run('/clear')
    got.inventory_slot = []
    await run('/waystones give waystone', 600)
    const s = (got.inventory_slot || []).filter(p => p.item && p.item.network_id).pop()
    const f = await form(() => click(x, feet - 1, 1, s ? s.slot : 0, s ? s.item : empty))
    const said = f ? await answer(f.id, [name]) : []
    check(`a waystone asks for its name (${name})`, f && f.type === 'custom_form' && f.title === 'Waystone' && said.some(t => t.includes(name)), [f, said])
  }
  await build(0, 'Bedhome')
  await build(300, 'Bedaway')
  await run('/clear')
  const list = await form(() => click(300, feet, 1, 0, empty))
  const n = list ? (list.buttons || []).findIndex(b => b.text.includes('Bedhome')) : -1
  check('a waystone shows its list as a form', list && list.type === 'form' && panel.read(list).kind === 'dial' && panel.read(list).title === 'Bedaway' && n >= 0, list)
  if (process.argv[4]) fs.writeFileSync(`${process.argv[4]}/waystones.json`, JSON.stringify(list))
  if (n >= 0) await answer(list.id, n, 1500)
  const moved = (got.move_player || []).pop()
  check('a button takes the player there', moved && Math.abs(moved.position.x - 0.5) < 3 && Math.abs(moved.position.z - 1.5) < 3, moved && moved.position)
  const crystals = (got.add_entity || []).filter(e => String(e.entity_type).startsWith('waystones:'))
  check('the crystals are there on Bedrock too', crystals.length >= 2, crystals.map(e => [e.entity_type, e.position]))
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 60000)
main()
