// What a Bedrock player's game is told of a storm: rain only where it is, the fog, the sounds, the
// tornado's rings and leaves that fly, on a running Flint server with tempest.wasm (offline mode, a flat
// world, reading console commands from a file). It takes about three minutes.
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/tempest_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const name = 'Storm' + Date.now() % 100000
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${String(detail).slice(0, 300)})`) }

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: name, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  let fogs = [], events = [], made = [], heard = [], flown = [], particles = 0
  const told = []
  c.on('text', p => { if (/ummon|falling/i.test(JSON.stringify([p.message, p.parameters]))) told.push(p.message) })
  c.on('player_fog', p => fogs.push(p.stack.join()))
  c.on('level_event', p => events.push(p.event))
  c.on('add_entity', p => made.push(p.entity_type))
  c.on('play_sound', p => heard.push(p.name))
  c.on('spawn_particle_effect', p => { particles++; flown.push(p.particle_name) })
  c.on('error', e => console.log('ERR', e && e.message))
  c.once('start_game', () => c.queue('request_chunk_radius', { chunk_radius: 8 }))
  await new Promise(r => c.once('spawn', r))
  const say = async (lines, ms = 500) => {
    fogs = []; events = []; made = []; heard = []; flown = []; particles = 0
    for (const l of [].concat(lines)) fs.appendFileSync(consoleFile, l.replaceAll('BedStorm', name) + '\n')
    await sleep(ms)
  }
  const X = 900
  await say(['gamerule spawn_mobs false', 'tempest end', 'tempest wind 0', 'gamemode creative BedStorm', `execute in overworld run tp BedStorm ${X}.5 -60 ${X}.5`], 5000)
  await say(`execute positioned ${X + 300} -60 ${X} run tempest make rain 3 60`, 14000)
  check('no rain beside a storm', !events.some(e => /rain/.test(e)), events)
  // (It falls 20 to 50 seconds after a storm forms, once its clouds are there.)
  await say('execute at BedStorm run tempest make rain 3 60', 58000)
  check('rain below one', events.some(e => /start_rain|rain_start/.test(e)), events)
  await say(`tp BedStorm ${X}.5 -60 ${X + 250}.5`, 9000)
  check('and none once one has left', events.some(e => /stop_rain|rain_stop/.test(e)), events)
  await say(['tempest end', `tp BedStorm ${X}.5 -60 ${X}.5`], 1000)
  await say('execute at BedStorm run tempest make sandstorm 3 100', 18000)
  const sand = fogs.filter(f => /^tempest:sand_\d+$/.test(f)).map(f => +f.split('_')[1])
  check('fog that thickens', sand.length > 2 && sand.every((n, i) => !i || n > sand[i - 1]), fogs.join(' '))
  check('sand flies', particles > 100, particles)
  check('the storm is heard', heard.some(h => /tempest/.test(h)), [...new Set(heard)])
  await say('tempest end', 33000)
  check('and the fog clears', fogs.length && fogs[fogs.length - 1] === '', fogs.join(' '))
  await say([`fill ${X + 4} -56 ${X + 4} ${X + 9} -53 ${X + 9} oak_leaves[persistent=true]`, 'tempest wind 80'], 7000)
  check('leaves fly off, and nothing is put into the trees', flown.some(m => /tempest:leaf/.test(m)) && !made.length, `${[...new Set(flown)]} ${[...new Set(made)]}`)
  await say([`fill ${X + 4} -56 ${X + 4} ${X + 9} -53 ${X + 9} air`, `fill ${X + 25} -60 ${X - 35} ${X + 95} -60 ${X + 35} oak_planks`, `execute positioned ${X + 60} -60 ${X} run tempest make tornado 3 90`], 74000)
  const rings = made.filter(m => /ring/.test(m)).length
  // (An operator, as those are told what commands do.)
  check('blocks fly, and nothing is said of them', made.some(m => /falling_block/.test(m)) && !told.length, `${made.filter(m => /falling_block/.test(m)).length} blocks, ${told.length} lines ${told[0] || ''}`)
  check("a tornado's rings", rings >= 14, `${rings}: ${[...new Set(made)]}`)
  await say(['tempest end', 'tempest wind auto', 'deop BedStorm'])
  c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
