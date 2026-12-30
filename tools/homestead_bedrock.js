// Two Bedrock players: one claims land and uses its screen, the other is a stranger there. On a running Flint
// server with homestead.wasm on a flat world (offline mode, spawn_protection = 0, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/homestead_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
const short = v => String(JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x)).slice(0, 400)
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${short(detail)})`) }
const con = async (...lines) => { fs.appendFileSync(consoleFile, lines.join('\n') + '\n'); await sleep(500) }

// A pack's id as the game reads it: each half of the UUID turned around.
function packId(u) {
  const h = u.replace(/-/g, ''), turn = s => s.match(/../g).reverse().join('')
  const x = turn(h.slice(0, 16)) + turn(h.slice(16))
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20)}`
}

async function join(username) {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}, me = { c, got, said: [] }
  let at, held = { network_id: 0 }
  c.on('packet', d => {
    const { name, params: p } = d.data
    ;(got[name] = got[name] || []).push(p)
    if (name === 'text') me.said.push(p.message || short(p))
    if (name === 'set_title') me.said.push(p.text)
    if (name === 'move_player' && at) at = p.position
    if (name === 'inventory_slot' && p.window_id === 'inventory' && p.slot === 0) held = p.item
    if (name === 'inventory_content' && p.window_id === 'inventory') held = p.input[0]
  })
  c.on('error', e => console.log('ERR', e && e.message))
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  let info, chunks = 0
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    if (packs.length) answerPack('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { info = p; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    if (++chunks < info.chunk_count) write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: chunks })
    else answerPack('have_all_packs', 'downloadingfinished')
  })
  c.once('resource_pack_stack', () => answerPack('completed', 'resourcepackstackfinished'))
  c.once('start_game', p => { at = p.player_position; c.queue('request_chunk_radius', { chunk_radius: 10 }) })
  await new Promise(r => c.once('spawn', r))
  await sleep(800)
  const still = { x: 0, z: 0 }
  let tick = 0n
  setInterval(() => c.queue('player_auth_input', {
    pitch: 60, yaw: 0, position: at, move_vector: still, head_yaw: 0, input_data: ['vertical_collision'], input_mode: 'touch', play_mode: 'normal',
    interaction_model: 'touch', interact_rotation: still, tick: tick++, delta: { x: 0, y: 0, z: 0 }, transaction: undefined, item_stack_request: undefined,
    block_action: undefined, vehicle_rotation: undefined, predicted_vehicle: undefined, analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still,
  }), 50)
  me.feet = () => ({ x: Math.floor(at.x), y: Math.floor(at.y - 1.5), z: Math.floor(at.z) })
  me.run = async command => {
    got.modal_form_request = []
    me.said = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(700)
    me.said.push(...(got.command_output || []).splice(0).map(short))
  }
  me.click = async (x, y, z, face = 1) => {
    me.said = []
    c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
      transaction_data: { action_type: 'click_block', trigger_type: 'player_input', block_position: { x, y, z }, face, hotbar_slot: 0, hand: 'main_hand', held_item: held,
        player_pos: at, click_pos: { x: 0.5, y: 1, z: 0.5 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
    await sleep(700)
  }
  let form
  me.form = () => { const f = (got.modal_form_request || []).pop(); form = f && { id: f.form_id, ...JSON.parse(f.data) }; return form }
  me.words = () => form && form.buttons ? form.buttons.map(b => b.text.slice(36)) : []
  me.answer = async data => {
    got.modal_form_request = []
    me.said = []
    c.queue('modal_form_response', { form_id: form.id, has_response_data: true, data: JSON.stringify(data), has_cancel_reason: false })
    await sleep(700)
  }
  me.pick = word => me.answer(me.words().findIndex(w => w.includes(word)))
  return me
}

async function main() {
  const [ann, bob] = await Promise.all([join('BedAnn'), join('BedBob')])
  await con('gamemode survival @a', 'difficulty peaceful', 'gamerule spawn_mobs false', 'tp @a 50.5 ~ 50.5', 'item replace entity BedAnn hotbar.0 with golden_shovel')
  await sleep(800)
  const f = ann.feet()
  await ann.click(f.x - 3, f.y - 1, f.z - 2)
  check('a golden shovel marks a corner', ann.said.some(s => s.includes('one corner')), ann.said)
  check('which is drawn', Object.keys(ann.got).some(k => /debug|shape|draw/.test(k)), Object.keys(ann.got).filter(k => /debug|shape|draw/.test(k)))
  await ann.click(f.x + 3, f.y - 1, f.z + 3)
  check('a second one makes a claim', ann.said.some(s => s.includes('7 by 6')), ann.said)

  await con(`setblock ${f.x} ${f.y} ${f.z + 2} chest`)
  await bob.click(f.x, f.y, f.z + 2, 2)
  check('a stranger is told whose it is', bob.said.some(s => s.includes("BedAnn's land")), bob.said)
  check('and does not open the chest', !bob.got.container_open, bob.got.container_open)

  await ann.run('/claim')
  ann.form()
  check('/claim shows the land', ann.words().some(w => w.includes('Show the border')) && ann.words().some(w => w.includes('Peace')), ann.words())
  await ann.pick('Peace')
  ann.form()
  check('a switch turns, and the screen stays', ann.words().some(w => w.includes('Nobody can fight')), ann.words())
  await ann.pick('People')
  ann.form()
  check('the people are listed', ann.words().some(w => w.includes('Everybody')), ann.words())
  await ann.pick('Add somebody')
  const ask = ann.form()
  const who = ask.content && ask.content[0]
  check('one is asked whom to add', who && short(who).includes('BedBob'), ask)
  await ann.answer([1, '', 1])
  check('who is told of', ann.said.some(s => s.includes('BedBob may do things')), ann.said)
  ann.form()
  check('and is on the list', ann.words().some(w => w.includes('BedBob')), ann.words())
  await bob.click(f.x, f.y, f.z + 2, 2)
  check('a helper opens the chest', bob.got.container_open, bob.said)
  await ann.run('/claim')
  ann.form()
  await ann.pick('Name')
  ann.form()
  await ann.answer(['Red Barn'])
  ann.form()
  check('land has a name', short(ann.got).length && ann.words().length > 5, ann.words())
  await ann.run('/claim show')
  check('which others read', ann.said.some(s => s.includes('Red Barn')), ann.said)
  console.log(failed ? `${failed} failed` : 'All passed')
  process.exit(failed ? 1 : 0)
}
main()
