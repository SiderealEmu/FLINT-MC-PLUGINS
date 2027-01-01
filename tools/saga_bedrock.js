// A Bedrock player begins the story: comes to the Hearth, uses Maren, reads what she says and
// opens the journal, on a running Flint server with saga.wasm (offline mode, difficulty peaceful,
// a world where the Hearth stands but no house, as the part `start` of saga_bot.py leaves it, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/saga_bedrock.js <port> <console file> [<folder>]
// The folder gets the screens, for tools/panel_preview.py.
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const panel = require('./panel_form')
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
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedLook', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const got = {}
  c.on('packet', d => (got[d.data.name] = got[d.data.name] || []).push(d.data.params))
  c.on('error', e => console.log('ERR', e && e.message))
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
  await sleep(1000)
  check('the packs arrive whole', toCome > 0 && Object.keys(packs).length === toCome && Object.values(packs).every(k => k.bytes === k.size), packs)
  const own = ((got.item_registry || [])[0] || {}).itemstates || []
  check('the lantern is a real Bedrock item', own.some(i => i.name === 'saga:lantern'), own.length)

  const run = async (command, ms) => {
    got.text = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 400)
    return got.text.map(t => t.message)
  }
  fs.appendFileSync(consoleFile, 'op BedLook\n')
  await sleep(700)
  await run('/saga reset', 1500)
  const said = (await run('/saga hearth', 1500)).join(' ')
  const at = (said.match(/at (-?\d+) (-?\d+) (-?\d+)\./) || []).slice(1).map(Number)
  check('the Hearth stands', at.length === 3, said)
  await run('/time set 1000')
  await run('/gamemode survival')

  // The game shows one screen at a time, and nothing new while one is still on its way out (about
  // half a second, the chat after a command too): it says "busy" to a form.
  // A Flint older than that keeps no form for later: GOING=0 leaves this out.
  const GOING = +(process.env.GOING || 500)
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
  // A page's cards, buttons and tabs, in the order of the screen's places.
  const read = f => panel.read(f).buttons.map(b => b || undefined)
  const save = (f, name) => { if (process.argv[4]) fs.writeFileSync(`${process.argv[4]}/${name}.json`, JSON.stringify(f)) }
  const names = p => p.map(x => x && x.name)
  const people = () => [...(got.add_player || []), ...(got.add_entity || [])]
  // The smoke is there as lumps of blocks, over the head of whoever stands 70 blocks away. It moves
  // as blocks would: a lump goes, and another is there, two blocks on. No number says where to go.
  const lumps = kind => (got.add_entity || []).filter(p => kind.test(p.entity_type))
  await run('/effect give BedLook minecraft:slow_falling 60 0 true')
  await run('/time set noon', 4000)
  got.add_entity = []
  await run(`/tp BedLook ${at[0] + 70} ${at[1] + 40} ${at[2]}`, 9000)
  const puffs = lumps(/smoke_(small|middle|large)_/)
  const gone = new Set((got.remove_entity || []).map(p => `${p.entity_id_self}`))
  check('smoke of blocks goes over the land', puffs.length > 60 && puffs.filter(p => gone.has(`${p.unique_id}`)).length > 20, [puffs.length, gone.size, puffs[0]])
  check('it leaves crumbs, and glows only at night', lumps(/smoke_crumbs/).length > 10 && !lumps(/smoke_embers/).length, [lumps(/smoke_crumbs/).length, lumps(/smoke_embers/).length])
  await run('/time set midnight', 6000)
  check('embers glow in it at night', lumps(/smoke_embers/).length > 10, lumps(/smoke_embers/).length)
  await run('/time set noon', 200)
  const side = () => (got.set_score || []).flatMap(p => p.entries || []).map(e => e.custom_name || '').join(' ').replace(/§./g, '')
  check('the smoke leads, not a number', !/\d+ blocks/.test(side()), side().slice(-160))
  await run(`/tp BedLook ${at[0]} ${at[1] + 1} ${at[2] + 5}`, 4500)
  const board = (got.set_score || []).flatMap(p => p.entries || []).map(e => e.custom_name || '').join(' ').replace(/§./g, '')
  check('the board says what to do', board.includes('Talk to Maren') || board.includes('Smoke on the Wind'), board.slice(-160))
  const maren = people().reverse().find(p => JSON.stringify(p.username || p.metadata || '', (k, v) => typeof v === 'bigint' ? `${v}` : v).includes('Maren'))
  check('Maren stands at the fire as a person', maren && maren.username !== undefined, maren && [maren.username, maren.position])
  if (!maren) process.exit(1)
  const pos = { x: maren.position.x, y: maren.position.y + 1.62, z: maren.position.z + 2 }
  await run(`/tp BedLook ${pos.x} ${maren.position.y} ${pos.z}`, 700)
  c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use_on_entity', actions: [],
    transaction_data: { entity_runtime_id: maren.runtime_id, action_type: 'interact', hotbar_slot: 0, hand: 'main_hand',
      held_item: { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: undefined }, player_pos: pos, click_pos: { x: 0, y: 1, z: 0 } } } })
  let f = await shown()
  save(f, 'talk')
  const flat = x => JSON.stringify(x).replace(/§./g, '')
  check('using her begins the talk, on a drawn screen', f.title && f.title.startsWith('flint:') && flat(f).includes('another living soul'), f)
  let pages = 0, named = false
  while (form && pages < 12) {
    pages++
    named = named || flat(f).includes('BedLook')
    const k = (f.buttons || []).findIndex(b => /Continue|Close/.test((b.text || '').replace(/§./g, '')))
    if (k < 0) break
    f = await answer(k)
    save(f, `talk${pages}`)
  }
  check('she writes the name down', named, [pages, f.title])
  form = undefined
  going()
  await sleep(600)
  await run('/saga')
  f = await shown()
  save(f, 'journal')
  check('/saga opens the journal', f.title && f.title.startsWith('flint:') && flat(f).includes('Smoke on the Wind'), f)
  // (The tabs are pictures, from the twentieth button on.)
  for (const [k, tab, has] of [[21, 'Side quests', 'yet'], [23, 'People', 'Maren'], [24, 'Options', 'Trail']]) {
    f = await answer(k)
    save(f, tab.replace(' ', '_'))
    check(`the page ${tab}`, flat(f).includes(has), f)
  }
  // The server refuses a form with a button of more than 256 letters, so a quest with much to say
  // would keep the whole journal shut.
  const opens = async quest => {
    form = undefined
    await run(`/saga goto ${quest}`, 600)
    form = undefined
    await run('/saga')
    f = await shown()
    const longest = Math.max(0, ...((f && f.buttons) || []).map(b => b.text.length))
    check(`the journal opens in ${quest}`, longest > 100 && longest <= 256, longest)
    if (quest === 'inn') save(f, 'journal_long')
    form = undefined
  }
  await opens('first_night')
  await opens('inn')
  // The next quest asks for wood, which is in no place: whoever dies on the way is led back.
  await run('/saga goto first_night', 600)
  await run('/gamerule keep_inventory false', 200)
  await run('/clear BedLook', 200)
  await run('/give BedLook saga:lantern', 300)
  got.set_score = []
  await run(`/setworldspawn ${at[0] + 260} ${at[1] + 60} ${at[2]}`, 300)
  await run(`/tp BedLook ${at[0] + 260} ${at[1] + 60} ${at[2]}`, 3000)
  got.add_entity = []
  await run('/kill BedLook', 800)
  c.queue('respawn', { position: { x: 0, y: 0, z: 0 }, state: 2, runtime_entity_id: start.runtime_entity_id })
  c.queue('player_action', { runtime_entity_id: start.runtime_entity_id, action: 'respawn', position: { x: 0, y: 0, z: 0 }, result_position: { x: 0, y: 0, z: 0 }, face: 0 })
  await sleep(9000)
  const told = (got.text || []).map(t => t.message).join(' ')
  check('the dead are told of the smoke', /Smoke still drifts overhead from the west/.test(told), told.slice(-200))
  check('and see it', lumps(/smoke_(small|middle|large)_/).length > 60, lumps(/smoke_(small|middle|large)_/).length)
  check('the board says how far it is to Maren', /Maren Vale .*blocks west/.test(side()), side().slice(-200))
  const lit = (await run('/clear BedLook saga:lantern 0', 600)).join(' ')
  check('the lantern came along', /1/.test(lit), lit)

  // Zombies come after a player at the fire: Maren goes for them, sword in hand.
  await run('/gamemode creative')
  await run('/time set 18000')
  got.add_player = []
  await run(`/tp BedLook ${at[0] + 0.5} ${at[1] + 1} ${at[2] + 6.5}`, 5000)
  // (They call out once a minute, so a monster that comes by itself may be the one they speak of.)
  got.text = []
  await run('/difficulty normal')
  const she = people().reverse().find(p => JSON.stringify(p.username || p.metadata || '', (k, v) => typeof v === 'bigint' ? `${v}` : v).includes('Maren'))
  check('Maren is seen', she, (got.add_player || []).length)
  if (she) {
    const id = String(she.runtime_id)
    const of = name => (got[name] || []).filter(p => [p.runtime_id, p.runtime_entity_id, p.entity_id].some(i => i !== undefined && String(i) === id))
    for (const n of ['move_player', 'move_entity', 'move_entity_delta', 'mob_equipment', 'animate']) got[n] = []
    await run('/gamemode survival')
    await run('/effect give BedLook resistance 60 4 true')
    for (const [dx, dz] of [[11, 9], [-6, 10], [0, 12]]) await run(`/execute positioned ${at[0] + dx} ${at[1]} ${at[2] + dz} positioned over motion_blocking_no_leaves run summon zombie ~ ~ ~ {Tags:["foe"],PersistenceRequired:1b}`, 50)
    await sleep(20000)
    const words = (got.text || []).map(t => (t.message || '').replace(/§./g, '')).join(' ')
    const items = of('mob_equipment').map(p => p.item && p.item.network_id)
    const moves = [...of('move_player'), ...of('move_entity'), ...of('move_entity_delta')]
    check('she walks to them', moves.length > 20, moves.length)
    check('changes what she holds, and changes it back', new Set(items).size >= 2 && items[items.length - 1] !== items[0], items)
    check('and swings it', of('animate').length >= 2, of('animate').length)
    // (One of them speaks, whoever goes first.)
    check('somebody of the Hearth says something', /[A-Z][\w ]+: "/.test(words), words)
    // (One can have landed on a roof, where nobody sees it.)
    const left = +((await run('/execute if entity @e[tag=foe]', 500)).join(' ').match(/ount: (\d+)/) || [0, 0])[1]
    check('zombies are gone', left < 2, left)
    await run('/kill @e[tag=foe]')
  }
  // The inn goes up block by block, and quicker for whoever clicks on it.
  await run('/gamemode creative')
  await run('/time set 1000')
  const works = async () => {
    const line = (await run('/saga works', 500)).find(t => t.startsWith('[{')) || '[]'
    return Object.fromEntries(JSON.parse(line).map(h => [h.house, h]))
  }
  await run('/saga goto first_night', 600)
  await run('/saga skip', 600)
  let w = {}
  for (let i = 0; i < 40 && !(w.inn && w.forge); i++) { await sleep(1000); w = await works() }
  check('two plots are staked out, and nothing stands on them', w.inn && w.forge && w.inn.missing > 500, w)
  if (w.inn) {
    const [bx, by, bz] = w.inn.at, [fx, fy, fz] = w.inn.front
    await run('/saga goto inn', 600)
    await run('/saga step', 300)
    const by_ = [fx + (fx - bx - 0.5) * 0.1, fy, fz + (fz - bz - 0.5) * 0.1]
    await run(`/tp BedLook ${by_.join(' ')}`, 6000)
    const part = async () => (await works()).inn.parts[0]
    got.update_block = []
    let from = await part()
    await sleep(6000)
    const alone = await part() - from
    const seen = (got.update_block || []).filter(p => Math.abs(p.position.x - bx) < 10 && Math.abs(p.position.z - bz) < 10).length
    check('its blocks go in one by one', alone > 2 && alone < 20 && seen > 8, [alone, seen])
    const spot = { x: Math.round(fx + (bx + 0.5 - fx) * 0.45 - 0.5), y: by, z: Math.round(fz + (bz + 0.5 - fz) * 0.45 - 0.5) }
    from = await part()
    for (let i = 0; i < 15; i++) {
      c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
        transaction_data: { action_type: 'click_block', trigger_type: 'player_input', block_position: spot, face: 1, hotbar_slot: 0, hand: 'main_hand',
          held_item: { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: undefined }, player_pos: { x: by_[0], y: by_[1] + 1.62, z: by_[2] }, click_pos: { x: 0.5, y: 1, z: 0.5 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
      await sleep(400)
    }
    const helped = await part() - from
    check('a helping hand makes it quicker', helped > alone + 8, [alone, helped])
  }
  // (Last, as whoever is that far on finds all houses built.)
  await opens('the_stone')
  await opens('the_archive')
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 240000)
main()
