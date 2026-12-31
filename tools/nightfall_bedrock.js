// What a Bedrock player's game is told of the nights: the fogs, and the day whose moon it shows, on a running Flint
// server with nightfall.wasm (offline mode, a flat world, reading console commands from a file). About a minute.
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/nightfall_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const name = 'Night' + Date.now() % 100000
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${String(detail).slice(0, 300)})`) }

async function main () {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: name, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let fogs = []; let times = []
  c.on('player_fog', p => fogs.push(p.stack.join()))
  c.on('set_time', p => times.push(p.time))
  c.on('packet', d => { if (/clock/.test(d.data.name)) { const m = JSON.stringify(d.data.params, (k, v) => typeof v === 'bigint' ? v.toString() : v).match(/"time":"?(-?\d+)/); if (m) times.push(+m[1]) } })
  c.on('error', e => console.log('ERR', e && e.message))
  c.once('start_game', () => c.queue('request_chunk_radius', { chunk_radius: 6 }))
  await new Promise(resolve => c.once('spawn', resolve))
  const say = async (lines, ms = 1500) => {
    fogs = []; times = []
    for (const l of [].concat(lines)) fs.appendFileSync(consoleFile, l.replaceAll('NAME', name) + '\n')
    await sleep(ms)
  }
  const last = a => a[a.length - 1]
  const moon = () => Math.floor(last(times) / 24000) % 8
  await say(['gamerule spawn_mobs false', 'gamemode creative NAME', 'time set 0', 'nightfall auto', 'nightfall plain'], 13000)
  await say(['time set 18000', 'nightfall red'], 15000)
  check('a red fog that comes in steps', last(fogs) === 'nightfall:red_10' && fogs.length > 4, fogs.join(' '))
  check('the moon of day 4, which is the red one', times.length && moon() === 4 && last(times) % 24000 >= 18000, times)
  await say('nightfall dark', 26000)
  check('then a dark one', last(fogs) === 'nightfall:dark_10', fogs.join(' '))
  check('and the usual moon', times.length && moon() !== 4, times)
  await say(['execute at NAME run fill ~-3 ~-1 ~-3 ~3 ~14 ~3 stone hollow', 'execute at NAME run fill ~-3 ~3 ~-3 ~3 ~14 ~3 stone'], 5000)
  check('no fog where no sky is', last(fogs) === '', fogs.join(' '))
  await say(['execute at NAME run fill ~-3 ~ ~-3 ~3 ~14 ~3 air', 'nightfall auto', 'gamerule spawn_mobs true'], 500)
  c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
