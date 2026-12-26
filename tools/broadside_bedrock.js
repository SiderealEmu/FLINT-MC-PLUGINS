// What a Bedrock player sees of Broadside's ships and does with their captains, on a running Flint server set up as
// tools/broadside_bot.py says, reading console commands from a file:
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/broadside_bedrock.js <port> <console file>
// A scripted client reads every packet but draws nothing: how the ships look needs a real device
// (the tests "Broadside" in the Test Bench).
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const NAME = 'BedSea'
const sleep = ms => new Promise(r => setTimeout(r, ms))
let bad = 0
const text = v => JSON.stringify(v, (k, x) => typeof x === 'bigint' ? String(x) : x)
const check = (what, ok, got) => { if (!ok) bad++; console.log(ok ? 'PASS' : 'FAIL', what, ok ? '' : (text(got) || '').slice(0, 600)) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

async function player(name) {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: name, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const me = { c, at: null, held: [], links: [], said: [], mobs: new Map(), moves: [], forms: [], lines: [], sounds: [], known: '' }
  c.on('packet', d => {
    const { name: n, params: p } = d.data
    if (n === 'set_entity_link') me.links.push(p.link)
    if (n === 'add_entity') me.mobs.set(String(p.runtime_id), p)
    if (n === 'available_entity_identifiers') me.known = text(p)
    if (n === 'set_entity_data') me.moves.push(p)
    if (n === 'modal_form_request') me.forms.push(p)
    if (n === 'text' && p.message) me.lines.push(p.message.replace(/§./g, ''))
    if (n === 'play_sound') me.sounds.push(p.name)
    if (n === 'spawn_particle_effect') me.sounds.push(p.particle_name)
    if (n === 'set_title' || n === 'text') me.said.push(text(p))
  })
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (n, params) => { if (n !== 'resource_pack_client_response') write(n, params) }
  const answer = (status, n, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: n, resourcepackids: ids || [] })
  let info, chunks = 0
  me.pack = []
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    if (packs.length) answer('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answer('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { info = p; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    me.pack.push(p.payload)
    if (++chunks < info.chunk_count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: chunks })
    else answer('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answer('completed', 'resourcepackstackfinished'))
  // (The library does not know the newest layout of the packet that takes a text away.)
  c.on('error', e => { if (!/Read error/.test(e && e.message)) { bad++; console.log('ERR', e && e.message) } })
  // The library asks for chunks half a second after it joins, which is too early while the pack
  // is still on its way. The game asks once it has started.
  c.once('start_game', p => { me.start = p; me.at = p.player_position; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  c.on('move_player', p => { if (me.start && String(p.runtime_id) === String(me.start.runtime_entity_id)) me.at = p.position })
  await new Promise((resolve, reject) => { c.once('spawn', resolve); setTimeout(() => reject(new Error('no spawn after 40 s')), 40000) })
  c.queue('set_local_player_as_initialized', { runtime_entity_id: me.start.runtime_entity_id })
  let tick = 1000n
  const still = { x: 0, z: 0 }
  me.timer = setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 0, position: me.at, move_vector: me.stick || still, head_yaw: 0, input_data: ['vertical_collision', ...me.held], input_mode: 'game_pad', play_mode: 'normal',
    interaction_model: 'crosshair', interact_rotation: still, tick: tick++, delta: { x: 0, y: 0, z: 0 }, transaction: undefined, item_stack_request: undefined,
    block_action: undefined, vehicle_rotation: undefined, predicted_vehicle: undefined, analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still,
  }), 50)
  const none = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  const send = (type, data) => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: type, actions: [], transaction_data: data } })
  me.use = () => send('item_use', { action_type: 'click_air', trigger_type: 'player_input', block_position: { x: 0, y: 0, z: 0 }, face: 255, hotbar_slot: 0, hand: 'main_hand', held_item: none,
    player_pos: me.at, click_pos: { x: 0, y: 0, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' })
  me.touch = id => send('item_use_on_entity', { entity_runtime_id: id, action_type: 'interact', hotbar_slot: 0, hand: 'main_hand', held_item: none, player_pos: me.at, click_pos: { x: 0, y: 1, z: 0 } })
  return me
}

async function main() {
  const con = async (...l) => { fs.appendFileSync(consoleFile, l.join('\n') + '\n'); await sleep(500) }
  const me = await player(NAME)
  const run = async (command, ms) => {
    me.lines = []
    me.c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 350)
    return me.lines
  }
  await sleep(1000)
  const kinds = ['tar1', 'tar2', 'tar3', 'marine', 'captain', 'merchant', 'bones1', 'bones2', 'bonecapt', 'admiral']
  check('the game knows everybody aboard', kinds.every(k => me.known.includes(`broadside:mob_${k}`)), kinds.filter(k => !me.known.includes(`broadside:mob_${k}`)))
  await con(`op ${NAME}`, 'gamerule spawn_mobs false', 'time set noon', `gamemode creative ${NAME}`, `clear ${NAME}`, `tp ${NAME} 30000.5 20 0.5 180 20`, `give ${NAME} emerald 40`)
  await sleep(2500)

  // A trader, and what her captain says.
  me.mobs.clear()
  await run('/broadside spawn trader 40', 2500)
  const seen = [...me.mobs.values()].map(m => m.entity_type)
  check('her crew are there, with shapes of their own', seen.includes('broadside:mob_merchant') && seen.some(t => /mob_tar/.test(t)), [...new Set(seen)])
  const captain = async () => {
    const line = (await run('/broadside crew')).join('\n').split('\n').find(l => / merchant Captain /.test(l)) || ''
    const m = /^(\d+) \w+ \w+ (\d+): at (\S+) (\S+) (\S+),/.exec(line)
    const at = /is at (\S+) (\S+) (\S+), heads (\S+)/.exec((await run(`/broadside where ${m && m[1]}`)).join(' '))
    if (!m || !at) return { line, at }
    const [x, y, z] = m.slice(3).map(Number), [a, b, c, turn] = at.slice(1).map(Number), t = turn * Math.PI / 180
    const dz = z - 1.2 // (beside them)
    return { ship: m[1], x: a + x * Math.cos(t) - dz * Math.sin(t), y: b + y, z: c + x * Math.sin(t) + dz * Math.cos(t) }
  }
  let form
  const shown = async () => { for (let i = 0; i < 40 && !me.forms.length; i++) await sleep(50); const f = me.forms.pop(); form = f && { id: f.form_id, ...JSON.parse(f.data) }; me.forms = []; return form }
  const words = () => ((form && form.buttons) || []).map(b => (b.text || '').replace(/§./g, ''))
  const press = async want => {
    const i = words().findIndex(w => w.includes(want))
    me.c.queue('modal_form_response', { form_id: form.id, has_response_data: true, data: JSON.stringify(Math.max(0, i)), has_cancel_reason: false })
    await shown()
    return i >= 0
  }
  const speak = async () => {
    for (let i = 0; i < 4; i++) {
      const p = await captain()
      if (!p.ship) { check('the captain is somewhere', false, p); return false }
      await run(`/tp @s ${p.x.toFixed(2)} ${(p.y + 0.6).toFixed(2)} ${p.z.toFixed(2)}`, 400)
      const who = [...me.mobs.values()].filter(m => m.entity_type === 'broadside:mob_merchant').pop()
      me.touch(who.runtime_id)
      if (await shown()) return true
    }
    return false
  }
  check('the captain speaks, on a screen', await speak() && words().some(w => w.includes('Any news')), form)
  await press('Any news')
  check('and tells the news', words().some(w => w.includes('What have you got')), form)
  await press('What have you got')
  const wares = words().filter(w => /emeralds/.test(w))
  check('there are things to sell, with prices', wares.length >= 5, form)
  const was = (await run('/clear @s emerald 0')).join(' ')
  await press(wares[0])
  const now = (await run('/clear @s emerald 0')).join(' ')
  const n = s => +(/Found (\d+)/.exec(s) || [0, 0])[1]
  check(`${wares[0].split('\n')[0]} can be bought`, n(now) < n(was), [was, now])
  await run('/broadside clear')

  // A battle.
  await run('/tp @s 31000.5 20 0.5 180 20', 1500)
  me.mobs.clear(); me.sounds = []; me.moves = []
  await run('/broadside battle 40', 3000)
  for (let i = 0; i < 20 && !me.sounds.some(s => /cannon/.test(s)); i++) {
    const at = / at (-?\d+) (-?\d+)$/m.exec((await run('/broadside')).join('\n'))
    if (at) await run(`/tp @s ${at[1]} 25 ${+at[2] + 10} 180 60`, 1200)
  }
  check('cannons are heard', me.sounds.some(s => /cannon/.test(s)), [...new Set(me.sounds)])
  check('and smoke is seen', me.sounds.some(s => /smoke/.test(s)) || [...me.mobs.values()].some(m => /smoke/.test(m.entity_type)), [...new Set([...me.mobs.values()].map(m => m.entity_type))])
  const crew = new Set([...me.mobs.values()].filter(m => /broadside:mob_/.test(m.entity_type)).map(m => String(m.runtime_id)))
  check('the crews move their arms', me.moves.some(d => crew.has(String(d.runtime_entity_id)) && d.properties.ints.some(i => i.value > 0)), me.moves.length)
  await run('/broadside clear')
  me.c.close()
  console.log(bad ? `${bad} failed` : 'all passed')
  process.exit(bad ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e); process.exit(1) })
