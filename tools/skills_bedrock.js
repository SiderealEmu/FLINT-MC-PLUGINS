// A Bedrock player goes through the skill screens and readies a tool by sneaking, on a running Flint server with a fresh world,
// skills.wasm and armsmaster.wasm (offline mode, reading console commands from a file), and the forms they are sent
// are saved for tools/panel_preview.py:
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/skills_bedrock.js <port> <console file> <folder for the forms>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const panel = require('./panel_form')
const [port, consoleFile, out] = [+process.argv[2], process.argv[3], process.argv[4]]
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedSkills', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
  c.on('error', e => console.log('ERR', e && e.message))
  // The pack is fetched as the game does it.
  const write = c.write.bind(c)
  c.write = (name, params) => { if (name !== 'resource_pack_client_response') write(name, params) }
  const answerPack = (status, name, ids) => write('resource_pack_client_response', { response_status: status, response_status_name: name, resourcepackids: ids || [] })
  let info, size = 0, chunks = 0
  c.once('resource_packs_info', p => {
    const packs = p.texture_packs || []
    if (packs.length) answerPack('send_packs', 'downloading', packs.map(t => `${packId(t.uuid)}_${t.version}`))
    else answerPack('completed', 'resourcepackstackfinished')
  })
  c.on('resource_pack_data_info', p => { info = p; write('resource_pack_chunk_request', { pack_id: p.pack_id, chunk_index: 0 }) })
  c.on('resource_pack_chunk_data', p => {
    size += p.payload.length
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
    got.text = []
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
    await sleep(ms || 700)
    return read()
  }
  const labels = () => (shown && shown.buttons || []).map(b => b.text)
  const title = () => { const p = panel.read(shown); return shown && `flint:${p.kind}:${p.title}` }
  // The panel's places: cards or rows, tabs, buttons below. Clicks go by number.
  const [TAB, BELOW] = [20, 25]
  const save = name => fs.writeFileSync(`${out}/${name}.json`, JSON.stringify(shown))
  const words = n => shown && shown.buttons[n].text.slice(85)
  const find = text => panel.read(shown).buttons.findIndex(b => b && b.name.startsWith(text))
  const op = command => fs.appendFileSync(consoleFile, command + '\n')
  for (const [skill, level] of [['mining', 46], ['swords', 100], ['taming', 1000], ['fishing', 88], ['alchemy', 12]]) op(`setlevel BedSkills ${skill} ${level}`)
  op('addxp BedSkills swords 9000')
  op('addxp BedSkills woodcutting 700')
  // A dead player gets no chest menus.
  op('difficulty peaceful')
  c.queue('respawn', { position: { x: 0, y: 0, z: 0 }, state: 2, runtime_entity_id: start.runtime_entity_id })
  await sleep(1500)

  await run('/skills')
  read()
  check('the skills open as a drawn form', title() === 'flint:cards:Skills  Power 1246' && shown.buttons.length === 32, title())
  check('with every skill', shown.buttons.slice(0, TAB).filter(b => b.text).length === 19 && find('Mining') === 14, labels().slice(0, 20))
  const mining = panel.read(shown).buttons[14]
  check('and what a button looks like', mining.value === 'Level 46' && mining.path.includes('skills_mining') && mining.tone === 'green' && /^g\d\d_$/.test(mining.bar), mining)
  save('skills')
  await answer(14)
  check('a skill has a page', title().startsWith('flint:list:Mining') && shown.content.includes('to level 47') && words(1).includes('Super Breaker'), [title(), words(1)])
  save('mining')
  await answer(3)
  check('a row that does nothing leaves the page there', title().startsWith('flint:list:Mining'), title())
  await answer(BELOW + 1)
  check('its best players', title().includes('Best players') && shown.content === '§7Mining' && words(0).includes('1. BedSkills'), [title(), words(0)])
  save('best')
  await answer(TAB + 1)
  check('abilities', title().includes('Abilities') && words(3).includes('Ready'), [title(), words(3)])
  save('abilities')
  await answer(TAB + 4)
  check('help', title().includes('How it works'), title())
  save('help')
  await answer(TAB)
  await answer(BELOW + 2)
  check('a switch switches', words(BELOW + 2).endsWith('§aOn'), words(BELOW + 2))
  await answer(BELOW + 2)
  check('and back', words(BELOW + 2).endsWith('§7Off'), words(BELOW + 2))
  await answer(TAB + 3)
  check('no party yet', shown.content.includes('no party'), shown.content)
  await answer(BELOW)
  check('starting one asks for its name', shown && shown.type === 'custom_form', shown)
  await answer(['Diggers'])
  check('and there it is', title().includes('Diggers') && words(0).includes('BedSkills'), [title(), words(0)])
  save('party')
  await answer(BELOW + 1)
  check('leaving asks first', shown && shown.type === 'form' && labels()[0] === 'Leave', shown)
  await answer(0)
  check('and leaves', shown.content.includes('no party'), shown.content)
  got.modal_form_request = []
  got.container_open = []
  c.queue('modal_form_response', { form_id: shown.id, has_response_data: false, has_cancel_reason: true, cancel_reason: 'closed' })
  await sleep(700)
  check('closing it closes it', !(got.modal_form_request || []).length)
  await run('/skills plain', 3000)
  check('the plain menu is a chest', (got.container_open || []).length > 0 && !(got.modal_form_request || []).length, (got.container_open || []).length)
  await run('/skills plain', 3000)
  check('and the panel comes back', read() && title().includes('Skills'), title())
  // Readying a tool by sneaking twice, with Armsmaster beside: with a direction held that is its roll.
  const me = start.runtime_entity_id, eye = { ...start.player_position }
  c.on('move_player', p => { if (p.runtime_id === me) Object.assign(eye, p.position) })
  let sneaking = false, stick = { x: 0, z: 0 }, mode = 'mouse', tick = 0n
  const inputs = setInterval(() => c.queue('player_auth_input', {
    pitch: 0, yaw: 0, position: eye, move_vector: stick, head_yaw: 0,
    input_data: sneaking ? ['vertical_collision', 'sneaking'] : ['vertical_collision'], input_mode: mode, play_mode: 'normal', interaction_model: 'crosshair',
    interact_rotation: { x: 0, z: 0 }, tick: tick++, delta: { x: 0, y: 0, z: 0 },
    transaction: undefined, item_stack_request: undefined, block_action: undefined,
    vehicle_rotation: undefined, predicted_vehicle: undefined,
    analogue_move_vector: stick, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: stick,
  }), 50)
  op('gamemode survival BedSkills')
  op('item replace entity BedSkills hotbar.0 with diamond_pickaxe')
  c.queue('mob_equipment', { runtime_entity_id: me, item: { network_id: 0 }, slot: 0, selected_slot: 0, window_id: 'inventory' })
  const all = []
  c.on('packet', d => { if (d.data.name !== 'player_list') all.push(short(d.data.params)) })
  // Flips sneaking so many times, this long apart: how often a tool was readied, and rolls made.
  const press = async (times, apart) => {
    await sleep(4300) // (A readied tool stays so for four seconds.)
    all.length = 0
    got.set_entity_motion = []
    for (let i = 0; i < times; i++) { sneaking = !sneaking; await sleep(apart) }
    await sleep(400)
    return [all.filter(t => t.includes('You ready your')).length, got.set_entity_motion.filter(p => p.runtime_entity_id === me).length].join()
  }
  let n = await press(2, 150)
  check('with keys, one sneak readies nothing', n === '0,0', n)
  n = await press(4, 90)
  check('two quick ones ready the tool', n === '1,0', n)
  for (const [name, m, apart] of [['a controller', 'game_pad', 300], ['a touch screen', 'touch', 500]]) {
    mode = m
    n = await press(1, 100)
    check(`with ${name}, one press readies nothing`, n === '0,0', n)
    n = await press(1, 100)
    check('nor does another one later', n === '0,0', n)
    n = await press(2, apart)
    check('two quick presses ready the tool', n === '1,0', n)
    stick = { x: 0, z: 1 }
    n = await press(2, apart)
    check('with a direction held they roll and ready nothing', n === '0,1', n)
    stick = { x: 0, z: 0 }
  }
  clearInterval(inputs)
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 150000)
main()
