// What a Bedrock player sees of a backpack on their own back and on somebody else's. On a running Flint server with
// haversack, in offline mode, that reads console commands from a file:
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/haversack_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${JSON.stringify(detail, (k, v) => typeof v === 'bigint' ? String(v) : v)?.slice(0, 300)})`) }
const say = async (lines, ms = 900) => { for (const l of [].concat(lines)) fs.appendFileSync(consoleFile, l + '\n'); await sleep(ms) }

// (The game tells twenty times a second where it is, and Flint sends some things only then.)
const still = { x: 0, z: 0 }
const INPUT = {
  yaw: 0, move_vector: still, head_yaw: 0, input_data: ['vertical_collision'], input_mode: 'game_pad', play_mode: 'normal', interaction_model: 'crosshair',
  interact_rotation: still, delta: { x: 0, y: 0, z: 0 }, transaction: undefined, item_stack_request: undefined, block_action: undefined,
  analogue_move_vector: still, camera_orientation: { x: 0, y: 0, z: 1 }, raw_move_vector: still
}

async function join(name) {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: name, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const me = { c, name, packs: new Map(), people: new Map() }
  const scale = list => list.find(m => m.key === 'scale' || m.key === 38)?.value
  c.on('error', e => console.log('ERR', e && e.message))
  c.on('start_game', p => { me.id = p.runtime_entity_id; me.pos = p.player_position; c.queue('request_chunk_radius', { chunk_radius: 4 }) })
  c.on('add_player', p => me.people.set(p.username, p.runtime_id ?? p.runtime_entity_id))
  c.on('add_entity', p => { if (/model|haversack/.test(p.entity_type)) me.packs.set(String(p.runtime_id), { type: p.entity_type, scale: scale(p.metadata) }) })
  c.on('set_entity_link', p => { const at = me.packs.get(String(p.link.rider_entity_id)); if (at) Object.assign(at, { on: p.link.ridden_entity_id, how: p.link.type }) })
  c.on('set_entity_data', p => { const at = me.packs.get(String(p.runtime_entity_id)), s = scale(p.metadata); if (at && s !== undefined) at.scale = s })
  c.on('remove_entity', p => me.packs.delete(String(p.entity_id_self)))
  c.on('move_player', p => { if (p.runtime_id === me.id) me.pos = p.position })
  await new Promise(r => c.once('spawn', r))
  c.queue('set_local_player_as_initialized', { runtime_entity_id: me.id })
  let tick = 0n
  me.pitch = 0
  setInterval(() => c.queue('player_auth_input', { ...INPUT, pitch: me.pitch, position: me.pos, tick: tick++ }), 50)
  return me
}

async function main() {
  const a = await join('Packer' + Date.now() % 10000)
  await sleep(1000)
  const packs = w => [...w.packs.values()]
  await say([`gamemode creative ${a.name}`, `give ${a.name} haversack:iron_backpack`, `execute as ${a.name} run backpack on`], 1500)
  check('their own pack is three models that ride them', packs(a).length === 3 && packs(a).every(p => p.scale > 0.9 && p.on === BigInt(a.id)), packs(a))
  const b = await join('Watcher' + Date.now() % 10000)
  await sleep(2000)
  check('somebody who joins later sees it on them', packs(b).length === 3 && packs(b).every(p => p.scale > 0.9 && p.on !== undefined), packs(b))
  const look = async pitch => { a.pitch = pitch; await sleep(700) }
  const down = () => packs(a).filter(p => p.scale === 0).length
  await look(20)
  check('looking down a little hides the straps from their own eyes', down() === 1, packs(a))
  await look(85)
  check('looking at their feet hides all of it', down() === 3, packs(a))
  check('but not from others', packs(b).every(p => p.scale > 0.9), packs(b))
  await look(0)
  check('looking up brings it back', down() === 0, packs(a))
  await say(`execute as ${a.name} run backpack off`, 1500)
  check('taken off, it is gone for both', packs(a).length + packs(b).length === 0, [packs(a), packs(b)])
  a.c.close(); b.c.close()
  console.log(failed ? `${failed} FAILED` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
