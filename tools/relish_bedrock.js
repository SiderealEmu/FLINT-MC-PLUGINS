// What Relish sends a Bedrock player: the lines under a food's name and the pictures over the bars. On a running Flint
// server with relish.wasm, in offline mode, that reads console commands from a file:
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/relish_bedrock.js <port> <console file>
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile] = [+process.argv[2], process.argv[3]]
const name = 'Hungry' + Date.now() % 100000
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${String(detail).slice(0, 200)})`) }

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: name, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  // How many pixels are drawn on each bar. (`h` the hearts, `u` the hunger bar.) They come as the subtitle: 9 rows for the
  // hearts, then 9 for the hunger bar, U+EFFF being a pixel that is seen through. And the marks of the titles that came.
  const bars = {}
  let items = ''
  const chat = []
  const titles = new Set()
  c.on('set_title', p => {
    const mark = /^flint_pic_[a-z]_/.exec(p.text)
    const sub = p.type === 'set_subtitle' || p.type === 3
    if (!sub && mark) titles.add(mark[0])
    if (!sub || (p.text && !mark)) return
    // (A title's words come first, in two rows.)
    const rows = p.text.slice(12).split('\n').slice(p.text.startsWith('flint_pic_t_') ? 2 : 0)
    const drawn = r => [...r.join('')].filter(l => l.charCodeAt(0) !== 0xefff).length
    bars.h = drawn(rows.slice(0, 9)); bars.u = drawn(rows.slice(9)); bars.rows = rows.length
    if (process.env.KEEP && p.text) fs.appendFileSync(process.env.KEEP, JSON.stringify(p.text) + '\n')
  })
  const keep = p => { items = JSON.stringify(p, (_, v) => typeof v === 'bigint' ? Number(v) : v) }
  c.on('inventory_content', p => p.window_id === 'inventory' && keep(p))
  c.on('inventory_slot', keep)
  c.on('text', p => chat.push(p.message || ''))
  c.on('error', e => console.log('ERR', e && e.message))
  c.once('start_game', () => c.queue('request_chunk_radius', { chunk_radius: 4 }))
  await new Promise(r => c.once('spawn', r))
  const say = async (lines, ms = 1500) => { for (const l of [].concat(lines)) fs.appendFileSync(consoleFile, l + '\n'); await sleep(ms) }
  await say(['difficulty normal', `gamemode survival ${name}`, `clear ${name}`], 4000)
  const full = bars.u
  check('a fed player has a golden edge', full > 20, full)
  await say(`effect give ${name} hunger 12 250 true`, 14000)
  const hungry = bars.u
  check('it is gone when the saturation is', (hungry || 0) < full, `${full} then ${hungry}`)
  await say(`item replace entity ${name} hotbar.0 with bread 3`)
  check('bread in the hand shows on the hunger bar', bars.u > (hungry || 0) + 20, `${hungry} then ${bars.u}`)
  check('bread says what it gives', /Lore/.test(items) && /bread|lore/i.test(items), items)
  await say(`damage ${name} 8`, 1000)
  await say(`item replace entity ${name} hotbar.0 with golden_apple`)
  check('a golden apple shows on the hearts', bars.h > 20, bars.h)
  await say(`item replace entity ${name} hotbar.0 with air`)
  check('an empty hand shows none', (bars.h || 0) < 20, bars.h)
  await say(`item replace entity ${name} hotbar.0 with bread 3`)
  await say(`gamemode creative ${name}`)
  check('creative mode has no bars', (bars.u || 0) < 20, bars.u)
  check('no title of a bar takes the place of a map', [...titles].every(t => 'lmrb'.includes(t[10])), [...titles])
  c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
