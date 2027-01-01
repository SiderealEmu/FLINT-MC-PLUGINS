// Fishing with Creel as a Bedrock player. On a running Flint server with creel.wasm, in offline mode, on a flat world,
// that reads console commands from a file:
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/creel_bedrock.js <port> <console file>
// It casts, strikes when the float goes under, fights a salmon by what the bars say, and opens the log.
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const name = 'Angler' + Date.now() % 100000
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${String(detail).slice(0, 300)})`) }
const bare = t => String(t || '').replace(/§./g, '')

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: name, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const bars = new Map(), said = [], kinds = {}, forms = [], moves = {}
  let held = null, pos = null, yaw = 0, tick = 0n, hook = null
  const keep = (slot, item) => { if (slot === 0) held = item }
  c.on('inventory_content', p => p.window_id === 'inventory' && keep(0, p.input[0]))
  c.on('inventory_slot', p => p.window_id === 'inventory' && keep(p.slot, p.item))
  c.on('boss_event', p => {
    if (process.env.CREEL_SHOW) console.log(JSON.stringify(p, (_, v) => typeof v === 'bigint' ? String(v) : v))
    const id = String(p.boss_entity_id)
    if (p.type === 'show_bar') bars.set(id, [bare(p.title), p.bar_progress ?? p.progress])
    else if (p.type === 'hide_bar') bars.delete(id)
    else if (bars.has(id)) {
      if (p.title !== undefined) bars.get(id)[0] = bare(p.title)
      if (p.bar_progress !== undefined || p.progress !== undefined) bars.get(id)[1] = p.bar_progress ?? p.progress
    }
  })
  c.on('text', p => said.push(bare(p.message)))
  c.on('set_title', p => said.push(bare(p.text)))
  c.on('toast_request', p => said.push(bare(p.title) + ' ' + bare(p.message)))
  c.on('add_entity', p => { kinds[p.runtime_id] = p.entity_type; if (p.entity_type === 'minecraft:fishing_hook') hook = p.runtime_id })
  for (const e of ['move_entity', 'move_entity_delta']) c.on(e, p => { const k = kinds[p.runtime_entity_id ?? p.runtime_id]; if (k) moves[k] = (moves[k] || 0) + 1 })
  let dips = 0
  c.on('entity_event', p => { if (/fish_hook_hook/.test(String(p.event_id))) dips++ })
  c.on('modal_form_request', p => forms.push(p))
  c.on('move_player', p => { if (pos) pos = p.position })
  c.on('error', e => console.log('ERR', e && e.message))
  c.once('start_game', p => { pos = p.player_position; c.queue('request_chunk_radius', { chunk_radius: 4 }) })
  await new Promise(r => c.once('spawn', r))
  const say = async (lines, ms = 300) => { for (const l of [].concat(lines)) fs.appendFileSync(consoleFile, l + '\n'); await sleep(ms) }
  const look = () => c.queue('player_auth_input', {
    pitch: 5, yaw, position: pos, move_vector: { x: 0, z: 0 }, head_yaw: yaw, input_data: {}, input_mode: 'touch', play_mode: 'normal', interaction_model: 'touch',
    interact_rotation: { x: 5, z: yaw }, tick: tick++, delta: { x: 0, y: 0, z: 0 }, analogue_move_vector: { x: 0, z: 0 }, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: { x: 0, z: 0 }
  })
  const walk = setInterval(look, 50)
  const click = () => c.queue('inventory_transaction', { transaction: { legacy: { legacy_request_id: 0 }, transaction_type: 'item_use', actions: [], transaction_data: {
    action_type: 'click_air', trigger_type: 'player_input', block_position: { x: 0, y: 0, z: 0 }, face: 255, hotbar_slot: 0, held_item: held, player_pos: pos, click_pos: { x: 0, y: 0, z: 0 }, block_runtime_id: 0, client_prediction: 'success', client_cooldown_state: 'off' } } })
  const fy = Math.round(pos.y - 1.62)
  await say([`op ${name}`, 'difficulty peaceful', 'weather clear', 'time set noon', `gamemode survival ${name}`, `clear ${name}`, `fill -14 ${fy - 3} 3 14 ${fy - 1} 30 water`, `tp ${name} 0.5 ${fy} 0.5 0 5`,
    `item replace entity ${name} hotbar.0 with fishing_rod[enchantments={lure:3}]`], 1500)
  pos = { x: 0.5, y: fy + 1.62, z: 0.5 }
  const at = () => execPos()
  function execPos() { return pos }
  click(); await sleep(2500)
  check('the hook is out', hook !== null, [...new Set(Object.values(kinds))])

  // A fight.
  await say(`execute as ${name} run fish hook salmon 110`, 600)
  check('a bar shows the fight, with the fish in its words', bars.size === 1 && / m, \d+%/.test([...bars.values()][0][0]), JSON.stringify([...bars.values()]))
  check('a fish is seen', Object.values(kinds).includes('minecraft:salmon'), [...new Set(Object.values(kinds))])
  const start = Date.now(); let last = 0; const words = new Set()
  while (bars.size && Date.now() - start < 60000) {
    const line = [...bars.values()][0]
    if (line) {
      words.add(line[0])
      if (/Look right/.test(line[0])) yaw = 25; else if (/Look left/.test(line[0])) yaw = -25; else if (!/this way/.test(line[0])) yaw = 0
      if (line[1] < 0.66 && !/leaps|Let it go/.test(line[0]) && Date.now() - last > 300) { last = Date.now(); click() }
    }
    await sleep(50)
  }
  await sleep(1500)
  check('it is landed', said.some(s => /Salmon, 1.10 m/.test(s)), `${((Date.now() - start) / 1000).toFixed(0)} s, ${[...words].join(' / ')}, ${said.slice(-4).join(' / ')}`)
  check('the fish moved as it was seen to', (moves['minecraft:salmon'] || 0) > 30, JSON.stringify(moves))

  // A bite of its own.
  yaw = 0
  await say(`gamemode survival ${name}`, 300)
  said.length = 0; dips = 0
  click()
  const until = Date.now() + 35000
  while (!dips && Date.now() < until) await sleep(30)
  await sleep(100); click(); await sleep(900)
  check('a bite can be struck', bars.size === 1 || said.some(s => /\d+ c?m, /.test(s)), `${dips} ${JSON.stringify([...bars.values()])} ${said.slice(-3).join(' / ')}`)

  // The log.
  await say(`execute as ${name} run fish`, 1200)
  const form = forms.at(-1) && JSON.parse(forms.at(-1).data)
  check('the log opens with its pictures', form && /Rivers/.test(JSON.stringify(form)) && /items\/creel\/unknown_fish/.test(JSON.stringify(form)), form && JSON.stringify(form))
  clearInterval(walk); c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
