// What a Bedrock player is sent of dropped items with the Heft plugin on, on a running Flint
// server (offline mode, flat world, rcon on):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/heft_bedrock.js <port> <rcon port> [rcon password]
// A scripted client reads every packet but draws nothing: how it looks needs a real device.
const bedrock = require('bedrock-protocol')
const net = require('net')
const [port, rport, rpass] = [+process.argv[2], +process.argv[3], process.argv[4] || 'x']
const NAME = 'BedHeft'
const sleep = ms => new Promise(r => setTimeout(r, ms))
let bad = 0
const text = v => JSON.stringify(v, (k, x) => typeof x === 'bigint' ? String(x) : x)
const check = (what, ok, got) => { if (!ok) bad++; console.log(ok ? 'PASS' : 'FAIL', what, ok ? '' : (text(got) || '').slice(0, 600)) }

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
  const send = (type, line) => new Promise(resolve => {
    const id = next++, body = Buffer.from(line), b = Buffer.alloc(14 + body.length)
    b.writeInt32LE(10 + body.length, 0); b.writeInt32LE(id, 4); b.writeInt32LE(type, 8); body.copy(b, 12)
    waiting.set(id, resolve); s.write(b)
  })
  return send(3, rpass).then(() => ({ cmd: c => send(2, c), end: () => s.end() }))
}

async function main() {
  const r = await rcon()
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: NAME, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let poses = new Map(), items = [], shown = new Map(), gone = new Set(), taken = [], sounds = [], start, closed = null
  c.on('packet', d => {
    const { name, params: p } = d.data
    if (name === 'add_item_entity') items.push(p)
    if (name === 'add_entity') shown.set(String(p.runtime_id), p)
    if (name === 'remove_entity') { shown.delete(String(p.entity_id_self)); gone.add(String(p.entity_id_self)) }
    if (name === 'take_item_entity') taken.push(p)
    if (name === 'animate_entity') for (const id of p.runtime_entity_ids || []) poses.set(String(id), [...(poses.get(String(id)) || []), text(p)])
    // (Since Flint 0.119 what turns is led by numbers in the fox's own data.)
    if (name === 'set_entity_data') poses.set(String(p.runtime_entity_id), [...(poses.get(String(p.runtime_entity_id)) || []), text(p)])
    if (/sound/.test(name)) sounds.push(p)
  })
  c.on('error', e => { bad++; console.log('ERR', e && e.message) })
  c.on('close', () => { closed = closed || 'closed' })
  c.once('start_game', p => { start = p })
  await new Promise((resolve, reject) => { c.once('spawn', resolve); setTimeout(() => reject(new Error('no spawn after 20 s')), 20000) })
  c.queue('set_local_player_as_initialized', { runtime_entity_id: start.runtime_entity_id })
  await sleep(1000)
  // (What the animals drop goes too: it would lie there as well.)
  for (const l of ['difficulty peaceful', 'gamerule spawn_mobs false', 'kill @e[type=!player]', 'kill @e[type=item]', `gamemode survival ${NAME}`, `tp ${NAME} 0.5 ~ 0.5 0 0`, `clear ${NAME}`]) await r.cmd(l)
  await sleep(500)
  const foxes = () => [...shown].filter(([, p]) => p.entity_type === 'minecraft:fox').map(([id]) => id)
  items = []; sounds = []
  const at = `execute at ${NAME} run `
  await r.cmd(at + 'summon item ~ ~2 ~4 {Item:{id:"minecraft:iron_sword",count:1},PickupDelay:900s}')
  await r.cmd(at + 'summon item ~2 ~2 ~4 {Item:{id:"minecraft:stone",count:64},PickupDelay:900s}')
  await sleep(2000)
  // Flint draws an item display as an invisible fox that holds the item.
  check('nobody is shown the game\'s own items', items.length === 0, items)
  const lie = foxes()
  check('one sword and a pile of three stones lie there', lie.length === 4, [...shown.values()].map(p => p.entity_type))
  // One that glides is sent a formula that goes by the time (`q.life_time`), which a real Xbox gets wrong.
  check('they tumble', lie.some(id => (poses.get(id) || []).length > 12), lie.map(id => (poses.get(id) || []).length))
  check('without ever gliding', lie.every(id => (poses.get(id) || []).length && !poses.get(id).some(t => t.includes('q.life_time'))), lie.map(id => (poses.get(id) || []).pop()))
  const last = lie.map(id => (poses.get(id) || []).length)
  await sleep(700)
  check('and are told nothing more once they lie', lie.every((id, i) => (poses.get(id) || []).length === last[i]), last)
  check('landing is heard', sounds.length > 0, sounds)
  await r.cmd('kill @e[type=item]')
  await sleep(500)
  check('they go when the items do', foxes().length === 0, foxes())
  sounds = []
  await r.cmd(at + 'summon item ~ ~0.5 ~0.5 {Item:{id:"minecraft:diamond",count:2}}')
  await sleep(1200)
  check('and leave nothing behind', foxes().length === 0, foxes())
  check('picking up works', /diamond/.test(await r.cmd(`data get entity ${NAME} Inventory`)), taken)
  check('still connected', !closed, closed)
  c.close(); r.end()
  console.log(bad ? `${bad} FAILED` : 'all passed')
  process.exit(bad ? 1 : 0)
}
main().catch(e => { console.log('FAIL', e.message); process.exit(1) })
