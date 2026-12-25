// The leaves a Bedrock player is shown in calm weather and in a storm, on a running Flint server with daybreak.wasm
// (with Tempest or without: then the game's own thunder is the storm), in offline mode, reading console commands from a file:
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/leaves_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const name = 'Leafy' + Date.now() % 100000
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${String(detail).slice(0, 300)})`) }

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: name, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let start
  // The block last told for the place the test looks at.
  const at = { x: 104, y: 200, z: 100 }
  let last, times = 0
  const here = p => p.x === at.x && p.y === at.y && p.z === at.z
  const see = id => { last = id; times++ }
  c.on('update_block', p => here(p.position) && p.layer === 0 && see(p.block_runtime_id))
  c.on('update_subchunk_blocks', p => p.blocks.forEach(b => here(b.position) && see(b.runtime_id)))
  c.on('error', e => console.log('ERR', e && e.message))
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 5 }) })
  await new Promise(r => c.once('spawn', r))
  const say = async (lines, ms = 1500) => { for (const l of [].concat(lines)) fs.appendFileSync(consoleFile, l + '\n'); await sleep(ms) }
  const own = start.block_properties.map(b => b.name).filter(n => n.includes('storm_in_'))
  check('it knows the leaves of a storm', own.length === 14 || own.length === 10, own.join())
  await say(['weather clear', `gamemode creative ${name}`, `execute in overworld run tp ${name} 100.5 201 100.5`], 6000)
  await say(['fill 98 199 98 110 199 102 stone', 'setblock 104 200 100 air'])
  await say('setblock 104 200 100 oak_leaves[persistent=true]')
  const calm = last
  check('leaves are placed', times > 0, calm)
  await say('weather thunder', 9000)
  const storm = last
  check('they change in a storm', storm !== calm, `${calm} then ${storm}`)
  await say('setblock 104 200 100 air')
  await say('setblock 104 200 100 oak_leaves[persistent=true]')
  check('leaves placed in a storm do too', last === storm, last)
  await say(['setblock 104 200 100 stone'])
  check('other blocks do not', last !== storm && last !== calm, last)
  await say('setblock 104 200 100 oak_leaves[persistent=true]')
  await say('weather clear', 12000)
  check('and they calm down again', last === calm, last)
  c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
