// A Bedrock player opens the Compendium, leafs through it, searches and takes an item out, on
// a running Flint server with compendium.wasm and create.wasm (offline mode, flat world,
// reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/compendium_bedrock.js <port> <console file>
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

  const idOf = n => (own.find(i => i.name === n) || {}).runtime_id
  const custom = it => { try { return it.extra.nbt.nbt.value.display.value.Name.value } catch (e) { return undefined } }
  let page = [], win
  const clear = () => { for (const k of ['container_open', 'container_close', 'inventory_content', 'inventory_slot', 'modal_form_request', 'text']) got[k] = [] }
  // The page as it is now: what came as a whole, and the slots that changed since.
  const read = () => {
    const open = (got.container_open || []).pop()
    if (open) win = open.window_id
    const all = (got.inventory_content || []).filter(p => p.window_id === win).pop()
    if (all) page = all.input.slice()
    for (const p of got.inventory_slot || []) if (p.window_id === win) page[p.slot] = p.item
  }
  const has = i => page[i] && page[i].network_id ? page[i].network_id : 0
  let next = -101
  const click = async (i, ms) => {
    clear()
    c.queue('item_stack_request', { requests: [{ request_id: next, custom_names: [], cause: 'chat_public', actions: [{ type_id: 'take', legacy_type_id: 0, count: 1,
      source: { slot_type: { container_id: 'container', dynamic_container_id: undefined }, slot: i, stack_id: page[i].stack_id || 0 },
      destination: { slot_type: { container_id: 'cursor', dynamic_container_id: undefined }, slot: 0, stack_id: 0 } }] }] })
    next -= 2
    await sleep(ms || 700)
    read()
  }
  // The game shows one screen at a time, and nothing new while one is still on its way out (about
  // half a second, the chat after a command too): it says "busy" to a form and closes a chest at once.
  const GOING = 500
  let chest, form, busyUntil = 0, refused = 0
  const busy = () => chest !== undefined || form !== undefined || Date.now() < busyUntil
  const going = () => { busyUntil = Date.now() + GOING }
  c.on('container_open', p => {
    if (!busy()) { chest = p.window_id; return }
    refused++
    c.queue('container_close', { window_id: -1, window_type: 'none', server: false })
  })
  c.on('container_close', p => {
    if (!p.server || p.window_id !== chest) return
    chest = undefined
    going()
    setTimeout(() => c.queue('container_close', { window_id: p.window_id, window_type: 'container', server: false }), GOING)
  })
  c.on('modal_form_request', p => {
    if (!busy()) { form = p.form_id; return }
    refused++
    got.modal_form_request = (got.modal_form_request || []).filter(f => f !== p)
    c.queue('modal_form_response', { form_id: p.form_id, has_response_data: false, has_cancel_reason: true, cancel_reason: 'busy' })
  })
  clear()
  going()
  await run('/compendium', 3000)
  read()
  const names = page.map(custom)
  check('the book opens at its categories', ['§eBuilding Blocks', '§eCreate', '§eCompendium'].every(n => names.includes(n)), names.filter(Boolean))
  await click(names.indexOf('§eCreate'))
  const listed = page.slice(0, 45).filter(it => it && it.network_id)
  check('a category lists the plugin\'s own items', listed.length === 45 && has(0) === idOf('create:andesite_casing'), [listed.length, has(0), idOf('create:andesite_casing')])
  await click(52, 2500)
  const f = (got.modal_form_request || []).pop(), asks = f && JSON.parse(f.data)
  check('Search asks for a name', asks && asks.type === 'custom_form' && asks.title.includes('Compendium') && form === f.form_id, asks)
  if (f) {
    clear()
    form = undefined
    going()
    c.queue('modal_form_response', { form_id: f.form_id, has_response_data: true, data: JSON.stringify(['create wrench']), has_cancel_reason: false })
    await sleep(3000)
    read()
  }
  const wrench = idOf('create:wrench')
  check('and opens what it finds, with its recipe', has(4) === wrench && has(25) === wrench && has(23) === idOf('minecraft:crafting_table'), [has(4), has(25), has(23), wrench])
  await run('/clear')
  await click(39)
  const have = await run('/clear')
  check('a creative player can take it', have.some(t => /\b1\b/.test(t)), have)
  await click(53)
  check('the last button closes the book', (got.container_close || []).length === 1, got.container_close)
  c.close()
  process.exit(failed ? 1 : 0)
}
setTimeout(() => { console.log('FAIL timed out'); process.exit(1) }, 60000)
main()
