// The 3D view: blocks near the point looked at from the 3D tiles, the land beyond from the
// flat ones, drawn with WebGL 2 and nothing else. Blocks have plain colours; the grain on them
// is made up in the shader.
'use strict';
{
const VERTEX = `#version 300 es
layout(location=0) in ivec4 place;   // x, y, z in sixteenths of a block from the tile's corner; side
layout(location=1) in vec4 color;
layout(location=2) in uvec4 more;    // light, corner shade, u, v
uniform mat4 view; uniform vec3 origin; uniform float unit;
out vec3 at; out vec3 tint; out vec2 light; out float shade; flat out int side; out vec2 uv;
void main() {
  at = vec3(place.xyz) * vec3(unit, .0625, unit) + origin;
  tint = color.rgb; side = place.w;
  light = vec2(more.x >> 4u, more.x & 15u) / 15.; shade = float(more.y) / 3.; uv = vec2(more.zw);
  gl_Position = view * vec4(at, 1.);
}`;
const FRAGMENT = `#version 300 es
precision highp float; precision highp sampler2D;
in vec3 at; in vec3 tint; in vec2 light; in float shade; flat in int side; in vec2 uv;
uniform float day; uniform float base; uniform float alpha; uniform vec3 sky; uniform vec3 eye; uniform vec2 fog; uniform bool far; uniform vec2 fence;
uniform sampler2D near; uniform vec2 nearAt;
out vec4 result;
float hash(vec3 p) { p = fract(p * vec3(.1031, .1030, .0973)); p += dot(p, p.yzx + 33.33); return fract((p.x + p.y) * p.z); }
void main() {
  if (far) {
    // Where the near blocks stand the far land is left out.
    ivec2 t = ivec2(floor(at.xz / 32.) - nearAt);
    if (t.x >= 0 && t.y >= 0 && t.x < 64 && t.y < 64 && texelFetch(near, t, 0).r > .5) discard;
  }
  float grain = 1.;
  float away = distance(at, eye);
  if (side == 6) {
    // A plant: blades of uneven height, thinner at the top.
    vec2 c = floor(uv / 16. * 16.);
    float high = 5. + 11. * hash(vec3(c.x, floor(at.xz)));
    if (c.y > high || hash(vec3(c.x * 3., floor(at.xz) + 7.)) < .35) discard;
    grain = .75 + .4 * c.y / 16.;
  } else if (!far && away < 160.) {
    vec3 n = side < 2 ? vec3(0, 1, 0) : side < 4 ? vec3(0, 0, 1) : vec3(1, 0, 0);
    vec3 cell = floor((at - n * .01) * 16.);
    grain = mix(.88 + .22 * hash(mod(cell, 512.)), 1., smoothstep(60., 160., away));
  }
  float dir = side == 1 ? 1. : side == 0 ? .5 : side < 4 ? .82 : side < 6 ? .66 : .95;
  vec3 open = mix(vec3(.24, .29, .46), vec3(1.), day) * max(light.x * light.x, base);
  vec3 glow = vec3(1., .83, .56) * pow(light.y, 1.6);
  vec3 lit = min(open + glow * (1. - .6 * day * light.x), vec3(1.1));
  vec3 c = tint * grain * dir * (.55 + .45 * shade) * max(lit, vec3(.05));
  result = vec4(mix(c, sky, smoothstep(fog.x, fog.y, away)), alpha * (1. - smoothstep(fence.x, fence.y, at.y)));
}`;

const NEAR_MOST = 9;   // 3D tiles each way from the middle
const mul = (a, b) => { const o = new Float32Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) o[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k]; return o; };

/** The corners of each side of a box, counter-clockwise from outside: which of (x0,y0,z0,x1,y1,z1). */
const SIDES = [
  [[0, 1, 5], [0, 1, 2], [3, 1, 2], [3, 1, 5]], [[0, 4, 2], [0, 4, 5], [3, 4, 5], [3, 4, 2]],
  [[3, 1, 2], [0, 1, 2], [0, 4, 2], [3, 4, 2]], [[0, 1, 5], [3, 1, 5], [3, 4, 5], [0, 4, 5]],
  [[0, 1, 2], [0, 1, 5], [0, 4, 5], [0, 4, 2]], [[3, 1, 5], [3, 1, 2], [3, 4, 2], [3, 4, 5]],
];
const STEPS = [[0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]];

/** Vertices as they come: 16 bytes each. */
class Mesh {
  constructor(n = 4096) { this.grow(n); this.n = 0; }
  grow(n) {
    const old = this.bytes;
    this.bytes = new Uint8Array(n * 16); this.short = new Int16Array(this.bytes.buffer);
    if (old) this.bytes.set(old);
  }
  put(x, y, z, side, c, light, shade, u, v) {
    if ((this.n + 1) * 16 > this.bytes.length) this.grow(this.bytes.length / 8);
    const s = this.n * 8, b = this.n * 16;
    this.short[s] = x; this.short[s + 1] = y; this.short[s + 2] = z; this.short[s + 3] = side;
    this.bytes[b + 8] = c[0]; this.bytes[b + 9] = c[1]; this.bytes[b + 10] = c[2]; this.bytes[b + 11] = 255;
    this.bytes[b + 12] = light; this.bytes[b + 13] = shade; this.bytes[b + 14] = u; this.bytes[b + 15] = v;
    this.n++;
  }
}

const rgb = h => [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16)];

/** The blocks of a 3D tile as triangles: [solid, see-through]. */
function build(head, b) {
  const looks = head.p.map(t => {
    const [shape, top, side] = t.split(';');
    return { kind: shape[0], boxes: shape[0] === 'b' ? shape.slice(1).split('/').map(s => s.split(',').map(Number)) : [[0, 0, 0, 16, 16, 16]], top: rgb(top), side: rgb(side) };
  });
  const n = b.length / 7, solid = new Mesh(n * 8 + 64), clear = new Mesh(256);
  const key = (x, y, z) => (y + 64) * 1156 + (z + 1) * 34 + x + 1;
  const full = new Set(), place = new Uint32Array(n);
  for (let i = 0; i < n; i++) {
    place[i] = b[i] | b[n + i] << 8 | b[2 * n + i] << 16 | b[3 * n + i] << 24;
    if (looks[b[4 * n + i] | b[5 * n + i] << 8].kind === 'c') full.add(key(place[i] & 31, (place[i] >> 10 & 511) - 64, place[i] >> 5 & 31));
  }
  for (let i = 0; i < n; i++) {
    const p = place[i], x = p & 31, z = p >> 5 & 31, y = (p >> 10 & 511) - 64, open = p >> 19, look = looks[b[4 * n + i] | b[5 * n + i] << 8], light = b[6 * n + i];
    const X = x * 16, Y = y * 16, Z = z * 16;
    if (look.kind === 'x') {
      for (const [ax, az, bx, bz] of [[2, 2, 14, 14], [14, 2, 2, 14]]) {
        // Both ways round, so it shows from either side.
        for (const [px, pz, qx, qz] of [[ax, az, bx, bz], [bx, bz, ax, az]]) {
          solid.put(X + px, Y, Z + pz, 6, look.top, light, 3, 0, 0); solid.put(X + qx, Y, Z + qz, 6, look.top, light, 3, 16, 0);
          solid.put(X + qx, Y + 16, Z + qz, 6, look.top, light, 3, 16, 16); solid.put(X + px, Y + 16, Z + pz, 6, look.top, light, 3, 0, 16);
        }
      }
      continue;
    }
    const out = look.kind === 'w' || look.kind === 'g' ? clear : solid;
    for (const box of look.boxes) {
      const high = look.kind === 'w' && open & 2 ? [0, 0, 0, 16, 14, 16] : box;
      for (let s = 0; s < 6; s++) {
        // A side on the edge of the block shows only where nothing stands against it.
        const edge = [high[1] === 0, high[4] === 16, high[2] === 0, high[5] === 16, high[0] === 0, high[3] === 16][s];
        if (edge && !(open >> s & 1)) continue;
        if (look.kind === 'w' && s !== 1 && !(open >> s & 1)) continue;
        const c = s === 1 ? look.top : s === 0 ? look.side : look.side, [sx, sy, sz] = STEPS[s];
        const corners = SIDES[s].map(([a, e, d]) => {
          const cx = high[a], cy = high[e], cz = high[d];
          let shade = 3;
          if (look.kind === 'c') {
            // Corners darken where blocks meet: look at the three beside it, one step out.
            const ox = sx ? 0 : cx ? 1 : -1, oy = sy ? 0 : cy ? 1 : -1, oz = sz ? 0 : cz ? 1 : -1;
            const at = (dx, dy, dz) => full.has(key(x + sx + dx, y + sy + dy, z + sz + dz)) ? 1 : 0;
            const [one, two] = sx ? [at(0, oy, 0), at(0, 0, oz)] : sy ? [at(ox, 0, 0), at(0, 0, oz)] : [at(ox, 0, 0), at(0, oy, 0)];
            shade = one && two ? 0 : 3 - one - two - at(ox, oy, oz);
          }
          return [X + cx, Y + cy, Z + cz, shade];
        });
        // Split the quad so that the darker corners share the seam.
        const flip = corners[0][3] + corners[2][3] < corners[1][3] + corners[3][3] ? 1 : 0;
        for (let k = 0; k < 4; k++) { const v = corners[(k + flip) % 4]; out.put(v[0], v[1], v[2], s, c, light, v[3], 0, 0); }
      }
    }
  }
  return [solid, clear];
}

/** Far land from a flat tile: flat steps with walls between them. Two cells of the tile each way make one step. */
function buildFar(d, o, zoom) {
  const N = 64, m = new Mesh(N * N * 10), h = new Int16Array(N * N), color = new Array(N * N), light = new Uint8Array(N * N);
  const known = new Map();
  for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
    const i = z * 2 * 128 + x * 2, j = z * N + x;
    if (!d.block[i]) { h[j] = -999; continue; }
    const k = d.block[i] | d.biome[i] << 16 | Math.min(12, d.depth[i]) << 24;
    if (!known.has(k)) known.set(k, o.colorOf(d.blocks[d.block[i]], d.depth[i], o.biome(d.biomes[d.biome[i]])));
    h[j] = d.height[i] + 1; color[j] = known.get(k); light[j] = 0xf0 | d.light[i];
  }
  const wall = (j, k, side, a, b2) => {
    const low = k === null || h[k] === -999 ? h[j] - 8 : h[k];
    if (low >= h[j]) return;
    const c = color[j].map(v => v * .85);
    m.put(a[0], low * 16, a[1], side, c, light[j], 3, 0, 0); m.put(b2[0], low * 16, b2[1], side, c, light[j], 3, 0, 0);
    m.put(b2[0], h[j] * 16, b2[1], side, c, light[j], 3, 0, 0); m.put(a[0], h[j] * 16, a[1], side, c, light[j], 3, 0, 0);
  };
  for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
    const j = z * N + x;
    if (h[j] === -999) continue;
    // `unit` in the shader makes sixteenths of these: 16 is one step.
    const x0 = x * 16, x1 = x0 + 16, z0 = z * 16, z1 = z0 + 16, y = h[j] * 16;
    m.put(x0, y, z0, 1, color[j], light[j], 3, 0, 0); m.put(x0, y, z1, 1, color[j], light[j], 3, 0, 0);
    m.put(x1, y, z1, 1, color[j], light[j], 3, 0, 0); m.put(x1, y, z0, 1, color[j], light[j], 3, 0, 0);
    wall(j, z ? j - N : null, 2, [x1, z0], [x0, z0]); wall(j, z < N - 1 ? j + N : null, 3, [x0, z1], [x1, z1]);
    wall(j, x ? j - 1 : null, 4, [x0, z0], [x0, z1]); wall(j, x < N - 1 ? j + 1 : null, 5, [x1, z1], [x1, z0]);
  }
  return m;
}

window.View3D = class {
  constructor(canvas, o) {
    this.o = o;
    const gl = this.gl = canvas.getContext('webgl2', { antialias: true, alpha: false, powerPreference: 'high-performance' });
    if (!gl) throw new Error('no WebGL 2');
    this.canvas = canvas;
    const p = this.p = gl.createProgram();
    for (const [kind, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
      const s = gl.createShader(kind);
      gl.shaderSource(s, text); gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
      gl.attachShader(p, s);
    }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
    this.u = Object.fromEntries(['view', 'origin', 'unit', 'day', 'base', 'alpha', 'sky', 'eye', 'fog', 'far', 'near', 'nearAt', 'fence'].map(n => [n, gl.getUniformLocation(p, n)]));
    this.quads = gl.createBuffer(); this.quadCount = 0;
    this.mask = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.mask);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    this.near = new Map(); this.farther = new Map(); this.busy = 0; this.ready = []; this.fences = [];
    canvas.addEventListener('webglcontextlost', () => location.reload());
  }

  size(w, h, dpr) { this.w = w; this.h = h; this.canvas.width = w * dpr; this.canvas.height = h * dpr; }

  upload(mesh, old) {
    const gl = this.gl;
    if (old) { gl.deleteVertexArray(old.vao); gl.deleteBuffer(old.buf); }
    if (!mesh || !mesh.n) return null;
    const need = mesh.n / 4;
    if (need > this.quadCount) {
      this.quadCount = Math.max(need, this.quadCount * 2, 1 << 15);
      const ix = new Uint32Array(this.quadCount * 6);
      for (let i = 0; i < this.quadCount; i++) ix.set([i * 4, i * 4 + 1, i * 4 + 2, i * 4, i * 4 + 2, i * 4 + 3], i * 6);
      gl.bindVertexArray(null);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.quads);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, ix, gl.STATIC_DRAW);
    }
    const vao = gl.createVertexArray(), buf = gl.createBuffer();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, mesh.bytes.subarray(0, mesh.n * 16), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribIPointer(0, 4, gl.SHORT, 16, 0);
    gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 4, gl.UNSIGNED_BYTE, true, 16, 8);
    gl.enableVertexAttribArray(2); gl.vertexAttribIPointer(2, 4, gl.UNSIGNED_BYTE, 16, 12);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.quads);
    gl.bindVertexArray(null);
    return { vao, buf, count: need * 6 };
  }

  drop(t) { this.upload(null, t.solid); this.upload(null, t.clear); }

  /** The server drew this file again. */
  changed(file) { const t = this.near.get(file); if (t && !t.loading) t.old = true; }
  stale() { for (const t of this.near.values()) t.old = true; }

  async load(t) {
    t.loading = true; t.old = false; this.busy++;
    try {
      const r = await fetch('tiles/' + t.file, { cache: 'no-cache' });
      if (r.ok) { const [head, body] = await this.o.unpack(await r.arrayBuffer(), 'FMV1'); this.ready.push([t, head, body]); } else t.none = true;
    } catch (e) { t.none = true; }
    t.loading = false; this.busy--; this.o.draw();
  }

  areas(list) {
    this.fences.forEach(f => this.upload(null, f.mesh));
    const rgbOf = c => rgb(c.slice(1));
    this.fences = list.map(a => {
      const x0 = Math.min(...a.points.map(p => p[0])), z0 = Math.min(...a.points.map(p => p[1])), m = new Mesh(64);
      // Sixteenths fill a short at 2048 blocks: big areas are drawn in bigger units.
      const wide = Math.max(...a.points.map(p => Math.max(p[0] - x0, p[1] - z0))), unit = Math.max(1 / 16, wide / 32000);
      a.points.forEach((p, i) => {
        const q = a.points[(i + 1) % a.points.length], P = [(p[0] - x0) / unit, (p[1] - z0) / unit], Q = [(q[0] - x0) / unit, (q[1] - z0) / unit];
        for (const [s, e] of [[P, Q], [Q, P]]) for (const [v, y] of [[s, -64], [e, -64], [e, 320], [s, 320]]) m.put(v[0], y * 16, v[1], 1, rgbOf(a.color), 0xff, 3, 0, 0);
      });
      return { world: a.world, points: a.points, x: x0 + .5, z: z0 + .5, unit, mesh: this.upload(m) };
    });
    this.o.draw();
  }

  /** Draw; true when there is more to do in the next frame. */
  render(s, amb, time) {
    const gl = this.gl, o = this.o;
    let more = false;
    // ---- which tiles ----
    const reach = Math.max(3, Math.min(NEAR_MOST, Math.ceil(s.dist / 32) + 3)), cx = Math.floor(s.x / 32), cz = Math.floor(s.z / 32);
    const want = [];
    for (let z = -reach; z <= reach; z++) for (let x = -reach; x <= reach; x++) if (x * x + z * z <= (reach + .5) ** 2) want.push([x * x + z * z, cx + x, cz + z]);
    want.sort((a, b) => a[0] - b[0]);
    for (const [, x, z] of want) {
      const file = `${s.world}/3d/${x}_${z}.fmt`;
      let t = this.near.get(file);
      if (!t) this.near.set(file, t = { file, x, z, world: s.world, old: true });
      t.used = o.frame;
      if (t.old && !t.loading && this.busy < 6) this.load(t);
    }
    const until = performance.now() + 10;
    while (this.ready.length && performance.now() < until) {
      const [t, head, body] = this.ready.shift();
      if (this.near.get(t.file) !== t) continue;
      const [a, b] = build(head, body);
      t.solid = this.upload(a, t.solid); t.clear = this.upload(b, t.clear); t.here = true; t.none = false;
    }
    more ||= this.ready.length > 0;
    if (this.near.size > 700) for (const [k, t] of this.near) if (t.used < o.frame - 30 && !t.loading) { this.drop(t); this.near.delete(k); }
    // Far land: 512 blocks to a tile near by, 1024 beyond.
    const far = [], seen = 1400 + s.dist, zoom = Math.min(2, 5);
    const wide = 128 << zoom, r = Math.ceil(seen / wide), fx = Math.floor(s.x / wide), fz = Math.floor(s.z / wide);
    for (let z = -r; z <= r; z++) for (let x = -r; x <= r; x++) {
      if (Math.hypot(x, z) > r + .5) continue;
      const t = o.tiles.want(o.tiles.key(s.world, 'surface', zoom, fx + x, fz + z));
      if (!t.data) continue;
      let f = this.farther.get(t.key);
      if (!f || f.version !== t.version) {
        if (performance.now() > until) { more = true; if (!f) continue; }
        else { const m = buildFar(t.data, o, zoom); f = { solid: this.upload(m, f?.solid), version: t.version, x: (fx + x) * wide, z: (fz + z) * wide, unit: wide / 64 / 16 }; this.farther.set(t.key, f); }
      }
      f.used = o.frame;
      far.push(f);
    }
    if (this.farther.size > 150) for (const [k, f] of this.farther) if (f.used < o.frame - 30) { this.upload(null, f.solid); this.farther.delete(k); }
    const near = want.map(([, x, z]) => this.near.get(`${s.world}/3d/${x}_${z}.fmt`)).filter(t => t.here);

    // ---- the camera ----
    const cp = Math.cos(s.pitch), sp = Math.sin(s.pitch), cy = Math.cos(s.yaw), sy = Math.sin(s.yaw);
    const eye = [s.x + s.dist * cp * sy, s.y + s.dist * sp, s.z + s.dist * cp * cy];
    // Around the middle of the scene, so that numbers stay small far from the world's middle.
    const mid = [Math.floor(s.x), 0, Math.floor(s.z)], e = eye.map((v, i) => v - mid[i]);
    const right = [cy, 0, -sy], back = [cp * sy, sp, cp * cy], up = [-sp * sy, cp, -sp * cy];
    const dot = v => v[0] * e[0] + v[1] * e[1] + v[2] * e[2];
    const look = new Float32Array([right[0], up[0], back[0], 0, right[1], up[1], back[1], 0, right[2], up[2], back[2], 0, -dot(right), -dot(up), -dot(back), 1]);
    const f = 1 / Math.tan(.5), n0 = Math.max(.5, s.dist / 60), n1 = seen + s.dist + 800;
    const lens = new Float32Array([f * this.h / this.w, 0, 0, 0, 0, f, 0, 0, 0, 0, (n1 + n0) / (n0 - n1), -1, 0, 0, 2 * n1 * n0 / (n0 - n1), 0]);
    this.view = mul(lens, look); this.mid = mid;

    // ---- the picture ----
    const day = s.world === 'overworld' ? amb : 1;
    const skies = { the_nether: [.2, .06, .05], the_end: [.09, .07, .12] };
    const mixed = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
    const sky = skies[s.world] || (day > .05 && day < .95 ? mixed([.82, .5, .34], mixed([.03, .04, .09], [.6, .76, .95], day), Math.abs(day - .5) * 2) : day > .5 ? [.6, .76, .95] : [.03, .04, .09]);
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clearColor(...sky, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST); gl.enable(gl.CULL_FACE); gl.disable(gl.BLEND); gl.depthMask(true);
    gl.useProgram(this.p);
    const u = this.u;
    gl.uniformMatrix4fv(u.view, false, this.view); gl.uniform1f(u.day, day);
    gl.uniform1f(u.base, s.world === 'overworld' ? .06 : s.world === 'the_nether' ? .5 : .7);
    gl.uniform3f(u.sky, ...sky); gl.uniform3f(u.eye, ...e); gl.uniform2f(u.fog, seen * .55, seen * 1.02 + s.dist * .4); gl.uniform1f(u.alpha, 1);
    const bits = new Uint8Array(64 * 64), mx = cx - 32, mz = cz - 32;
    near.forEach(t => { bits[(t.z - mz) * 64 + t.x - mx] = 255; });
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, this.mask);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, 64, 64, 0, gl.RED, gl.UNSIGNED_BYTE, bits);
    gl.uniform1i(u.near, 0); gl.uniform2f(u.nearAt, mx - mid[0] / 32, mz - mid[2] / 32);
    const show = (m, x, z, unit) => { if (!m) return; gl.uniform3f(u.origin, x - mid[0], 0, z - mid[2]); gl.uniform1f(u.unit, unit); gl.bindVertexArray(m.vao); gl.drawElements(gl.TRIANGLES, m.count, gl.UNSIGNED_INT, 0); };
    gl.uniform1i(u.far, 0); gl.uniform2f(u.fence, 9000, 9001);
    near.forEach(t => show(t.solid, t.x * 32, t.z * 32, 1 / 16));
    gl.uniform1i(u.far, 1);
    far.forEach(t => show(t.solid, t.x, t.z, t.unit));
    gl.uniform1i(u.far, 0);
    gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false);
    gl.uniform1f(u.alpha, .74);
    for (let i = near.length - 1; i >= 0; i--) show(near[i].clear, near[i].x * 32, near[i].z * 32, 1 / 16);
    // Fences of areas stand a little higher than the land at their corners and fade out above.
    gl.uniform1f(u.alpha, .32);
    this.fences.filter(a => a.world === s.world).forEach(a => {
      const high = a.points.map(p => o.ground(s.world, p[0], p[1])).filter(h => h !== null), top = high.length ? Math.max(...high) : s.y;
      gl.uniform2f(u.fence, top + 1, top + 12);
      show(a.mesh, a.x, a.z, a.unit);
    });
    gl.depthMask(true); gl.bindVertexArray(null);
    return more;
  }

  /** Where a place is on the screen; null behind the camera. */
  project(x, y, z) {
    if (!this.view) return null;
    const v = this.view, a = x - this.mid[0], b = y - this.mid[1], c = z - this.mid[2];
    const w = v[3] * a + v[7] * b + v[11] * c + v[15];
    if (w <= .1) return null;
    return [((v[0] * a + v[4] * b + v[8] * c + v[12]) / w + 1) / 2 * this.w, (1 - (v[1] * a + v[5] * b + v[9] * c + v[13]) / w) / 2 * this.h];
  }
};
}
