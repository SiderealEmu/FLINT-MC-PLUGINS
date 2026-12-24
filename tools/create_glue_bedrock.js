// A Bedrock player glues an arm with super glue, holding the button down on each corner as
// a console or phone does (Bedrock sends the click again while it is held), and the glued
// arm turns on a mechanical bearing. Needs a running Flint server with create.wasm (offline
// mode, flat world, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/create_glue_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
const short = v => JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x).slice(0, 400)
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${short(detail)})`) }

function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedGlue', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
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
  c.on('resource_pack_data_info', p => { coming[p.pack_id] = { size: Number(p.size), count: p.chunk_count, got: 0, chunks: 0 }; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    const pack = coming[p.pack_id]
    pack.got += p.payload.length
    if (++pack.chunks < pack.count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: pack.chunks })
    else if (Object.values(coming).length === asked && Object.values(coming).every(x => x.chunks >= x.count)) answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  let start
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise(r => c.once('spawn', r))
  await sleep(1500)

  const run = async (command, ms) => {
    got.text = []; got.command_output = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 400)
    return short([got.text.map(t => t.message), got.command_output])
  }
  const console_ = async (line, ms) => { fs.appendFileSync(consoleFile, line + '\n'); await sleep(ms || 400) }
  await console_('op BedGlue', 800)
  await run('/gamemode creative')
  const feet = Math.round(start.player_position.y - 1.62)
  const [x, z] = [40, 40]
  let at = { x: x + 0.5, y: feet + 1.62, z: z - 2.5 }
  await run(`/tp BedGlue ${x + 0.5} ${feet} ${z - 2.5}`, 1500)
  await console_(`fill ${x - 4} ${feet} ${z - 4} ${x + 4} ${feet + 4} ${z + 4} air`)
  await console_(`setblock ${x} ${feet} ${z} create:mechanical_bearing[facing=up]`)
  await console_(`fill ${x} ${feet + 1} ${z} ${x + 2} ${feet + 1} ${z} minecraft:stone`, 800)

  got.inventory_slot = []; got.inventory_content = []
  await console_('give BedGlue recovery_compass[custom_data={"flint:item":"create:super_glue"}] 1', 1000)
  const s = (got.inventory_slot || []).filter(p => p.item && p.item.network_id).pop()
  check('super glue is given', !!s, s && [s.slot, s.item.network_id])
  const item = s.item
  const slot = s.slot
  const click = (bx, by, bz) => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
    transaction_data: { action_type: 'click_block', trigger_type: 'player_input', block_position: { x: bx, y: by, z: bz }, face: 2, hotbar_slot: slot, hand: 'main_hand', held_item: item,
      player_pos: at, click_pos: { x: 0.5, y: 0.5, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
  c.queue('mob_equipment', { runtime_entity_id: start.runtime_entity_id, item, slot, selected_slot: slot, window_id: 'inventory' })
  await sleep(500)
  // Held down on each corner: the click comes again every few ticks.
  const hold = async (bx, by, bz) => { for (let i = 0; i < 4; i++) { click(bx, by, bz); await sleep(150) } }
  const said = () => [...(got.set_title || []).map(t => t.text), ...(got.text || []).map(t => t.message)].filter(t => t && t.includes('Glue'))
  got.set_title = []; got.text = []; got.spawn_particle_effect = []
  await hold(x, feet + 1, z)
  await sleep(1200)
  const first = said()
  const sparks = (got.spawn_particle_effect || []).filter(p => String(p.particle_name).includes('villager_happy')).length
  check('the first corner held down stays the first corner', first.length && first.every(t => t.includes('opposite corner')), first)
  check('the box being picked shows a green outline', sparks > 4, sparks)
  got.set_title = []; got.text = []
  await hold(x + 2, feet + 1, z)
  await sleep(800)
  const second = said()
  check('the second corner glues the whole arm', second.some(t => t.includes('glued §f3 ')), second)

  await console_(`setblock ${x} ${feet - 1} ${z} create:creative_motor[facing=up]`, 2500)
  const turned = await run(`/execute if block ${x + 2} ${feet + 1} ${z} minecraft:air`, 800)
  check('the glued arm turns on the bearing (its far end has moved)', turned.includes('passed'), turned)
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 90000)
main()
