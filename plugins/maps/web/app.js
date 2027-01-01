// The map page: the flat map, players and places on it, and all the controls. The 3D view is
// in view3d.js. Nothing here comes from another server.
'use strict';
{
const $ = id => document.getElementById(id);
const SIDE = 128;
const get = async (path, kind) => {
  const r = await fetch(path, { cache: 'no-cache' });
  if (!r.ok) throw new Error(path + ': ' + r.status);
  return r[kind]();
};

// ---- what blocks look like ----

const rgb = h => [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16)];
const looks = new Map(), biomes = new Map();
const biome = name => biomes.get(name) || biomes.get('plains');
const dye = (c, by) => [c[0] * by[0] / 255, c[1] * by[1] / 255, c[2] * by[2] / 255];
const mix = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

/** The daylight colour of a column: a block (`stone`, `gems:ruby|aa1122`), under so much water. */
function colorOf(block, depth, b) {
  const [name, own] = block.split('|');
  const l = looks.get(name);
  let c = l ? l.top : rgb(own || '808080');
  if (l && l.tint !== '-') c = dye(c, b[l.tint]);
  return depth ? mix(c, dye([177, 177, 177], b.w), Math.min(.95, .5 + depth * .045)) : c;
}
const words = s => s.replace(/^.*:/, '').replace(/_/g, ' ').replace(/^./, c => c.toUpperCase());

/** Unpack a file of the plugin: its header and its bytes. */
async function unpack(buffer, mark) {
  const raw = new Uint8Array(await new Response(new Blob([buffer]).stream().pipeThrough(new DecompressionStream('deflate'))).arrayBuffer());
  if (String.fromCharCode(...raw.subarray(0, 4)) !== mark) throw new Error('not a ' + mark + ' file');
  const n = new DataView(raw.buffer).getUint32(4, true);
  return [JSON.parse(new TextDecoder().decode(raw.subarray(8, 8 + n))), raw.subarray(8 + n)];
}

// ---- light ----

/** 1 by day, 0 at night. */
const daylight = t => { t %= 24000; return t < 12000 ? 1 : t < 13800 ? 1 - (t - 12000) / 1800 : t < 22200 ? 0 : (t - 22200) / 1800; };
const state = { world: 'overworld', layer: 'surface', view: 'flat', light: 'day', x: 0, y: 70, z: 0, s: 2, yaw: .6, pitch: .9, follow: null };
let settings, live = { time: 6000, players: [], news: { upto: 0 } }, places = { markers: [], areas: [] };
const world = () => settings.worlds.find(w => w.id === state.world);
/** How bright it is where nothing glows, in steps so that tiles are not coloured all the time. */
function ambient() {
  if (state.world === 'the_nether') return .8;
  if (state.world === 'the_end') return .85;
  if (state.layer === 'caves' && state.view === 'flat') return .55;
  const d = state.light === 'live' ? daylight(live.time) : state.light === 'night' ? 0 : 1;
  return Math.round(d * 12) / 12;
}

// ---- tiles of the flat map ----

class Tiles {
  constructor() { this.all = new Map(); this.queue = []; this.busy = 0; }
  key(world, layer, zoom, x, z) { return `${world}/${layer}/${zoom}/${x}_${z}.fmt`; }
  /** A tile, if it is there; asks for it otherwise. */
  want(key) {
    let t = this.all.get(key);
    if (!t) {
      t = { key, data: null, state: 'waiting', used: 0 };
      this.all.set(key, t);
      this.queue.push(t);
      if (this.all.size > 700) this.forget();
    }
    t.used = frame;
    return t;
  }
  forget() {
    const old = [...this.all.values()].filter(t => t.used < frame - 60).sort((a, b) => a.used - b.used).slice(0, 200);
    old.forEach(t => this.all.delete(t.key));
  }
  pump() {
    // The newest wishes first, and none that nobody looks at any more.
    while (this.busy < 8 && this.queue.length) {
      const t = this.queue.pop();
      if (this.all.get(t.key) !== t) continue;
      if (t.used < frame - 30 && !t.again) { this.all.delete(t.key); continue; }
      this.busy++;
      t.again = false;
      this.load(t).catch(() => { t.state = t.data ? 'here' : 'none'; }).finally(() => { this.busy--; draw(); });
    }
  }
  async load(t) {
    const r = await fetch('tiles/' + t.key, { cache: 'no-cache' });
    if (!r.ok) { t.state = 'none'; return; }
    const [head, b] = await unpack(await r.arrayBuffer(), 'FMT1');
    const n = SIDE * SIDE, p = i => b.subarray(i * n, i * n + n);
    const lo = p(0), hi = p(1), hl = p(2), hh = p(3);
    const block = new Uint16Array(n), height = new Int16Array(n);
    for (let i = 0; i < n; i++) { block[i] = lo[i] | hi[i] << 8; height[i] = (hl[i] | hh[i] << 8) - 64; }
    t.data = { blocks: head.blocks, biomes: head.biomes, block, height, depth: p(4), light: p(5), biome: p(6) };
    t.state = 'here';
    t.lit = null;
    t.version = (t.version || 0) + 1;
  }
  /** The server drew this file again. */
  changed(key) {
    const t = this.all.get(key);
    if (t && !t.again) { t.again = true; this.queue.push(t); }
  }
  /** Its picture under a light. `may`: whether there is time to colour it now. */
  picture(t, amb, zoom, may) {
    if (t.lit === amb || !may && t.canvas) return t.canvas;
    if (!may) return null;
    if (!t.canvas) { t.canvas = document.createElement('canvas'); t.canvas.width = t.canvas.height = SIDE; }
    const d = t.data, img = new ImageData(SIDE, SIDE), out = img.data, known = new Map();
    const night = [.2 + .8 * amb, .24 + .76 * amb, .38 + .62 * amb], steep = .32 / (1 << zoom);
    for (let i = 0; i < d.block.length; i++) {
      if (!d.block[i]) continue;
      const k = d.block[i] | d.biome[i] << 16 | Math.min(d.depth[i], 12) << 24;
      let c = known.get(k);
      if (!c) known.set(k, c = colorOf(d.blocks[d.block[i]], d.depth[i], biome(d.biomes[d.biome[i]])));
      const x = i % SIDE, h = d.height[i];
      // Lit from the north west; the first row and column borrow their neighbour's slope.
      const west = x ? h - d.height[i - 1] : d.height[i + 1] - h, north = i >= SIDE ? h - d.height[i - SIDE] : d.height[i + SIDE] - h;
      let v = 1 + Math.tanh((west + north) * steep) * (d.depth[i] ? .1 : .3);
      v += ((Math.imul(i, 2654435761) >>> 27) - 16) / 620;
      const glow = Math.pow(d.light[i] / 15, 1.5) * (1 - amb * .75);
      for (let n = 0; n < 3; n++) out[i * 4 + n] = c[n] * v * Math.min(1.15, night[n] + glow * [1, .82, .55][n]);
      out[i * 4 + 3] = 255;
    }
    t.canvas.getContext('2d').putImageData(img, 0, 0);
    t.lit = amb;
    return t.canvas;
  }
}
const tiles = new Tiles();

// ---- the flat map ----

const flat = $('flat'), pen = flat.getContext('2d', { alpha: false });
let frame = 0, asked = false, W = 0, H = 0, dpr = 1, solid = null;
const draw = () => { if (!asked) { asked = true; requestAnimationFrame(render); } };

function size() {
  dpr = Math.min(devicePixelRatio || 1, 2);
  W = innerWidth; H = innerHeight;
  flat.width = W * dpr; flat.height = H * dpr;
  solid?.size(W, H, dpr);
  draw();
}

function render() {
  asked = false;
  frame++;
  if (!settings) return;
  glide();
  if (state.view === 'solid' && solid) {
    if (solid.render(state, ambient(), state.light === 'live' ? live.time : state.light === 'night' ? 18000 : 6000)) draw();
  } else renderFlat();
  signs();
  tiles.pump();
  address();
}

function renderFlat() {
  const amb = ambient(), s = state.s, top = settings.zooms - 1;
  pen.setTransform(dpr, 0, 0, dpr, 0, 0);
  pen.fillStyle = '#14161a';
  pen.fillRect(0, 0, W, H);
  pen.imageSmoothingEnabled = false;
  const zoom = Math.max(0, Math.min(top, Math.ceil(-Math.log2(s * Math.min(dpr, 1.5)) - .2)));
  const until = performance.now() + 14;
  let late = false;
  // Coarser tiles stand in for those that are not here yet.
  const paint = (z, tx, tz, x0, z0, size) => {
    const t = tiles.want(tiles.key(state.world, state.layer, z, tx, tz));
    if (!t.data) {
      if (t.state === 'none') return true;
      return false;
    }
    const pic = tiles.picture(t, amb, z, performance.now() < until);
    late ||= t.lit !== amb;
    if (!pic) return false;
    pen.drawImage(pic, x0, z0, size, size);
    return true;
  };
  const wide = SIDE << zoom, px = wide * s;
  const left = state.x - W / 2 / s, up = state.z - H / 2 / s;
  const x1 = Math.floor((left + W / s) / wide), z1 = Math.floor((up + H / s) / wide);
  for (let tz = Math.floor(up / wide); tz <= z1; tz++) for (let tx = Math.floor(left / wide); tx <= x1; tx++) {
    const x0 = Math.round((tx * wide - left) * s * dpr) / dpr, y0 = Math.round((tz * wide - up) * s * dpr) / dpr;
    const x2 = Math.round(((tx + 1) * wide - left) * s * dpr) / dpr;
    if (paint(zoom, tx, tz, x0, y0, x2 - x0)) continue;
    for (let z = zoom + 1; z <= top; z++) {
      const n = z - zoom, t = tiles.all.get(tiles.key(state.world, state.layer, z, tx >> n, tz >> n));
      if (!t?.canvas) continue;
      const part = SIDE >> n;
      pen.drawImage(t.canvas, (tx - (tx >> n << n)) * part, (tz - (tz >> n << n)) * part, part, part, x0, y0, px, px);
      break;
    }
  }
  if ($('show-areas').checked) for (const a of places.areas) {
    if (a.world !== state.world) continue;
    pen.beginPath();
    // The corners are blocks: the line runs through their middles.
    a.points.forEach(([x, z]) => pen.lineTo((x + .5 - left) * s, (z + .5 - up) * s));
    pen.closePath();
    pen.fillStyle = a.color + '38'; pen.fill();
    pen.strokeStyle = a.color; pen.lineWidth = 2; pen.lineJoin = 'round'; pen.stroke();
    const mid = a.points.reduce((m, p) => [m[0] + p[0] / a.points.length, m[1] + p[1] / a.points.length], [0, 0]);
    pen.font = '600 13px "Segoe UI",Ubuntu,Arial,sans-serif'; pen.textAlign = 'center';
    pen.strokeStyle = '#000b'; pen.lineWidth = 3; pen.fillStyle = '#fff';
    pen.strokeText(a.name, (mid[0] - left) * s, (mid[1] - up) * s); pen.fillText(a.name, (mid[0] - left) * s, (mid[1] - up) * s);
  }
  if (late) draw();
}

// ---- players and places ----

const ICONS = {
  pin: 'M14 1a9 9 0 0 0-9 9c0 6 9 17 9 17s9-11 9-17a9 9 0 0 0-9-9zm0 5.5a3.5 3.5 0 1 1 0 7 3.5 3.5 0 0 1 0-7z',
  house: 'M14 3L2 14h4v12h6v-7h4v7h6V14h4z', star: 'M14 2l3.7 8.3 9 .9-6.8 6 2 8.8L14 21.3 6.1 26l2-8.8-6.8-6 9-.9z',
  flag: 'M6 2h3v2h14l-4 5.5L23 15H9v12H6z', skull: 'M14 2C7.5 2 4 6 4 12c0 4 2 6 4 7v6h12v-6c2-1 4-3 4-7 0-6-3.5-10-10-10zM9.5 10a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5zm9 0a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5z',
  portal: 'M6 2h16v25H6zm4 4v17h8V6z', waystone: 'M10 3h8l1 17h4v6H5v-6h4zm2.5 5v7h3V8z', shop: 'M4 4h20l2 8H2zM4 14h20v12H4zm3 3v6h6v-6z',
  sword: 'M25 2l-1 6-11 11-4-4L20 4zM7 15l6 6-2 2-2-2-4 5-2-2 5-4-2-2z', tower: 'M6 3h4v3h2.5V3h3v3H18V3h4v8h-2v15h-4v-6h-4v6H8V11H6z',
  mine: 'M4 6C11 1 19 3 24 9l-2 2c-2-3-4-4-7-5l1 4L6 26l-3-3L15 11 9 6z', dot: 'M14 7a7 7 0 1 1 0 14 7 7 0 0 1 0-14z',
  storm: 'M8 16a6 6 0 0 1 0-12 7 7 0 0 1 13 2 5 5 0 0 1 0 10zM13 17h6l-3 4h3l-7 7 2-5h-3z',
};
const svg = (path, color, turn) => {
  const e = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  e.setAttribute('viewBox', '0 0 28 28'); p.setAttribute('d', path); p.setAttribute('fill', color); p.setAttribute('fill-rule', 'evenodd');
  p.setAttribute('stroke', '#101210'); p.setAttribute('stroke-width', '1.5'); p.setAttribute('paint-order', 'stroke');
  if (turn !== undefined) p.style.transform = `rotate(${turn}deg)`, p.style.transformOrigin = '14px 14px';
  e.append(p);
  return e;
};
const ARROW = 'M14 25L6 5l8 4 8-4z';
const PLAYER_COLORS = ['#f2c93a', '#6fc3f7', '#f28ab2', '#9be06b', '#f79a5b', '#c3a5ff', '#ffffff', '#5fe0c5'];
const playerColor = name => PLAYER_COLORS[[...name].reduce((h, c) => h * 31 + c.charCodeAt(0) >>> 0, 7) % PLAYER_COLORS.length];

/** Signs on the map by kind and name: {el, x, y, z, world, from...}. */
const shown = new Map();

function sign(id, kind, make) {
  let s = shown.get(id);
  if (!s) {
    s = { el: document.createElement('div'), kind };
    s.el.className = 'sign ' + kind;
    make(s);
    $('signs').append(s.el);
    shown.set(id, s);
  }
  return s;
}

function setPlayers() {
  const now = performance.now(), here = new Set();
  for (const p of live.players) {
    const id = 'p/' + p.name;
    here.add(id);
    const s = sign(id, 'player', s => {
      s.el.append(svg(ARROW, playerColor(p.name), 0));
      const name = document.createElement('span');
      name.textContent = p.name;
      s.el.append(name);
      s.el.firstChild.onclick = () => follow(p.name);
    });
    // Slide from where it is drawn to where it is now; a teleport jumps.
    const jump = s.world !== p.world || Math.hypot(s.to?.[0] - p.x, s.to?.[2] - p.z) > 60 || !s.to;
    s.from = jump ? [p.x, p.y, p.z] : at(s, now);
    s.to = [p.x, p.y, p.z]; s.since = now; s.world = p.world; s.yaw = p.yaw;
    if (p.health !== undefined) {
      if (!s.bar) { const i = document.createElement('i'); s.bar = document.createElement('b'); i.append(s.bar); s.el.append(i); }
      s.bar.style.width = Math.min(100, p.health * 5) + '%';
    }
  }
  for (const [id, s] of shown) if (s.kind === 'player' && !here.has(id)) { s.el.remove(); shown.delete(id); }
  $('count').textContent = live.players.length;
  $('nobody').hidden = live.players.length > 0;
  $('players').replaceChildren(...live.players.map(p => {
    const b = row(svg(ARROW, playerColor(p.name), 0), p.name, p.world === state.world ? `${Math.round(p.x)} ${Math.round(p.z)}` : settings.worlds.find(w => w.id === p.world)?.name || '');
    b.firstChild.setAttribute('aria-pressed', state.follow === p.name);
    b.firstChild.onclick = () => follow(p.name);
    return b;
  }));
  if (state.follow && !here.has('p/' + state.follow)) state.follow = null;
}
const at = (s, now) => { const t = Math.min(1, (now - s.since) / 1050); return s.from.map((v, i) => v + (s.to[i] - v) * t); };

function row(icon, name, more) {
  const li = document.createElement('li'), b = document.createElement('button'), n = document.createElement('span'), m = document.createElement('small');
  n.textContent = name; m.textContent = more;
  b.append(icon, n, m); li.append(b);
  return li;
}

function setPlaces() {
  for (const [id, s] of shown) if (s.kind === 'place') { s.el.remove(); shown.delete(id); }
  const list = [...places.markers];
  for (const w of settings.worlds) if (w.spawn) list.push({ name: 'Spawn', world: w.id, x: w.spawn[0], y: w.spawn[1], z: w.spawn[2], icon: 'star', color: '#f2f2f2' });
  list.forEach((m, i) => {
    const s = sign('m/' + i, 'place', s => {
      s.el.append(svg(ICONS[m.icon] || ICONS.pin, m.color));
      const name = document.createElement('span');
      name.textContent = m.name;
      s.el.append(name);
      s.el.dataset.icon = m.icon;
      s.el.firstChild.onclick = () => goto(m);
    });
    s.world = m.world; s.to = s.from = [m.x + .5, m.y + 1, m.z + .5]; s.since = 0;
  });
  listPlaces(list);
  solid?.areas(places.areas);
}
let placeList = [];
function listPlaces(list = placeList) {
  placeList = list;
  const want = $('find').value.trim().toLowerCase();
  // (An area without a name has a sign in its middle that says it.)
  const hits = [...list, ...places.areas.filter(a => a.name).map(a => ({ ...a, area: true, x: Math.round(a.points.reduce((s, p) => s + p[0], 0) / a.points.length), z: Math.round(a.points.reduce((s, p) => s + p[1], 0) / a.points.length) }))]
    .filter(m => m.name.toLowerCase().includes(want)).sort((a, b) => a.name.localeCompare(b.name));
  $('markers').replaceChildren(...hits.slice(0, 200).map(m => {
    const li = row(svg(m.area ? 'M4 7l9-4 11 6-3 14-13 2z' : ICONS[m.icon] || ICONS.pin, m.color), m.name, `${m.x} ${m.z}`);
    li.firstChild.onclick = () => goto(m);
    return li;
  }));
  $('nothing').hidden = hits.length > 0;
  $('nothing').textContent = list.length ? 'No matching markers.' : 'No markers yet.';
}

function signs() {
  const now = performance.now(), players = $('show-players').checked, marks = $('show-markers').checked;
  let moving = false;
  $('signs').classList.toggle('far', state.view === 'flat' ? state.s < .4 : state.dist > 700);
  for (const s of shown.values()) {
    let on = s.world === state.world && (s.kind === 'player' ? players : marks), x, y, turn = 0;
    if (on) {
      const p = at(s, now);
      moving ||= s.kind === 'player' && now - s.since < 1050 && (s.from[0] !== s.to[0] || s.from[2] !== s.to[2]);
      if (state.view === 'solid' && solid) {
        const q = solid.project(p[0], p[1] + (s.kind === 'player' ? 2.4 : .5), p[2]);
        on = !!q;
        if (q) [x, y] = q;
        turn = state.yaw * 180 / Math.PI;
      } else {
        x = (p[0] - state.x) * state.s + W / 2; y = (p[2] - state.z) * state.s + H / 2;
      }
      on &&= x > -60 && y > -60 && x < W + 60 && y < H + 60;
    }
    s.el.hidden = !on;
    if (on) {
      s.el.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px)`;
      if (s.kind === 'player') s.el.firstChild.firstChild.style.transform = `rotate(${s.yaw + turn}deg)`;
    }
  }
  if (moving) draw();
}

// ---- moving about ----

function goto(m) {
  state.follow = null;
  if (m.world !== state.world) setWorld(m.world);
  state.x = m.x + .5; state.z = m.z + .5;
  if (m.y !== undefined) state.y = m.y;
  if (state.view === 'flat' && state.s < 1) state.s = 2;
  if (state.dist > 400) state.dist = 160;
  if (W < 700) menu(false);
  draw();
}
function follow(name) {
  state.follow = state.follow === name ? null : name;
  if (state.follow && state.view === 'flat' && state.s < 1) state.s = 3;
  setPlayers();
  draw();
}
function glide() {
  const s = state.follow && shown.get('p/' + state.follow);
  if (!s) return;
  if (s.world !== state.world) setWorld(s.world);
  const p = at(s, performance.now());
  state.x = p[0]; state.y = p[1]; state.z = p[2];
}
function zoomBy(f, px = W / 2, py = H / 2) {
  if (state.view === 'solid') state.dist = Math.max(8, Math.min(1500, state.dist / f));
  else {
    const s = Math.max(.5 / (1 << settings.zooms - 1), Math.min(32, state.s * f));
    // The block under the pointer stays there.
    if (!state.follow) { state.x += (px - W / 2) * (1 / state.s - 1 / s); state.z += (py - H / 2) * (1 / state.s - 1 / s); }
    state.s = s;
  }
  draw();
}
function pan(dx, dy) {
  state.follow = null;
  if (state.view === 'solid') {
    const f = state.dist / H * 1.1, c = Math.cos(state.yaw), n = Math.sin(state.yaw), up = dy / Math.max(.35, Math.sin(state.pitch));
    state.x -= (dx * c + up * n) * f; state.z -= (up * c - dx * n) * f;
  } else { state.x -= dx / state.s; state.z -= dy / state.s; }
  draw();
}
function turn(dx, dy) {
  state.yaw -= dx * .006;
  state.pitch = Math.max(.12, Math.min(1.55, state.pitch + dy * .005));
  draw();
}

function pointers(el) {
  const down = new Map();
  let spread = 0, angle = 0;
  const two = () => { const [a, b] = [...down.values()]; return [Math.hypot(a.x - b.x, a.y - b.y), Math.atan2(b.y - a.y, b.x - a.x), (a.x + b.x) / 2, (a.y + b.y) / 2]; };
  el.addEventListener('pointerdown', e => {
    el.setPointerCapture(e.pointerId);
    down.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (down.size === 2) [spread, angle] = two();
  });
  el.addEventListener('pointermove', e => {
    const p = down.get(e.pointerId);
    if (!p) return hover(e.clientX, e.clientY);
    const dx = e.clientX - p.x, dy = e.clientY - p.y;
    if (down.size === 2) {
      const [, , mx0, my0] = two();
      p.x = e.clientX; p.y = e.clientY;
      const [d, a, mx, my] = two();
      if (spread) zoomBy(d / spread, mx, my);
      if (state.view === 'solid') { state.yaw += Math.atan2(Math.sin(a - angle), Math.cos(a - angle)); turn(0, my - my0); } else pan(mx - mx0, my - my0);
      [spread, angle] = [d, a];
      return;
    }
    p.x = e.clientX; p.y = e.clientY;
    if (state.view === 'solid' && (e.buttons & 6 || e.ctrlKey || e.shiftKey)) turn(dx, dy); else pan(dx, dy);
  });
  const up = e => { down.delete(e.pointerId); spread = 0; if (down.size === 2) [spread, angle] = two(); };
  el.addEventListener('pointerup', up);
  el.addEventListener('pointercancel', up);
  el.addEventListener('contextmenu', e => e.preventDefault());
  el.addEventListener('dblclick', e => zoomBy(2, e.clientX, e.clientY));
  el.addEventListener('wheel', e => { e.preventDefault(); zoomBy(Math.pow(2, -Math.max(-1, Math.min(1, e.deltaY * (e.deltaMode ? 20 : 1) / 200))), e.clientX, e.clientY); }, { passive: false });
  el.addEventListener('keydown', e => {
    const step = 60, k = e.key.toLowerCase();
    if (k === 'arrowleft' || k === 'a') pan(step, 0); else if (k === 'arrowright' || k === 'd') pan(-step, 0);
    else if (k === 'arrowup' || k === 'w') pan(0, step); else if (k === 'arrowdown' || k === 's') pan(0, -step);
    else if (k === '+' || k === '=') zoomBy(1.5); else if (k === '-') zoomBy(1 / 1.5);
    else if (k === 'q') turn(-30, 0); else if (k === 'e') turn(30, 0); else return;
    e.preventDefault();
  });
}

/** How high the land is there, as far as a loaded tile tells; null otherwise. */
function ground(world, x, z) {
  for (let n = 0; n < settings.zooms; n++) {
    const wide = SIDE << n, d = tiles.all.get(tiles.key(world, 'surface', n, Math.floor(x / wide), Math.floor(z / wide)))?.data;
    const i = ((z >> n) & 127) * SIDE + ((x >> n) & 127);
    if (d?.block[i]) return d.height[i];
  }
  return null;
}

/** What is under the pointer: the block, how high, and the biome. */
function hover(px, py) {
  if (state.view !== 'flat' || !settings) return;
  const x = Math.floor((px - W / 2) / state.s + state.x), z = Math.floor((py - H / 2) / state.s + state.z);
  if (document.activeElement !== $('where')) $('where').value = `${x} ${z}`;
  let text = '';
  for (let n = 0; n < settings.zooms; n++) {
    const wide = SIDE << n, t = tiles.all.get(tiles.key(state.world, state.layer, n, Math.floor(x / wide), Math.floor(z / wide)));
    if (!t?.data) continue;
    const d = t.data, i = ((z >> n) & 127) * SIDE + ((x >> n) & 127);
    if (d.block[i]) {
      const water = d.depth[i] ? `, water depth ${d.depth[i]}` : '';
      text = `${words(d.blocks[d.block[i]].split('|')[0])}, Y ${d.height[i]}${water}, ${words(d.biomes[d.biome[i]])}`;
    }
    break;
  }
  $('what').textContent = text;
}

// ---- the controls ----

function press(group, v) { for (const b of $(group).children) b.setAttribute('aria-pressed', b.dataset.v === v); }
function setWorld(id) {
  if (!settings.worlds.some(w => w.id === id)) return;
  state.world = id;
  if (!world().layers.includes(state.layer)) state.layer = 'surface';
  controls();
}
function controls() {
  press('worlds', state.world); press('dims', state.view); press('layers', state.layer); press('lights', state.light);
  $('worlds').hidden = settings.worlds.length < 2;
  $('layers').hidden = world().layers.length < 2 || state.view === 'solid';
  $('lights').hidden = state.world !== 'overworld' || state.layer === 'caves' && state.view === 'flat';
  $('dims').hidden = !settings.three_d;
  $('home').hidden = !world().spawn;
  flat.hidden = state.view === 'solid'; $('solid').hidden = !flat.hidden;
  if (state.view === 'solid') $('what').textContent = '';
  draw();
}
function menu(open) { $('side').classList.toggle('open', open); $('menu').setAttribute('aria-expanded', open); }

async function setView(v) {
  if (v === 'solid' && !solid) {
    try { solid = new View3D($('solid'), { unpack, tiles, draw, colorOf, biome, ground, get frame() { return frame; } }); }
    catch (e) { return note('3D view requires WebGL 2, which is not available in this browser.', 5000); }
    solid.size(W, H, dpr);
    solid.areas(places.areas);
  }
  if (v === 'solid' && state.view === 'flat') state.dist = Math.max(40, Math.min(900, H / state.s * .8));
  if (v === 'flat' && state.view === 'solid') state.s = Math.max(.25, Math.min(16, H / state.dist * .8));
  state.view = v;
  controls();
}

// ---- the address: a link shows the same place ----

let addressAt = 0;
function address() {
  // Every so often, also while things keep moving.
  addressAt ||= setTimeout(() => {
    addressAt = 0;
    const n = v => Math.round(v * 100) / 100;
    const parts = [state.world, state.layer, state.view, state.light, Math.floor(state.x), Math.floor(state.y), Math.floor(state.z), n(state.view === 'solid' ? state.dist : state.s)];
    if (state.view === 'solid') parts.push(n(state.yaw % (Math.PI * 2)), n(state.pitch));
    history.replaceState(null, '', '#' + parts.join('/'));
    if (document.activeElement !== $('where')) $('where').value = `${Math.floor(state.x)} ${Math.floor(state.z)}`;
  }, 250);
}
async function fromAddress() {
  const [w, layer, view, light, x, y, z, s, yaw, pitch] = location.hash.slice(1).split('/');
  const num = (v, or) => Number.isFinite(parseFloat(v)) ? parseFloat(v) : or;
  if (!settings.worlds.some(o => o.id === w)) return false;
  state.world = w;
  state.layer = world().layers.includes(layer) ? layer : 'surface';
  state.light = ['live', 'day', 'night'].includes(light) ? light : 'day';
  Object.assign(state, { x: num(x, 0) + .5, y: num(y, 70), z: num(z, 0) + .5, yaw: num(yaw, .6), pitch: Math.max(.12, Math.min(1.55, num(pitch, .9))) });
  if (view === 'solid' && settings.three_d) { await setView('solid'); state.dist = Math.max(8, Math.min(1500, num(s, 160))); }
  else state.s = Math.max(.5 / (1 << settings.zooms - 1), Math.min(32, num(s, 2)));
  return true;
}

let noteAt = 0;
function note(text, ms) { $('note').textContent = text; $('note').hidden = !text; clearTimeout(noteAt); if (ms) noteAt = setTimeout(() => { $('note').hidden = true; }, ms); }

// ---- news from the server ----

let failed = 0;
async function poll() {
  try {
    const before = live;
    live = await get('live.json', 'json');
    if (failed > 2) note('');
    failed = 0;
    if (before.news.upto && live.news.upto !== before.news.upto) {
      // Files that were drawn again; after a long sleep, or a restart, all of them.
      const all = live.news.from > before.news.upto || live.news.upto < before.news.upto;
      for (const key of all ? [...tiles.all.keys()] : new Set(live.news.files)) { tiles.changed(key); }
      if (all) solid?.stale(); else live.news.files.forEach(f => solid?.changed(f));
      // What was not there may be now.
      if (all) for (const [k, t] of tiles.all) if (t.state === 'none') tiles.all.delete(k);
      draw();
    }
    if (live.markers !== before.markers) { places = await get('markers.json', 'json'); setPlaces(); draw(); }
    setPlayers();
    if (live.players.length || state.light === 'live') draw();
    const t = (live.time + 6000) % 24000;
    $('clock').textContent = `${String(Math.floor(t / 1000)).padStart(2, '0')}:${String(Math.floor(t % 1000 * .06)).padStart(2, '0')}${live.weather === 'clear' ? '' : ', ' + live.weather}`;
  } catch (e) {
    if (++failed === 3) note('Connection lost. Reconnecting...');
  }
  setTimeout(poll, document.hidden ? 5000 : failed ? 3000 : 1000);
}

async function start() {
  const [s, blocks, bio] = await Promise.all([get('settings.json', 'json'), get('blocks.txt', 'text'), get('biomes.txt', 'text')]);
  for (const l of blocks.trim().split('\n')) { const [name, top, , tint] = l.split(' '); looks.set(name, { top: rgb(top), tint: tint[0] }); }
  for (const l of bio.trim().split('\n')) { const [name, g, f, d, w] = l.split(' '); biomes.set(name, { g: rgb(g), f: rgb(f), d: rgb(d), w: rgb(w) }); }
  settings = s;
  state.dist = 160;
  document.title = $('title').textContent = s.title;
  $('worlds').replaceChildren(...s.worlds.map(w => { const b = document.createElement('button'); b.dataset.v = w.id; b.textContent = w.name; return b; }));
  if (!s.worlds.length) return note('No worlds are configured for rendering in config.toml.');
  state.world = s.worlds[0].id;
  if (world().spawn) [state.x, state.y, state.z] = world().spawn;
  $('who').hidden = !s.players;
  $('show-players').parentElement.hidden = !s.players;
  await fromAddress();
  size();
  controls();
  setPlaces();
  poll();
}

pointers(flat); pointers($('solid'));
addEventListener('resize', size);
addEventListener('hashchange', async () => { if (await fromAddress()) controls(); });
$('worlds').onclick = e => {
  const id = e.target.dataset.v;
  if (!id || id === state.world) return;
  // The Nether is eight times smaller: look at the matching place.
  const f = id === 'the_nether' && state.world === 'overworld' ? 1 / 8 : id === 'overworld' && state.world === 'the_nether' ? 8 : 0;
  state.follow = null;
  setWorld(id);
  if (f) { state.x *= f; state.z *= f; } else if (world().spawn) [state.x, state.y, state.z] = world().spawn; else state.x = state.z = 0;
};
$('dims').onclick = e => { if (e.target.dataset.v && e.target.dataset.v !== state.view) setView(e.target.dataset.v); };
$('layers').onclick = e => { if (e.target.dataset.v) { state.layer = e.target.dataset.v; controls(); } };
$('lights').onclick = e => { if (e.target.dataset.v) { state.light = e.target.dataset.v; controls(); } };
$('menu').onclick = () => menu(!$('side').classList.contains('open'));
$('in').onclick = () => zoomBy(1.6); $('out').onclick = () => zoomBy(1 / 1.6);
$('home').onclick = () => { state.follow = null; [state.x, state.y, state.z] = world().spawn; draw(); };
for (const id of ['show-players', 'show-markers', 'show-areas']) $(id).onchange = () => { solid?.areas($('show-areas').checked ? places.areas : []); draw(); };
$('find').oninput = () => listPlaces();
$('where').onfocus = e => e.target.select();
$('go').onsubmit = e => {
  e.preventDefault();
  const n = $('where').value.match(/-?\d+(\.\d+)?/g)?.map(Number) || [];
  if (n.length < 2) return note('Enter X and Z coordinates (e.g. 100 -200).', 2500);
  $('where').blur();
  goto(n.length > 2 ? { world: state.world, x: n[0], y: n[1], z: n[2] } : { world: state.world, x: n[0], z: n[1] });
};
if (innerWidth > 1000) menu(true);
start().catch(e => note('Failed to load map: ' + e.message));
}
