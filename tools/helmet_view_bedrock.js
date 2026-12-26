// What a Bedrock player's game is told of the helmet it looks through, on a running Flint server with
// create.wasm and fathoms.wasm (offline mode, reading console commands from a file):
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/helmet_view_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const { Client } = require('./lib_latest_word')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${String(detail).slice(0, 200)})`) }

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: 'BedDiver', raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let told = []
  // The game, whichever order it goes through what it was told in.
  const games = [new Client(), new Client()]
  c.on('animate_entity', p => { if (p.controller !== 'flint.helmet_view') return; told.push(p); for (const g of games) g.tell(p.stop_condition) })
  // The same by a number of the player, which the pack takes first (key 43, one more than the view).
  let number = 0
  c.on('set_entity_data', p => { if (String(p.runtime_entity_id) === String(start && start.runtime_entity_id)) for (const m of p.metadata) if (m.key === 43 || m.key === 'mark_variant' || m.key === 'variant_mark') number = m.value })
  c.on('error', e => console.log('ERR', e && e.message))
  let start
  c.once('start_game', p => { start = p; c.queue('request_chunk_radius', { chunk_radius: 5 }) })
  await new Promise(r => c.once('spawn', r))
  const say = async (line, ms) => { told = []; fs.appendFileSync(consoleFile, line + '\n'); await sleep(ms || 1000) }
  // What the player looks through now: 0 for nothing, or a word on what does not fit together.
  const view = () => {
    const seen = games.map((g, i) => { for (let n = 0; n < 3; n++) g.frame(i === 1); return g.vars['v.flint_view'] })
    return seen[0] === seen[1] && number === seen[0] + 1 ? seen[0] : `variable ${seen}, number ${number}`
  }
  await sleep(1500)
  await say('clear BedDiver', 5500)
  check('nothing on', view() === 0, view())
  const helmets = ['create:copper_diving_helmet', 'create:netherite_diving_helmet', 'fathoms:abyssal_helmet', 'fathoms:diving_helmet']
  const put = helmet => say(`item replace entity BedDiver armor.head with ${helmet}`)
  const of = {}
  for (const helmet of helmets) {
    await say(`give BedDiver ${helmet}`, 300)
    await say('clear BedDiver', 300)
    await put(helmet)
    of[helmet] = view()
    check(`${helmet} as soon as it is on`, of[helmet] >= 1 && of[helmet] <= 4, view())
  }
  check('each has a picture of its own', new Set(Object.values(of)).size === 4, JSON.stringify(of))
  check('it is told of its own player', told.length && String(told[0].runtime_entity_ids[0]) === String(start.runtime_entity_id), told.length)
  for (const i of [0, 3, 1, 0, 2, 3]) {
    await put(helmets[i])
    check(`back to ${helmets[i]}`, view() === of[helmets[i]], view())
  }
  await say('clear BedDiver')
  check('taken off again', view() === 0, view())
  await put(helmets[3])
  await say('execute in the_nether run tp BedDiver 0 120 0', 7000)
  check('again after another dimension', told.length && view() === of[helmets[3]], view())
  await put('minecraft:iron_helmet')
  check('an iron helmet has none', view() === 0, view())
  await sleep(6000)
  games.forEach(g => g.frame())
  check('one expression is left', games.every(g => g.has.length === 1), games.map(g => g.has.length))
  c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
