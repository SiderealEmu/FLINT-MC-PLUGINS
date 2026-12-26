// What a Bedrock player's game is told of their own body, on a running Flint server with embody.wasm
// (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/embody_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const { Client } = require('./lib_latest_word')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${String(detail).slice(0, 300)})`) }

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedLooker', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let told = []
  const game = new Client()
  c.on('animate_entity', p => { if (p.controller === 'flint.own_body') { told.push(p); game.tell(p.stop_condition) } })
  c.on('error', e => console.log('ERR', e && e.message))
  let start
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 5 }) })
  await new Promise(r => c.once('spawn', r))
  const say = async (line, ms) => { told = []; fs.appendFileSync(consoleFile, line + '\n'); await sleep(ms || 1000) }
  // What the game ends up with, if it was told anything since the last command.
  const own = name => { for (let n = 0; n < 3; n++) game.frame(); return told.length ? game.vars[name] : undefined }
  const chest = () => own('v.flint_own_chest')
  const shown = () => own('v.flint_own')
  await sleep(1500)
  check('the game is told as its player comes in', shown() === 1, shown())
  check('of its own player', told.length && String(told[0].runtime_entity_ids[0]) === String(start.runtime_entity_id), told.length)
  // (They may have been here before.)
  await say('clear BedLooker')
  await say('time query daytime', 5500)
  check('nothing on yet', chest() === 0, chest())
  await say('item replace entity BedLooker armor.chest with iron_chestplate')
  check('of a chestplate as soon as it is on', chest() === 4, chest())
  await say('item replace entity BedLooker armor.chest with diamond_chestplate')
  check('of another', chest() > 0 && chest() !== 4, chest())
  await say('item replace entity BedLooker armor.chest with iron_chestplate')
  check('of the first again', chest() === 4, chest())
  await say('item replace entity BedLooker armor.legs with leather_leggings[dyed_color=255]')
  check('of dyed leather', own('v.flint_own_legs') === 8 && ['r', 'g', 'b'].map(c => own(`v.flint_own_legs_${c}`)).join() === '0,0,1', JSON.stringify(game.vars))
  await say('execute as BedLooker run body off')
  check('/body off', shown() === 0, shown())
  await say('execute as BedLooker run body on')
  check('/body on', shown() === 1, shown())
  await say('execute in the_nether run tp BedLooker 0 120 0', 7000)
  check('again after another dimension', chest() === 4, chest())
  c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
