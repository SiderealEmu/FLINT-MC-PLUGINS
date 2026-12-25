// The fog a Bedrock player's game is told to lay over the biome's as they put on diving gear, on a running Flint
// server with daybreak.wasm and fathoms.wasm (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/daybreak_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
// (A new player each time: one of before may be dead, or somewhere else.)
const name = 'Diver' + Date.now() % 100000
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${String(detail).slice(0, 300)})`) }

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: name, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let told = []
  c.on('player_fog', p => told.push(p.stack.join()))
  c.on('error', e => console.log('ERR', e && e.message))
  c.once('start_game', () => c.queue('request_chunk_radius', { chunk_radius: 5 }))
  await new Promise(r => c.once('spawn', r))
  // What was told in the time after a command.
  const say = async (lines, ms = 1500) => { told = []; for (const l of [].concat(lines)) fs.appendFileSync(consoleFile, l.replaceAll('BedDiver', name) + '\n'); await sleep(ms); return told }
  const gear = kind => ['head helmet', 'chest suit', 'legs leggings', 'feet flippers'].map(p => p.split(' ')).map(([slot, piece]) => `item replace entity BedDiver armor.${slot} with ${kind ? `fathoms:${kind}_${piece}` : 'air'}`)
  await sleep(1500)
  await say(['gamemode survival BedDiver', 'clear BedDiver', 'effect clear BedDiver', 'forceload add 100 100', 'gamemode creative BedDiver', 'execute in overworld run tp BedDiver 100.5 230 100.5'], 8000)
  await say(['fill 98 201 98 102 206 102 glass', 'fill 99 201 99 101 205 101 water', 'fillbiome 90 190 90 110 220 110 minecraft:ocean', 'fillbiome 90 0 90 110 30 110 minecraft:ocean', 'tp BedDiver 100.5 202 100.5', 'gamemode survival BedDiver'], 3000)
  let t = await say('time query daytime')
  check('nothing without gear', !t.length, t)
  t = await say(gear('diving'), 4000)
  check('diving gear clears the water', t.join('|') === 'daybreak:clear', t.join('|'))
  await say('fillbiome 90 190 90 110 220 110 minecraft:warm_ocean', 100)
  t = await say('time query daytime', 1500)
  check('in the colour of the ocean one is in', t.join('|') === 'daybreak:clear_warm', t.join('|'))
  t = await say(['fill 98 9 98 102 16 102 glass', 'fill 99 10 99 101 15 101 water', 'tp BedDiver 100.5 11 100.5'], 3000)
  check('the darker one in the deep', t.join('|') === 'daybreak:clear_deep', t.join('|'))
  await say(gear(''), 1500)
  t = await say('effect clear BedDiver')
  check('and none once it is off', t.join('|') === '' && t.length === 1, JSON.stringify(t))
  t = await say('effect give BedDiver night_vision 60')
  check('night vision does it too', t.join('|') === 'daybreak:clear_deep', t.join('|'))
  t = await say('plugins reload', 6000)
  check('a diver has it back after a reload', t[t.length - 1] === 'daybreak:clear_deep', JSON.stringify(t))
  t = await say('execute in the_nether run tp BedDiver 0 120 0', 6000)
  t = await say('effect clear BedDiver')
  check('taken back in another dimension', t.length === 1 && t[0] === '', JSON.stringify(t))
  c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
