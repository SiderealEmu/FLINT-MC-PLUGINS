// A Bedrock player meets people on the road: hears them, sees them, answers them on a screen, finds
// the giant sitting, and opens the journal, on a running Flint server with byways.wasm (offline
// mode, a flat world, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/byways_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedWay', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
  // Two kinds of packets the library cannot read whole: faces, and the words over heads (which
  // Flint draws as shapes). So those are looked at as they came.
  const raw = []
  const plain = c.readPacket.bind(c)
  c.readPacket = b => { raw.push(b.toString('latin1')); return plain(b) }
  c.on('error', e => /Read error/.test(e && e.message) || console.log('ERR', e && e.message))
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  let toCome = 0
  const packs = {}
  c.once('resource_packs_info', p => {
    const all = p.texture_packs || []
    toCome = all.length
    if (all.length) answerPack('send_packs', 'downloading', all.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  // (Flint can send several packs, one after the other or together.)
  c.on('resource_pack_data_info', p => {
    packs[p.pack_id] = { size: Number(p.size), pieces: p.chunk_count, got: 0, bytes: 0 }
    write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 })
  })
  c.on('resource_pack_chunk_data', p => {
    const pack = packs[p.pack_id]
    pack.bytes += p.payload.length
    if (++pack.got < pack.pieces) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: pack.got })
    else if (Object.keys(packs).length === toCome && Object.values(packs).every(k => k.got === k.pieces)) answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  let start
  // The library asks for chunks half a second after it joins, which is too early while a
  // bigger pack is still on its way. The game asks once it has started.
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise(r => c.once('spawn', r))
  c.queue('set_local_player_as_initialized', { runtime_entity_id: start.runtime_entity_id })
  // The game tells twenty times a second where it is, and Flint sends some things only then.
  let here = start.player_position, tick = 0n, jumping = false
  const still = { x: 0, z: 0 }
  c.on('move_player', p => { if (`${p.runtime_id}` === `${start.runtime_entity_id}`) here = p.position })
  setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 0, position: here, move_vector: still, head_yaw: 0, input_data: jumping ? ['vertical_collision', 'jumping', 'jump_down', 'jump_current_raw'] : ['vertical_collision'], input_mode: 'game_pad', play_mode: 'normal', interaction_model: 'crosshair',
    interact_rotation: still, tick: tick++, delta: { x: 0, y: 0, z: 0 }, transaction: undefined, item_stack_request: undefined, block_action: undefined,
    analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still }), 50)
  await sleep(1000)
  check('the packs arrive whole', toCome > 0 && Object.keys(packs).length === toCome && Object.values(packs).every(k => k.bytes === k.size), packs)
  const run = async (command, ms) => {
    got.text = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 400)
    return got.text.map(t => t.message)
  }
  fs.appendFileSync(consoleFile, 'op BedWay\n')
  await sleep(700)
  await run('/gamemode survival')
  await run('/time set 4000')
  await run('/tp BedWay 5000 -60 5000 0 0', 3000)

  // The game shows one screen at a time, and nothing new while one is still on its way out.
  const GOING = 500
  let form, busyUntil = 0, chests = 0
  const going = () => { busyUntil = Date.now() + GOING }
  c.on('container_open', () => chests++)
  c.on('modal_form_request', p => {
    if (form || Date.now() < busyUntil) {
      c.queue('modal_form_response', { form_id: p.form_id, has_response_data: false, has_cancel_reason: true, cancel_reason: 'busy' })
    } else form = p
  })
  const shown = async () => {
    for (let i = 0; i < 60 && !form; i++) await sleep(50)
    return form ? JSON.parse(form.data) : {}
  }
  const answer = async data => {
    const f = form
    form = undefined
    going()
    c.queue('modal_form_response', { form_id: f.form_id, has_response_data: true, data: JSON.stringify(data), has_cancel_reason: false })
    return shown()
  }

  const text = v => JSON.stringify(v, (k, x) => typeof x === 'bigint' ? `${x}` : x).replace(/§./g, '')
  const since = {}
  const all = name => (got[name] || []).slice(since[name] || 0)
  let seen = 0
  const mark = () => { seen = raw.length; Object.keys(got).forEach(k => { since[k] = got[k].length }) }
  const until = async (test, secs = 12) => { for (let i = 0; i < secs * 20 && !test(); i++) await sleep(50); return test() }
  const person = name => all('add_player').reverse().find(p => text([p.username, p.metadata]).includes(name))
  // What somebody says floats over their head, and stands above the hotbar for who is close.
  const heard = re => raw.slice(seen).find(b => re.test(b))
  const meet = async id => { mark(); const r = await run(`/byways start ${id}`, 900); return r.join(' ').replace(/§./g, '') }
  const stand = async (p, far = 2) => {
    // In front of them, wherever that is: they all look the way the player came from.
    const a = p.yaw * Math.PI / 180, pos = { x: p.position.x - Math.sin(a) * far, y: p.position.y, z: p.position.z + Math.cos(a) * far }
    await run(`/tp BedWay ${pos.x.toFixed(2)} ${pos.y.toFixed(2)} ${pos.z.toFixed(2)} facing ${p.position.x} ${p.position.y + 1.5} ${p.position.z}`, 700)
    return { ...pos, y: pos.y + 1.62 }
  }
  const use = (p, pos) => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use_on_entity', actions: [],
    transaction_data: { entity_runtime_id: p.runtime_id, action_type: 'interact', hotbar_slot: 0, hand: 'main_hand',
      held_item: { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: undefined }, player_pos: pos, click_pos: { x: 0, y: 1, z: 0 } } } })

  // ----- a cart, and the man beside it -----
  let where = await meet('cart')
  const bram = await until(() => person('Bram'))
  check('Bram stands by his cart, as a person', bram, where)
  check('with a face of his own', await until(() => raw.slice(seen).some(b => b.charCodeAt(0) === 63 && b.length > 9000)))
  if (!bram) process.exit(1)
  check('the cart is there', all('add_entity').length > 6, all('add_entity').length)
  check('he calls out', await until(() => heard(/You with the arms|Over here|thank goodness|not heavy/)), all('add_entity').slice(-1))
  const pos = await stand(bram)
  check('he says what he wants', await until(() => heard(/Wheel/)), all('set_title').slice(-1))
  check('and one is told how to answer', await until(() => heard(/to answer/)), all('set_title').slice(-2))
  use(bram, pos)
  let f = await shown()
  const words = (f.buttons || []).map(b => (b.text || '').replace(/§./g, ''))
  check('the answers come on a screen', words.some(w => w.includes('All right')) && words.some(w => w.includes("I'm busy")), f)
  mark()
  await answer(Math.max(0, words.findIndex(w => w.includes("I'm busy"))))
  check('he answers back', await until(() => heard(/crows/)), all('set_title').slice(-1))
  await run('/byways stop')

  // ----- the giant -----
  await run('/tp BedWay 5600 -60 5000 0 0', 2500)
  where = await meet('giant')
  const giant = await until(() => all('add_player').slice(-1)[0])
  const links = () => ['set_entity_link', 'add_player'].flatMap(all).filter(p => /"(type|link_type)"/.test(text(p)))
  check('the giant is there, five times as big', giant && /scale/.test(text(giant)), giant && giant.metadata)
  check('and sits', await until(() => links().length > 0 || /riding/.test(text(all('set_entity_data')))), links()[0])
  await run('/byways stop')

  // ----- a kite in the wind, and a ride out of a cannon (with Tempest and Powderkeg) -----
  await run('/tp BedWay 6200 -60 5000 0 0', 2500)
  where = await meet('kite')
  if (/after|by itself|needs|only with|no such/i.test(where)) console.log('(no Tempest here)')
  else {
    const posy = await until(() => person('Posy'))
    check('Posy flies her kite', posy, where)
    check('of two cloths, four bows and a string', await until(() => all('add_entity').length >= 20), all('add_entity').length)
    const moves = () => [...all('move_entity'), ...all('move_entity_delta')].length
    const before = moves()
    await sleep(1500)
    check('and it moves about', moves() > before + 40, moves() - before)
  }
  await run('/byways stop')
  await run('/tp BedWay 6800 -60 5000 0 0', 2500)
  form = undefined
  where = await meet('cannonball')
  const boss = await until(() => person('Barnabas'), 5)
  if (!boss) console.log(`(no Powderkeg here: ${where})`)
  else {
    const at = await stand(boss)
    await until(() => heard(/to answer/))
    use(boss, at)
    f = await shown()
    const said = (f.buttons || []).map(b => (b.text || '').replace(/§./g, ''))
    check('he needs a human cannonball', said.some(w => w.includes('Load me up')), f)
    mark()
    await answer(Math.max(0, said.findIndex(w => w.includes('Load me up'))))
    check('the powder is shown', await until(() => heard(/Jump to fire/)), all('set_title').slice(-1))
    check('and one sits in the gun', await until(() => all('set_entity_link').length > 0), all('set_entity_link'))
    await sleep(2000)
    jumping = true
    const shot = await until(() => all('set_entity_motion').find(p => `${p.runtime_entity_id ?? p.runtime_id}` === `${start.runtime_entity_id}`))
    jumping = false
    check('a jump fires it', shot && shot.velocity.y > 0.3, shot)
  }
  await run('/byways stop')

  // ----- the journal -----
  form = undefined
  going()
  await sleep(700)
  await run('/byways', 200)
  f = await shown()
  check('the journal opens', f.title && text(f).includes('Byways'), f)
  c.close()
  console.log(failed ? `${failed} FAILED` : 'all passed')
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 150000)
main()
