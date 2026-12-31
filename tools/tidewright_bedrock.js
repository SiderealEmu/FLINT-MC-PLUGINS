// A Bedrock player builds a small submarine, casts off, dives and docks, on a running Flint server
// with tidewright.wasm and create.wasm (set up as tools/tidewright_bot.py says, reading console
// commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/tidewright_bedrock.js <port> <console file>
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedSail', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
  // The falling blocks the game would draw: it never moves one that does not fall, so each is
  // where it came.
  const drawn = new Map()
  // (Once she moves, Flint from 2026-12-25 on has something unseen hold each block, by the
  // block's other number: that is told where to glide to.)
  const own = id => BigInt(id) & ~0x20000000n, blocks = new Set()
  c.on('add_entity', p => {
    if (p.entity_type === 'minecraft:falling_block') blocks.add(own(p.runtime_id))
    else if (p.entity_type !== 'minecraft:fox' || !blocks.has(own(p.runtime_id))) return
    drawn.set(String(p.runtime_id), p.position)
  })
  c.on('move_entity', p => { const id = String(p.runtime_entity_id); if (drawn.has(id)) drawn.set(id, p.position) })
  c.on('remove_entity', p => drawn.delete(String(p.entity_id_self)))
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
  fs.appendFileSync(consoleFile, 'op BedSail\n')
  await sleep(700)
  for (const line of ['/gamerule advance_time false', '/gamerule spawn_mobs false', '/difficulty peaceful', '/gamemode survival']) await run(line, 200)
  let at = { x: 0.5, y: 3 + 1.62, z: 0.5 }
  // The client moves by itself and tells the server where it is and what it holds.
  let tick = 1000n, held = [], vector = { x: 0, z: 0 }
  const timer = setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 180, position: at, move_vector: vector, head_yaw: 180,
    input_data: ['vertical_collision', ...held], input_mode: 'game_pad', play_mode: 'normal', interaction_model: 'crosshair',
    interact_rotation: { x: 0, z: 0 }, tick: tick++, delta: { x: 0, y: 0, z: 0 },
    transaction: undefined, item_stack_request: undefined, block_action: undefined,
    vehicle_rotation: undefined, predicted_vehicle: undefined,
    analogue_move_vector: vector, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: vector,
  }), 50)
  c.on('move_player', p => { if (Number(p.runtime_id) === Number(start.runtime_entity_id)) at = p.position })
  const go = async (x, y, z) => { await run(`/tp BedSail ${x} ${y} ${z}`, 1000) }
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
  await go(0.5, 3, 0.5)
  for (const line of [
    '/fill -2 -6 -5 2 -2 5 tidewright:plating hollow', '/fill -1 -4 -5 1 -3 -5 glass', '/setblock 0 -5 -3 tidewright:helm[facing=south]',
    '/fill -1 -5 1 -1 -5 4 tidewright:ballast_tank', '/fill 1 -5 1 1 -5 4 tidewright:ballast_tank', '/setblock 0 -4 5 tidewright:screw[facing=south]',
    '/setblock 0 -4 4 create:shaft[axis=z]', '/setblock 0 -4 3 create:creative_motor[facing=south]']) await run(line, 150)
  await go(0.5, -5, -0.5)
  const f = await form(() => click(0, -5, -3, 0, empty), 1500)
  check('the wheel asks in a form', f && f.type === 'form' && f.content && f.content.includes('Submarine-capable') && f.content.includes('16 RPM'), f)
  if (!f) process.exit(1)
  const where = async () => { const m = (await run('/vessel list', 250)).join(' ').match(/blocks at (-?[\d.]+), (-?[\d.]+), (-?[\d.]+) \(yaw (-?\d+)/); return m && m.slice(1).map(Number) }
  got.update_block = []; got.update_subchunk_blocks = []; got.add_entity = []; got.set_entity_link = []
  await answer(f.id, 0, 1500)
  const s = await where()
  check('she casts off', !!s, s)
  check('a Bedrock player is shown the ship', (got.add_entity || []).length > 0, (got.add_entity || []).map(e => e.entity_type).slice(0, 5))
  // (Flint from 2026-12-24 on. Without it the client lets every block fall for itself.)
  const flag = (p, name) => { const m = (p.metadata || []).find(m => m.key === 'flags'); return m && m.value[name] }
  const parts = (got.add_entity || []).filter(e => e.entity_type === 'minecraft:falling_block')
  check('her blocks hang together: no gravity and no AI', parts.length > 50 && parts.every(p => !flag(p, 'affected_by_gravity') && flag(p, 'no_ai')), parts[0] && parts[0].metadata.find(m => m.key === 'flags'))
  const middle = () => { const l = [...drawn.values()]; return ['x', 'y', 'z'].map(k => (Math.min(...l.map(p => p[k])) + Math.max(...l.map(p => p[k]))) / 2) }
  // (If she drifts, each block may be there twice for a moment.)
  const ids = () => new Set([...drawn.keys()].map(own)).size
  const [first, count] = [middle(), ids()]
  const links = (got.set_entity_link || []).map(l => l.link)
  const stand = (got.add_entity || []).find(e => e.entity_type === 'minecraft:armor_stand')
  check('whoever has the wheel sits at it', links.some(l => l && l.type !== 'none') && stand, [links, stand && stand.position])
  // The scripted client is not carried, so it goes along with her.
  const hold = async (keys, v, ms) => {
    held = keys; vector = v
    for (let t = 0; t < ms; t += 250) { const p = await where(); if (p) at = { x: p[0], y: p[1] - 1.45 + 1.62, z: p[2] - 1 } }
    held = []; vector = { x: 0, z: 0 }
    return where()
  }
  const changes = () => (got.update_block || []).length + (got.update_subchunk_blocks || []).reduce((n, p) => n + (p.blocks || []).length + (p.extra || []).length, 0)
  got.update_block = []; got.update_subchunk_blocks = []
  const d = await hold(['sprint_down', 'sprinting'], { x: 0, z: 0 }, 5000)
  check('sprint dives', d && d[1] < s[1] - 3, [s, d])
  check('and she stays dry inside: air is shown as she goes', changes() > 50, changes())
  const e = await hold([], { x: 0, z: 1 }, 5000)
  check('the stick drives her', e && e[2] < d[2] - 4, [d, e])
  await sleep(1500)
  // (For a moment a block that takes a step is there twice.)
  for (let i = 0; i < 40 && drawn.size !== count; i++) await sleep(10)
  const [far, seen, now] = [middle(), drawn.size, await where()]
  // (Flint from 2026-12-24, evening, on. Before, the ship was drawn where she was built.)
  check('her blocks are drawn where she is, each once', now && seen === count && [0, 1, 2].every(i => Math.abs((far[i] - first[i]) - (now[i] - s[i])) < 0.6), [first, far, s, now, count, seen])
  const u = await hold(['jump_down', 'jumping'], { x: 0, z: 0 }, 9000)
  check('jump brings her up', u && u[1] > e[1] + 3, [e, u])
  const said = await run('/vessel dock', 1500)
  check('she docks', said.join(' ').includes(' docked') && !(await where()), said)
  clearInterval(timer)
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 90000)
main()
