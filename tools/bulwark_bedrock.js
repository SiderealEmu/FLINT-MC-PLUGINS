// What Bulwark shows a Bedrock player. On a running Flint server with bulwark, maps and regalia, in offline mode, that
// reads console commands from a file:
//   NODE_PATH=<flint>/tools/bedrock_tests/node_modules node tools/bulwark_bedrock.js <port> <console file> [out folder]
// In the out folder: each look as a .ppm picture.
const bedrock = require('bedrock-protocol')
const fs = require('fs')
const [port, consoleFile, out] = [+process.argv[2], process.argv[3], process.argv[4]]
const name = 'Armored' + Date.now() % 10000
const sleep = ms => new Promise(r => setTimeout(r, ms))
let failed = 0
const check = (what, ok, detail) => { if (!ok) failed++; console.log(`${ok ? 'PASS' : 'FAIL'} ${what} (${JSON.stringify(detail).slice(0, 300)})`) }

// The letters of sheet.rs.
const font = {}
for (const m of fs.readFileSync(__dirname + '/../plugins/bulwark/src/sheet.rs', 'utf8').matchAll(/\('(.)', \[([\d, ]+)\]\)/g)) font[m[2]] = m[1]
const COLOURS = { white: [255, 255, 255], yellow: [255, 216, 58], orange: [255, 154, 46], red: [255, 80, 72] }

// A character of the pack's stands for a colour (src/plugin/pictures/bedrock.rs): 13 shades of red and green, 12 of blue.
const colour = ch => {
  const n = ch.charCodeAt(0) - 0xe800
  return n === 2047 ? null : [Math.floor(n / 156) * 255 / 12, Math.floor(n / 12) % 13 * 255 / 12, n % 12 * 255 / 11]
}
const near = c => c && Object.keys(COLOURS).find(k => COLOURS[k].every((v, i) => Math.abs(v - c[i]) < 14))

function numbers(rows, below) {
  const all = []
  for (let y = below; y + 5 <= rows.length; y++) {
    const at = (x, n) => near(rows[y + n][x]), groups = []
    for (let x = 0; x < rows[y].length; x++) {
      if (![0, 1, 2, 3, 4].some(n => at(x, n))) continue
      const g = groups[groups.length - 1]
      if (g && x - g[1] <= 2) g[1] = x; else groups.push([x, x])
    }
    const words = groups.map(([a, b]) => {
      let text = '', c
      for (let x = a; x <= b; x += 4) {
        text += font[[0, 1, 2, 3, 4].map(n => [0, 1, 2].reduce((s, i) => { c = c || at(x + i, n); return s + (at(x + i, n) ? 4 >> i : 0) }, 0)).join(', ')] || '?'
      }
      return `${text} ${c}`
    })
    if (words.length && !words.some(w => w.includes('?'))) all.push(words)
  }
  return all
}

async function main() {
  const c = bedrock.createClient({ host: '127.0.0.1', port, offline: true, username: name, raknetBackend: 'jsp-raknet', version: '1.26.70' })
  const marks = new Set()
  let rows = []
  c.on('set_title', p => {
    // (The corners' pictures; `t` are a title's words, `b` what is over the bars.)
    const mark = /^flint_pic_([lmr])_/.exec(p.text)
    if (!mark) return
    marks.add(mark[1])
    rows = p.text.slice(12).split('\n').filter(l => l).map(l => [...l].map(colour))
  })
  c.on('error', e => console.log('ERR', e && e.message))
  c.once('start_game', () => c.queue('request_chunk_radius', { chunk_radius: 4 }))
  await new Promise(r => c.once('spawn', r))
  const say = async (lines, ms = 1200) => { for (const l of [].concat(lines)) fs.appendFileSync(consoleFile, l + '\n'); await sleep(ms) }
  const put = (slot, item) => `item replace entity ${name} ${slot} with ${item}`
  const look = what => {
    if (out && rows.length) {
      const w = Math.max(...rows.map(r => r.length))
      fs.mkdirSync(out, { recursive: true })
      fs.writeFileSync(`${out}/${what}.ppm`, `P3 ${w} ${rows.length} 255\n` + rows.map(r => Array.from({ length: w }, (_, x) => (r[x] || [112, 144, 176]).map(Math.round).join(' ')).join('\n')).join('\n'))
    }
    return rows
  }
  await say(['difficulty peaceful', `gamemode survival ${name}`, `clear ${name}`], 7000)
  const low = look('bare').length
  check('the minimap is there', low > 40, low)
  await say([put('armor.head', 'diamond_helmet[damage=40]'), put('armor.chest', 'iron_chestplate[damage=130]'), put('armor.legs', 'leather_leggings[damage=60,dyed_color=3847130]'), put('armor.feet', 'golden_boots[damage=85]')], 7000)
  let got = numbers(look('worn'), low)
  check('four pieces under it, in one picture with the map', JSON.stringify(got) === '[["323 white","110 yellow","15 orange","6 red"]]', got)
  check('the minimap is still whole', rows.slice(6, 40).every(r => r.filter(x => x).length > 30), rows.length)
  await say([put('hotbar.0', 'bow[damage=20]'), put('hotbar.8', 'arrow 37')])
  got = numbers(look('bow'), low)
  check('a bow and its arrows', JSON.stringify(got[1]) === '["364 white","37 white"]', got)
  await say([put('hotbar.0', 'air'), ...[['head', 'helmet'], ['chest', 'chestplate'], ['legs', 'leggings'], ['feet', 'boots']].map(([s, p]) => put('armor.' + s, 'regalia:gale_' + p))], 2000)
  got = numbers(look('regalia'), low)
  check('a set of Regalia', got.length === 1 && got[0].length === 4 && got[0].every(t => t.endsWith('white')), got)
  await say(`damage ${name} 8 mob_attack`)
  const hit = numbers(look('hit'), low)
  check('a hit is counted', hit.length === 1 && hit[0].every((t, i) => parseInt(t) < parseInt(got[0][i])), hit)
  await say(['head', 'chest', 'legs', 'feet'].map(s => put('armor.' + s, 'air')), 2000)
  check('gone with the armor', numbers(look('gone'), low).length === 0 && rows.length <= low + 1, rows.length)
  check('all in the corner of the minimap', [...marks].join() === 'r', [...marks])
  c.close()
  console.log(failed ? `${failed} failed` : 'all passed')
  process.exit(failed ? 1 : 0)
}
main()
