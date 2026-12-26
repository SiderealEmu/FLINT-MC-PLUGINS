// What a Bedrock player's game is told of the helmet it looks through, on a running Flint server with
// create.wasm and fathoms.wasm (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/helmet_view_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${String(detail).slice(0, 200)})`) }

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedDiver', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let told = []
  c.on('animate_entity', p => { if (p.controller === 'flint.helmet_view') told.push(p) })
  c.on('error', e => console.log('ERR', e && e.message))
  let start
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 5 }) })
  await new Promise(r => c.once('spawn', r))
  const say = async (line, ms) => { told = []; fs.appendFileSync(consoleFile, line + '\n'); await sleep(ms || 1000) }
  const last = () => told.length ? told[told.length - 1].stop_condition : ''
  await sleep(1500)
  await say('clear BedDiver', 5500)
  check('nothing on', last() === 'v.flint_view=0;', last())
  const seen = new Set()
  for (const helmet of ['create:copper_diving_helmet', 'create:netherite_diving_helmet', 'fathoms:abyssal_helmet', 'fathoms:diving_helmet']) {
    await say(`give BedDiver ${helmet}`, 300)
    await say(`clear BedDiver`, 300)
    await say(`item replace entity BedDiver armor.head with ${helmet}`)
    check(`${helmet} as soon as it is on`, /^v\.flint_view=[1-4];$/.test(last()), last())
    seen.add(last())
  }
  check('each has a picture of its own', seen.size === 4, [...seen])
  check('it is told of its own player', told.length && String(told[0].runtime_entity_ids[0]) === String(start.runtime_entity_id), told.length)
  await say('execute in the_nether run tp BedDiver 0 120 0', 7000)
  check('again after another dimension', last() === [...seen][3], last())
  await say('item replace entity BedDiver armor.head with minecraft:iron_helmet')
  check('an iron helmet has none', last() === 'v.flint_view=0;', last())
  c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
