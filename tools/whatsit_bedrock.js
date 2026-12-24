// A Bedrock player looks at things with the Whatsit plugin on, on a running Flint server
// (offline mode, flat world, rcon on):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/whatsit_bedrock.js <port> <rcon port> [rcon password]
// Bedrock shows one bar at a time, so a boss's must win over ours. A scripted client is not
// a console: it reads every packet but draws nothing.
const bedrock = require('bedrock-protocol')
const net = require('net')
const [port, rport, rpass] = [+process.argv[2], +process.argv[3], process.argv[4] || 'x']
const NAME = 'BedLook'
const sleep = ms => new Promise(r => setTimeout(r, ms))
let bad = 0
const check = (what, ok, got) => { if (!ok) bad++; console.log(ok ? 'PASS' : 'FAIL', what, ok ? '' : JSON.stringify(got)) }

function rcon() {
  const s = net.connect(rport, '127.0.0.1'), waiting = new Map()
  let buf = Buffer.alloc(0), next = 1
  s.on('data', d => {
    buf = Buffer.concat([buf, d])
    while (buf.length >= 4 && buf.length >= 4 + buf.readInt32LE(0)) {
      const n = buf.readInt32LE(0), w = waiting.get(buf.readInt32LE(4))
      waiting.delete(buf.readInt32LE(4))
      if (w) w(buf.slice(12, 2 + n).toString())
      buf = buf.slice(4 + n)
    }
  })
  const send = (type, text) => new Promise(resolve => {
    const id = next++, body = Buffer.from(text), b = Buffer.alloc(14 + body.length)
    b.writeInt32LE(10 + body.length, 0); b.writeInt32LE(id, 4); b.writeInt32LE(type, 8); body.copy(b, 12)
    waiting.set(id, resolve); s.write(b)
  })
  return send(3, rpass).then(() => ({ cmd: c => send(2, c), end: () => s.end() }))
}

async function main() {
  const r = await rcon()
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: NAME, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let bar = null, tips = [], closed = null, start, where
  c.on('packet', d => {
    const { name, params: p } = d.data
    // As the game does it: a bar that is there already is not shown a second time. It has to
    // be told its new title, or go first.
    if (name === 'boss_event') {
      const title = (p.title || '').replace(/§./g, '')
      if (p.type === 'hide_bar') bar = null
      else if (p.type === 'show_bar') bar = bar || { title, part: p.progress }
      else if (bar && p.type === 'set_bar_title') bar.title = title
      else if (bar && p.type === 'set_bar_progress') bar.part = p.progress
    }
    if (name === 'move_player') where = p.position
    if (name === 'text' && p.type === 'tip') tips.push(p.message)
    // (Newer servers use the place above the hotbar itself.)
    if (name === 'set_title' && /action_bar/.test(p.type)) tips.push(p.text)
  })
  c.on('error', e => { bad++; console.log('ERR', e && e.message) })
  c.on('close', () => { closed = closed || 'closed' })
  c.once('start_game', p => { start = p })
  await new Promise((resolve, reject) => { c.once('spawn', resolve); setTimeout(() => reject(new Error('no spawn after 20 s')), 20000) })
  c.queue('set_local_player_as_initialized', { runtime_entity_id: start.runtime_entity_id })
  await sleep(1000)
  const is = async (test, secs = 3) => { for (let i = 0; i < secs * 20 && !test(); i++) await sleep(50); return test() }
  const at = `execute at ${NAME} run `
  for (const l of ['difficulty normal', 'gamerule spawn_mobs false', 'kill @e[type=!player]', `gamemode survival ${NAME}`, `tp ${NAME} 0.5 ~ 0.5 0 0`]) await r.cmd(l)
  await sleep(500)
  const type = command => c.queue('command_request', { command, origin: { type: 'player', uuid: '00000000-0000-0000-0000-000000000000', request_id: '', player_entity_id: 0n }, internal: false, version: '1' })
  type('/whatsit top')
  const put = b => r.cmd(at + `setblock ~ ~1 ~3 ${b}`)

  await put('diamond_block')
  check('a block', await is(() => bar && bar.title === 'Block of Diamond | Iron Pickaxe ✘'), bar)
  await put('air')
  check('and nothing', await is(() => !bar), bar)

  // ----- the aim goes from one block straight to the next, never over nothing -----
  await put('stone')
  await r.cmd(at + 'setblock ~1 ~1 ~3 oak_log')
  await r.cmd(at + 'summon cow ~-1 ~1 ~3 {NoAI:1b,Silent:1b}')
  let tick = 0n, yaw = 0
  const still = { x: 0, z: 0 }
  const looks = setInterval(() => where && c.queue('player_auth_input', { pitch: 0, yaw, position: where, move_vector: still, head_yaw: yaw, input_data: {}, input_mode: 'game_pad', play_mode: 'normal', interaction_model: 'crosshair', interact_rotation: still, tick: tick++, delta: { x: 0, y: 0, z: 0 }, analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still }), 50)
  const aim = async (to, want, what) => { yaw = to; check(what, await is(() => bar && want.test(bar.title)), bar) }
  await aim(0, /^Stone/, 'aimed at stone')
  await aim(-18, /^Oak Log/, 'then straight at a log')
  await aim(0, /^Stone/, 'and straight back')
  await aim(18, /^Cow/, 'then straight at a cow')
  await r.cmd('damage @e[type=cow,limit=1] 5')
  check('and its health goes down', await is(() => bar && /5\/10/.test(bar.title) && bar.part === 0.5), bar)
  await aim(0, /^Stone/, 'and back at the stone')
  clearInterval(looks)
  await r.cmd('kill @e[type=cow]')
  await put('barrel')
  await is(() => bar)
  await r.cmd(at + 'summon wither ~20 ~10 ~ {NoAI:1b,Silent:1b}')
  check("a wither's bar has the place", await is(() => bar && /wither/i.test(bar.title)), bar)
  await sleep(1500)
  await put('stone')
  await sleep(1000)
  check('and keeps it', bar && /wither/i.test(bar.title), bar)
  await r.cmd('kill @e[type=wither]')
  check('then ours is back', await is(() => bar && /^Stone/.test(bar.title), 5), bar)
  tips = []
  type('/whatsit hotbar')
  check('above the hotbar', await is(() => !bar && tips.some(t => /Stone/.test(t))), [bar, tips])
  check('still connected', !closed, closed)
  await r.cmd('kill @e[type=!player]')
  c.close(); r.end()
  console.log(bad ? `${bad} FAILED` : 'all passed')
  process.exit(bad ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e.message); process.exit(1) })
