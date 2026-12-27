// A Bedrock player opens the Compendium, leafs through it, searches and takes an item out, on
// a running Flint server with compendium.wasm and create.wasm (offline mode, flat world,
// reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/compendium_bedrock.js <port> <console file> [<folder>]
// The folder gets the pages, for tools/panel_preview.py.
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
  check('the book is a real Bedrock item', own.some(i => i.name === 'compendium:compendium'), own.length)

  const run = async (command, ms) => {
    got.text = []
    c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
    await sleep(ms || 400)
    return got.text.map(t => t.message)
  }
  fs.appendFileSync(consoleFile, 'op BedLook\n')
  await sleep(700)
  await run('/gamemode creative')
  await run('/clear')
  // Each plugin has a category of its own in the game's creative inventory.
  const creative = (got.creative_content || [])[0] || { groups: [], items: [] }
  const groups = creative.groups.filter(g => g.name.endsWith(':itemGroup.name'))
  check('the creative inventory has a category for each plugin', groups.some(g => g.name.startsWith('create:')) && groups.some(g => g.name.startsWith('compendium:')), groups.map(g => [g.category, g.name]))

  // The game shows one screen at a time, and nothing new while one is still on its way out (about
  // half a second, the chat after a command too): it says "busy" to a form.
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
  // A page's cards, buttons and tabs: the picture as the pack reads it, and the words. (It says how
  // in shared/panels/src/bedrock.rs.)
  const read = f => (f.buttons || []).slice(0, 29).map(b => {
    if (!b.text) return undefined
    const path = [1, 2, 4, 8, 16, 32, 64].reduce((p, n, i) => p.replace('ABCDEFG'[i].repeat(n), ''), b.text.slice(0, 64)).replace('Z', '')
    const [name, value] = b.text.slice(76).replace(/§./g, '').split('\n')
    return { path, name, value: value || '' }
  })
  const save = (f, name) => { if (process.argv[4]) fs.writeFileSync(`${process.argv[4]}/${name}.json`, JSON.stringify(f)) }
  const names = p => p.map(x => x && x.name)
  going()
  await run('/compendium')
  let f = await shown(), p = read(f)
  save(f, 'home')
  check('the book opens at its categories, right after the command', f.title.startsWith('flint:items:') && ['Building Blocks', 'Create', 'Compendium'].every(n => names(p).includes(n)), names(p))
  const go = async name => {
    const at = names(p).indexOf(name)
    if (at < 0) return check(`there is a "${name}" to press`, false, names(p))
    f = await answer(at)
    p = read(f)
  }
  await go('Building Blocks')
  save(f, 'groups')
  check('a big category has groups', ['Stairs', 'Slabs', 'Copper'].every(n => names(p).includes(n)), names(p))
  await go('Stairs')
  save(f, 'list')
  check('a group lists its items with their pictures', p.slice(0, 20).every(x => x && /^(blocks|items)\//.test(x.path)) && p[3].name === 'Oak Stairs' && p[3].path === 'blocks/planks_oak', p.slice(0, 4))
  await go('Next page')
  check('and has more pages', p.slice(0, 20).every(Boolean) && !names(p).includes('Stone Stairs') && f.title.includes('2 of'), f.title)
  f = await answer(20) // (The first tab, a house, is the way to the first page.)
  p = read(f)
  await go('Create')
  save(f, 'create')
  check('a plugin\'s category has groups too', names(p).includes('Stone') && p.slice(0, 20).some(x => x && /\/create\//.test(x.path)), p.slice(0, 20))
  f = await answer(names(p).indexOf('Search'))
  check('Search asks for a name', f.type === 'custom_form' && f.title.includes('Compendium'), f)
  f = await answer(['create wrench']); p = read(f)
  save(f, 'item')
  const at = n => p[n] && p[n].name
  check('and opens what it finds, with its recipe', at(0) === 'Wrench' && at(11) === 'Wrench' && at(3) === 'Crafting Table' && p[0].path === 'items/create/wrench', p.slice(0, 20).filter(Boolean))
  await run('/clear')
  form = undefined // (The scripted player typed over the page.)
  going()
  await run('/compendium create wrench')
  f = await shown(); p = read(f)
  await go('Take 1')
  check('a creative player can take it, and stays on the page', at(0) === 'Wrench', p.slice(0, 4))
  const have = await run('/clear')
  check('and has it then', have.some(t => /\b1\b/.test(t)), have)
  await go('Back')
  check('Back leads back', names(p).includes('Building Blocks'), names(p))
  const id = form.form_id
  form = undefined
  c.queue('modal_form_response', { form_id: id, has_response_data: false, has_cancel_reason: true, cancel_reason: 'closed' })
  await sleep(1000)
  check('closing the book closes it', !form && !chests, [form, chests])
  // The book in the hand opens it, other things do not.
  const none = { network_id: 0, count: 0, metadata: 0, has_stack_id: false, block_runtime_id: 0, extra: { has_nbt: 'false', can_place_on: [], can_destroy: [] } }
  const use = async item => {
    await run('/clear')
    await run(`/item replace entity BedLook hotbar.0 with ${item}`)
    c.queue('mob_equipment', { runtime_entity_id: start.runtime_entity_id, item: none, slot: 0, selected_slot: 0, window_id: 'inventory' })
    await sleep(1000)
    form = undefined
    c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0, legacy_transactions: undefined }, transaction_type: 'item_use', actions: [],
      transaction_data: { action_type: 'click_air', trigger_type: 'player_input', block_position: { x: 0, y: 0, z: 0 }, face: 255, hotbar_slot: 0, hand: 'main_hand', held_item: none,
        player_pos: start.player_position, click_pos: { x: 0, y: 0, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
    await sleep(1000)
    return form ? names(read(JSON.parse(form.data))) : []
  }
  p = await use('minecraft:stick')
  check('a stick in the hand opens nothing', !p.length, p)
  p = await use('compendium:compendium')
  check('the book in the hand opens it', p.includes('Building Blocks'), p)
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 60000)
main()
