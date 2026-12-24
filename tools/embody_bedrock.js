// What a Bedrock player's game is told of their own body, on a running Flint server with embody.wasm
// (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/embody_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${String(detail).slice(0, 300)})`) }

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedLooker', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let told = []
  c.on('animate_entity', p => { if (p.controller === 'flint.own_body') told.push(p) })
  c.on('error', e => console.log('ERR', e && e.message))
  let start
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 5 }) })
  await new Promise(r => c.once('spawn', r))
  const say = async (line, ms) => { told = []; fs.appendFileSync(consoleFile, line + '\n'); await sleep(ms || 1000) }
  const last = () => told.length ? told[told.length - 1].stop_condition : ''
  await sleep(1500)
  check('the game is told as its player comes in', last().startsWith('v.flint_own=1;'), last())
  check('of its own player', told.length && String(told[0].runtime_entity_ids[0]) === String(start.runtime_entity_id), told.length)
  // (They may have been here before.)
  await say('clear BedLooker')
  await say('time query daytime', 5500)
  check('nothing on yet', last().includes('v.flint_own_chest=0;'), last())
  await say('item replace entity BedLooker armor.chest with iron_chestplate')
  check('of a chestplate as soon as it is on', last().includes('v.flint_own_chest=4;'), last())
  await say('item replace entity BedLooker armor.legs with leather_leggings[dyed_color=255]')
  check('of dyed leather', last().includes('v.flint_own_legs=8;v.flint_own_legs_r=0.000;v.flint_own_legs_g=0.000;v.flint_own_legs_b=1.000;'), last())
  await say('execute as BedLooker run body off')
  check('/body off', last() === 'v.flint_own=0;', last())
  await say('execute as BedLooker run body on')
  check('/body on', last().startsWith('v.flint_own=1;'), last())
  await say('execute in the_nether run tp BedLooker 0 120 0', 7000)
  check('again after another dimension', last().includes('v.flint_own_chest=4;'), last())
  c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
