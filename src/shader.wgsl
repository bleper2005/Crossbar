// Everything on screen. Colours are premultiplied. The menu works in a space that is 720 units high.
struct G {
  view: vec4f,   // width in units, 720, seconds, ribbon strength
  low: vec4f,    // colour at the bottom left
  high: vec4f,   // colour at the top
  tint: vec4f,   // ribbon colour, w = sparkle strength
  mode: vec4f,   // which dashboard, seconds, how open the page is (0-1), place in the row of tabs
  xs: vec4f, xs2: vec4f, // left edges of the four blades; right end cap, left end cap
};
@group(0) @binding(0) var<uniform> g: G;

// ---- background ----
struct BgOut { @builtin(position) p: vec4f, @location(0) uv: vec2f };
@vertex fn bg_vs(@builtin(vertex_index) i: u32) -> BgOut {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return BgOut(vec4f(p * 2.0 - 1.0, 0.0, 1.0), vec2f(p.x, 1.0 - p.y));
}
fn dither(p: vec2f) -> f32 { return (fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715)))) - 0.5) / 255.0; }
@fragment fn bg_fs(i: BgOut) -> @location(0) vec4f {
  let p = vec2f(i.uv.x * g.view.x, i.uv.y * 720.0); var c: vec3f;
  switch i32(g.mode.x + 0.5) {
    case 1 { c = blades(p); }
    case 2 { c = nxe(p); }
    case 3 { c = kinect(p); }
    case 4 { c = metro_dark(p); }
    case 5 { c = metro_light(p); }
    case 6 { c = freestyle(p); }
    case 7 { c = aurora(p); }
    case 8 { c = xexmenu(p); }
    case 20 { c = boot_green(p); }
    case 21 { c = boot_white(p); }
    default { let k = smoothstep(0.0, 1.15, i.uv.y * 0.95 + (1.0 - i.uv.x) * 0.22); c = mix(g.high.rgb, g.low.rgb, k * k * 0.85 + k * 0.15); }
  }
  return vec4f(c + dither(i.p.xy), 1.0);
}
fn rgb(r: f32, gg: f32, b: f32) -> vec3f { return vec3f(r, gg, b) / 255.0; }
fn at(y: f32, a: f32, b: f32) -> f32 { return clamp((y - a) / (b - a), 0.0, 1.0); }

// ---- 2005: blades. Every blade covers everything to its right; its edge bends the other way on the right side ----
fn hue(i: i32, k: i32) -> vec3f { // k: 0 dark, 1 middle, 2 light
  var a = array<vec3f, 12>(rgb(196., 92., 20.), rgb(246., 158., 34.), rgb(255., 218., 74.), rgb(24., 132., 22.), rgb(62., 214., 34.), rgb(118., 255., 84.),
    rgb(12., 66., 168.), rgb(30., 128., 236.), rgb(74., 184., 255.), rgb(74., 26., 150.), rgb(138., 62., 232.), rgb(178., 120., 255.));
  return a[clamp(i, 0, 3) * 3 + k];
}
fn blade_x(i: i32) -> f32 { if (i < 0) { return g.xs2.y; } if (i > 3) { return g.xs2.x; } return g.xs[i]; }
fn side(x: f32) -> f32 { return clamp((x - 200.0) / (g.view.x - 400.0), 0.0, 1.0); }
fn edge(y: f32, x: f32) -> f32 { let v = (y - 360.0) / 360.0; return x + mix(23.0, -20.0, side(x)) * (1.0 - v * v); }
fn liquid(p: vec2f, i: i32) -> vec3f {
  let t = g.mode.y; let q = (p - vec2f(g.view.x * 0.5, 318.0)) / vec2f(540.0, 330.0); let r = length(q); let a = atan2(q.y, q.x); let f = f32(i) * 1.7; let far = smoothstep(0.05, 0.75, r);
  let v = 0.5 + 0.5 * sin(r * 5.2 - t * 0.22 + far * (0.75 * sin(a * 2.0 + t * 0.17 + f) + 0.35 * sin(a * 3.0 - r * 3.0 - t * 0.11)) + f);
  let w = 0.5 + 0.5 * sin(q.x * 3.1 + q.y * 5.0 + 1.6 * sin(q.x * 2.0 - t * 0.13 + f) - t * 0.10);
  var c = mix(hue(i, 1), hue(i, 2), 0.18 + 0.62 * v); c = mix(c, hue(i, 0), 0.30 * w * smoothstep(0.35, 1.5, r) + 0.30 * smoothstep(0.46, 0.12, r));
  let s = pow(0.5 + 0.5 * sin(a * 9.0 + r * 7.0 + f), 14.0) * smoothstep(0.8, 1.3, r); // thin streaks in the corners
  return c + 0.10 * s;
}
fn blades(p: vec2f) -> vec3f {
  let y = p.y; let open = g.mode.z; let cur = i32(round(g.mode.w)); let tint = hue(cur, 2);
  // the silver on the far left
  let l0 = edge(y, blade_x(-1)); var c = vec3f(mix(0.72, 0.86, at(p.x, 0.0, max(l0 * 0.75, 1.0)))) * mix(1.03, 0.94, at(y, 0., 720.)); c = mix(c, tint, 0.16 * smoothstep(380.0, 760.0, y));
  c *= 1.0 - 0.75 * smoothstep(l0 - 22.0, l0 + 1.0, p.x);
  for (var i = 0; i < 4; i++) {
    let x0 = blade_x(i); let e = edge(y, x0); let w = 54.0; let u = p.x - e; let act = 1.0 - clamp(abs(f32(i) - g.mode.w), 0.0, 1.0);
    if (u < -22.0) { continue; }
    if (u < 0.0) { c *= 1.0 - 0.62 * pow(1.0 + u / 22.0, 2.0); if (u > -1.0) { c = mix(c, vec3f(0.12), 1.0 + u); } continue; }
    if (u < w) {
      // the strip: white, with the tab lying on it
      let right = side(x0) > 0.5; let v = select(u, w - u, right); var s = vec3f(mix(0.99, 0.88, at(u, 16.0, w))) * mix(1.0, 0.95, at(y, 0., 300.)); s = mix(s, tint, 0.10 * smoothstep(420.0, 720.0, y));
      let top = mix(select(129.0, 137.0 + 10.0 * (f32(i) - 1.0), right), 105.0, act); let k = at(y, 478.0, 606.0); let cut = 4.0 + 43.0 * (k * k * (3.0 - 2.0 * k));
      let q = max(vec2f(cut + 13.0 - v, top + 13.0 - y), vec2f(0.0)); var d = max(max(cut - v, top - y), y - 606.0); if (q.x > 0.0 && q.y > 0.0) { d = length(q) - 13.0; }
      let fill = mix(vec3f(mix(0.74, 0.93, at(y, 110., 560.))) , mix(hue(i, 1), hue(i, 2), 0.25 + 0.6 * at(u, 0., w)), act) + 0.25 * act * smoothstep(440., 560., y);
      s = mix(s, fill, clamp(0.5 - d, 0.0, 1.0)); s = mix(s, mix(vec3f(0.45), hue(i, 0) * 0.8, act), clamp(1.4 - abs(d), 0.0, 1.0) * 0.8);
      s = mix(s, vec3f(1.0), clamp(1.0 - abs(u - 2.5) / 2.0, 0.0, 1.0) * 0.9); s *= 1.0 - 0.80 * smoothstep(w - 9.0, w, u); c = s; continue;
    }
    // the page
    let pr = edge(y, blade_x(i + 1)); let near = min(p.x - e - w, pr - p.x); let n = clamp(1.0 - near / 16.0, 0.0, 1.0); let round_ = 14.0 * (1.0 - sqrt(max(1.0 - n * n, 0.0)));
    let head = mix(236.0, 84.0, open) - round_; let foot = mix(508.0, 598.0, open) + round_; c = liquid(p, i);
    if (y < head || y > foot) { let d = select(y - foot, head - y, y < head); c = mix(c, hue(i, 0), 0.36) * mix(0.90, 1.04, at(d, 0., 90.)); } else { c = mix(c, vec3f(1.0), 0.07); }
    let l = min(abs(y - head), abs(y - foot)); c *= 1.0 - 0.38 * clamp(1.6 - l, 0.0, 1.0); c += 0.14 * clamp(1.3 - min(abs(y - head - 2.6), abs(y - foot - 2.6)), 0.0, 1.0);
    c *= 1.0 - 0.62 * pow(clamp(1.0 - (p.x - e - w) / 20.0, 0.0, 1.0), 2.0);
  }
  // the silver on the far right lies over the blades
  let r0 = edge(y, blade_x(4)); let u = p.x - r0;
  if (u < 0.0) { c *= 1.0 - 0.62 * pow(clamp(1.0 + u / 22.0, 0.0, 1.0), 2.0); }
  else { c = vec3f(mix(0.88, 0.73, at(u, 10.0, 120.0))) * mix(1.03, 0.94, at(y, 0., 720.)); c = mix(c, tint, 0.16 * smoothstep(380.0, 760.0, y)); c = mix(c, vec3f(1.0), 0.8 * clamp(1.0 - abs(u - 3.0) / 3.0, 0.0, 1.0)); c = mix(vec3f(0.12), c, clamp(u, 0.0, 1.0)); }
  return c;
}

// ---- 2008: New Xbox Experience ----
fn nxe(p: vec2f) -> vec3f {
  let x = p.x / g.view.x; let y = p.y; let d = g.mode.z; let mid = mix(rgb(66., 112., 14.), rgb(66., 76., 70.), smoothstep(0.30, 0.95, x));
  let low = mix(rgb(150., 188., 62.), rgb(214., 222., 214.), smoothstep(0.05, 0.62, x + (y - 200.0) / 900.0)); var sky = mix(mid, low, smoothstep(-20.0, 330.0, y + 90.0 * x)); sky = mix(sky, rgb(226., 233., 226.), smoothstep(270.0, 420.0, y) * 0.75);
  let r = (p - vec2f(g.view.x + 12.0, mix(330.0, 380.0, d))) / vec2f(170.0, 150.0); sky = mix(sky, mix(rgb(244., 224., 60.), rgb(236., 160., 80.), clamp(r.y * 0.6 + d * 0.3, 0.0, 1.0)), exp(-dot(r, r)) * 0.85);
  let h = 402.0 + 34.0 * pow((x - 0.42) * 1.6, 2.0); let f = y - h; var fl = mix(rgb(84., 89., 101.), rgb(168., 173., 184.), at(f, 0., 165.)); fl = mix(fl, rgb(112., 115., 121.), at(f, 165., 330.)); fl += 0.10 * exp(-pow((x - 0.35) * 3.0, 2.0)) * exp(-pow((f - 120.0) / 70.0, 2.0));
  fl = mix(fl, rgb(238., 242., 240.), 0.7 * exp(-abs(f) / 2.2));
  let home = select(sky, fl, f > 0.0); // pages have no floor, only fog
  let fog = mix(mix(sky, rgb(222., 230., 224.), smoothstep(250.0, 430.0, y) * 0.8), rgb(146., 146., 146.), smoothstep(430.0, 720.0, y));
  return mix(home, fog, d);
}
// ---- 2010: Kinect ----
fn kinect(p: vec2f) -> vec3f {
  let y = p.y; let x = p.x / g.view.x; var c = mix(rgb(31., 125., 28.), rgb(85., 191., 31.), at(y, 0., 120.)); c = mix(c, rgb(153., 231., 23.), at(y, 120., 240.)); c = mix(c, rgb(206., 240., 160.), at(y, 240., 330.)); c = mix(c, rgb(226., 232., 226.), at(y, 330., 400.));
  c = mix(c, rgb(197., 198., 200.), at(y, 420., 560.)); c = mix(c, rgb(153., 155., 152.), at(y, 590., 650.)); c = mix(c, rgb(98., 100., 97.), at(y, 650., 720.));
  let e = min(x, 1.0 - x); c *= mix(mix(0.56, 0.88, at(y, 0., 420.)), 1.0, smoothstep(-0.10, 0.38, e));
  let q = (p - vec2f(g.view.x * 0.62, 500.0)) / vec2f(760.0, 420.0); let g2 = exp(-dot(q, q) * 1.5); let page = mix(rgb(12., 74., 10.), mix(rgb(70., 170., 16.), rgb(186., 226., 12.), g2), 0.12 + 0.88 * smoothstep(0.02, 0.75, g2));
  return mix(c, page, g.mode.z);
}
// ---- 2011: the first Metro dashboard ----
fn metro_dark(p: vec2f) -> vec3f {
  let y = p.y; var v = mix(15., 35., at(y, 0., 120.)); v = mix(v, 51., at(y, 120., 200.)); v = mix(v, 62., at(y, 200., 360.)); v = mix(v, 120., at(y, 360., 545.)); v = mix(v, 104., at(y, 560., 630.)); v = mix(v, 30., at(y, 630., 720.));
  let e = min(p.x, g.view.x - p.x); return vec3f(0.965, 1.0, 0.975) * v / 255.0 * mix(0.50, 1.0, smoothstep(-40.0, 470.0, e));
}
// ---- 2012 and later ----
fn metro_light(p: vec2f) -> vec3f {
  let y = p.y; var v = mix(77., 92., at(y, 0., 120.)); v = mix(v, 145., at(y, 120., 300.)); v = mix(v, 182., at(y, 300., 400.)); v = mix(v, 204., at(y, 400., 510.)); v = mix(v, 186., at(y, 520., 600.)); v = mix(v, 154., at(y, 600., 715.)); return vec3f(0.985, 1.0, 0.99) * v / 255.0;
}
// ---- Freestyle Dash ----
fn freestyle(p: vec2f) -> vec3f {
  let x = p.x / g.view.x; let y = p.y; var c = mix(rgb(22., 24., 104.), rgb(18., 74., 178.), at(y, 0., 190.)); c = mix(c, rgb(46., 154., 214.), at(y, 150., 310.)); c = mix(c, rgb(214., 238., 244.), pow(at(y, 280., 405.), 1.6));
  let q = (p - vec2f(g.view.x * 0.74, 190.0)) / 300.0; let r = length(q); c += 0.035 * smoothstep(0.02, 0.0, abs(fract(r * 2.0) - 0.5) - 0.02) * exp(-r) ; c -= 0.10 * smoothstep(0.55, 0.0, abs(length((p - vec2f(g.view.x * 0.45, 900.0)) / vec2f(900., 720.)) - 1.02) * 6.0) * vec3f(1., .6, .2);
  let h = 410.0 - 14.0 * sin(x * 3.6 + 0.3); let f = y - h; if (f > 0.0) { c = mix(rgb(238., 176., 46.), rgb(226., 142., 14.), at(f, 0., 60.)); c = mix(c, rgb(150., 84., 6.), at(f, 90., 330.)); c += 0.06 * sin(f * 0.05 + x * 5.0) * at(f, 0., 50.); c = mix(c, rgb(250., 226., 160.), 0.8 * exp(-f / 3.0)); }
  return c;
}
// ---- Aurora ----
fn hash2(p: vec2f) -> f32 { return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453); }
fn noise(p: vec2f) -> f32 { let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f); return mix(mix(hash2(i), hash2(i + vec2f(1., 0.)), u.x), mix(hash2(i + vec2f(0., 1.)), hash2(i + vec2f(1., 1.)), u.x), u.y); }
fn aurora(p: vec2f) -> vec3f {
  let q = p / 620.0; let t = g.mode.y * 0.05; let y = p.y / 720.0; let x = p.x / g.view.x;
  let w = vec2f(noise(q * 1.1 + vec2f(t, 3.0)), noise(q * 1.1 + vec2f(7.0, -t))) * 1.9; let a = noise(q * 1.25 + w + vec2f(-t * 0.6, 0.0)); let b = noise(q * 1.9 + w * 1.2 + vec2f(4.0, t)); let n = noise(q * 1.6 - w * 0.5 + vec2f(1.0, 9.0 + t));
  let ra = 1.0 - abs(a * 2.0 - 1.0); let rb = 1.0 - abs(b * 2.0 - 1.0); let l = (0.55 * pow(ra, 3.0) + 0.75 * pow(ra, 11.0)) * (0.30 + 1.0 * n) + 0.45 * pow(rb, 8.0) * smoothstep(0.35, 0.8, n);
  var c = mix(rgb(6., 9., 46.), rgb(34., 48., 128.), smoothstep(0.05, 0.75, y + 0.35 * (a - 0.5))); c = mix(c, rgb(214., 120., 156.), smoothstep(0.50, 1.0, y + 0.5 * (b - 0.5) - 0.35 * (x - 0.3)) * 0.85);
  c += l * mix(rgb(16., 70., 190.), rgb(120., 240., 236.), smoothstep(0.10, 0.62, y + 0.25 * (n - 0.5))) * mix(0.35, 0.90, smoothstep(0.0, 0.6, y)); return min(c, vec3f(1.0));
}
// ---- XeXMenu ----
fn xexmenu(p: vec2f) -> vec3f {
  let y = p.y; let k = g.view.x / 1280.0; let q = (p - vec2f(850.0 * k, 900.0)) / vec2f(720.0 * k, 784.0); let r = length(q); var c = mix(rgb(28., 34., 37.), rgb(33., 45., 52.), at(y, 120., 560.));
  if (r > 1.0) { let o = r - 1.0; c = mix(mix(rgb(24., 30., 34.), rgb(46., 128., 144.), exp(-o * 7.0) * smoothstep(-0.95, 0.10, q.x)), rgb(22., 28., 32.), smoothstep(0.55, 0.0, p.x / 640.0) * 0.7); }
  let n = (length((p - vec2f(560.0 * k, 960.0)) / vec2f(560.0 * k, 830.0)) - 0.62) * 13.0; let s = abs(fract(n) - 0.5) * 2.0; c += rgb(40., 108., 122.) * 0.55 * smoothstep(0.955, 1.0, s) * smoothstep(0.0, 1.0, n) * smoothstep(680.0 * k, 830.0 * k, p.x) * smoothstep(0.0, 160.0, y - 90.0);
  for (var i = 0; i < 2; i++) { let a = select(178.0, 584.0, i == 1); let b = select(234.0, 628.0, i == 1); if (y > a && y < b) { let u = (y - a) / (b - a); c = mix(c, rgb(78., 92., 98.), mix(0.55, 0.22, u)); } c += 0.10 * clamp(1.2 - abs(y - a), 0.0, 1.0); }
  return c;
}
// ---- switching on ----
fn boot_green(p: vec2f) -> vec3f {
  let t = g.mode.z; let q = (p - vec2f(g.view.x * 0.5, 250.0)) / vec2f(620.0, 420.0); let w = 0.12 * sin(q.x * 4.0 + g.mode.y * 0.8) + 0.08 * sin(q.x * 9.0 - g.mode.y); let l = exp(-pow(length(q * vec2f(1.0, 0.75 + w)), 2.0) * 1.7);
  let c = mix(rgb(150., 206., 122.), rgb(250., 255., 240.), l); return mix(vec3f(1.0), c, smoothstep(0.0, 0.7, t));
}
fn boot_white(p: vec2f) -> vec3f { let q = (p - vec2f(g.view.x * 0.5, 330.0)) / vec2f(900.0, 620.0); return vec3f(mix(0.985, 0.80, smoothstep(0.1, 1.1, length(q)))); }

// ---- ribbon: thin see-through sheets that twist; they look bright where they are seen from the side ----
fn sheet(x: f32, v: f32, k: f32, t: f32) -> vec3f {
  let ph = k * 1.31;
  let s = v - 0.5;
  let mid = 0.120 * sin(x * 1.35 + t * 0.19) + 0.050 * sin(x * 2.3 - t * 0.25 + ph * 0.22)
          + 0.012 * sin(x * 3.6 + t * 0.33 + ph);
  let wide = 0.235 + 0.075 * sin(x * 1.1 - t * 0.15 + ph * 0.8) + 0.010 * k;
  let turn = 0.95 * sin(x * 1.05 + t * 0.20 + ph * 0.7) + 0.45 * sin(x * 1.9 - t * 0.16 + ph * 1.6);
  let bend = 0.030 * sin(s * 6.5 + x * 2.1 + t * 0.42 + ph) + 0.012 * sin(s * 15.0 - x * 3.2 + t * 0.31 + ph * 2.0);
  return vec3f(x, mid - 0.035 + wide * s * cos(turn) + bend, wide * s * sin(turn) + bend * 1.6);
}
struct WOut { @builtin(position) p: vec4f, @location(0) n: vec3f, @location(1) uv: vec2f, @location(2) k: f32 };
const NX = 150u; const NY = 26u;
@vertex fn wave_vs(@builtin(vertex_index) i: u32, @builtin(instance_index) layer: u32) -> WOut {
  let q = i / 6u; let c = i % 6u;
  let ox = u32(c == 1u || c == 2u || c == 4u); let oy = u32(c == 2u || c == 4u || c == 5u);
  let u = f32(q % NX + ox) / f32(NX); let v = f32(q / NX + oy) / f32(NY);
  let x = (u * 2.0 - 1.0) * 1.08; let k = f32(layer); let t = g.view.z;
  let p = sheet(x, v, k, t); let e = 0.004;
  let n = normalize(cross(sheet(x + e, v, k, t) - p, sheet(x, v + e, k, t) - p));
  return WOut(vec4f(p.x, p.y * 1.7, 0.5, 1.0), n, vec2f(u, v), k);
}
@fragment fn wave_fs(i: WOut) -> @location(0) vec4f {
  let n = normalize(i.n);
  let side = min(1.0 / max(abs(n.z), 0.20), 5.0);              // how much sheet the eye looks through
  let v = i.uv.y; let k = i.k;
  let soft = smoothstep(0.0, 0.22 + 0.05 * k, v) * smoothstep(1.0, 0.93 - 0.10 * k, v);
  let grain = 0.72 + 0.17 * sin(v * 23.0 + k * 2.0 + i.uv.x * 4.0) + 0.09 * sin(v * 61.0 - i.uv.x * 7.0 + k) + 0.03 * sin(v * 171.0 + k * 5.0);
  let shine = pow(1.0 - abs(n.z), 3.0) * 0.07;
  let along = 0.72 + 0.28 * sin(i.uv.x * 5.0 - g.view.z * 0.25 + k * 1.9);
  let a = (0.068 * side * grain + shine) * soft * along * g.view.w;
  return vec4f(g.tint.rgb * a, 0.0);
}

// ---- sparkles ----
fn h(n: f32) -> f32 { return fract(sin(n * 91.3458) * 47453.5453); }
struct SOut { @builtin(position) p: vec4f, @location(0) q: vec2f, @location(1) a: f32 };
@vertex fn spark_vs(@builtin(vertex_index) i: u32, @builtin(instance_index) id: u32) -> SOut {
  let f = f32(id) + 1.0; let t = g.view.z;
  let life = 7.0 + 9.0 * h(f * 1.7); let ph = t / life + h(f * 3.1); let run = floor(ph); let a = fract(ph);
  let s = f * 7.77 + run * 13.7;
  let x = (h(s) * 2.0 - 1.0) * 1.05 + (a - 0.5) * (0.10 + 0.12 * h(s + 2.0));
  let on = sheet(x, h(s + 1.0), floor(h(s + 3.0) * 4.0), t);
  let off = (h(s + 4.0) - 0.5); let y = on.y * 1.7 + off * off * off * 2.6 + (a - 0.5) * 0.05 * (h(s + 5.0) - 0.3);
  let near = step(0.93, h(s + 6.0));
  let size = mix(1.1 + 1.3 * h(s + 7.0), 3.2 + 2.2 * h(s + 8.0), near);
  let c = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0; // one big triangle
  let tw = 0.45 + 0.55 * sin(t * (1.5 + 3.0 * h(s + 9.0)) + f);
  let al = sin(a * 3.14159) * max(tw, 0.08) * mix(0.85, 0.22, near) * g.tint.w;
  return SOut(vec4f(x + c.x * size * 2.0 / g.view.x, y + c.y * size * 2.0 / 720.0, 0.5, 1.0), c, al);
}
@fragment fn spark_fs(i: SOut) -> @location(0) vec4f {
  let d = length(i.q); let a = smoothstep(1.0, 0.0, d); 
  return vec4f(mix(g.tint.rgb, vec3f(1.0), 0.6) * a * a * i.a, 0.0);
}

// ---- pictures, text and plain shapes ----
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;
struct QIn { @location(0) rect: vec4f, @location(1) uv: vec4f, @location(2) c0: vec4f, @location(3) c1: vec4f, @location(4) ex: vec4f };
struct QOut { @builtin(position) p: vec4f, @location(0) uv: vec2f, @location(1) c0: vec4f, @location(2) c1: vec4f, @location(3) @interpolate(flat) ex: vec4f, @location(4) q: vec2f, @location(5) @interpolate(flat) size: vec2f };
@vertex fn quad_vs(@builtin(vertex_index) i: u32, q: QIn) -> QOut {
  let c = vec2f(f32(i & 1u), f32(i >> 1u));
  let p = q.rect.xy + c * q.rect.zw;
  let k = select(c, vec2f(c.y, 1.0 - c.x), q.ex.w == 1.0); // 1 = turned clockwise, more = soft edge of that width
  return QOut(vec4f(p.x / g.view.x * 2.0 - 1.0, 1.0 - p.y / 360.0, 0.0, 1.0), mix(q.uv.xy, q.uv.zw, k), q.c0, q.c1, q.ex, c, q.rect.zw);
}
// ex: x = corner radius, y = 1 for a top to bottom colour change (0 = left to right), z = 1 adds light instead of covering
@fragment fn quad_fs(i: QOut) -> @location(0) vec4f {
  var c = textureSample(tex, smp, i.uv);
  let k = mix(i.c0, i.c1, mix(i.q.x, i.q.y, i.ex.y));
  c = c * vec4f(k.rgb, 1.0) * k.a;
  if (i.ex.x > 0.0) {
    let r = i.ex.x; let d = abs((i.q - 0.5) * i.size) - i.size * 0.5 + r;
    let s = length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - r;
    if (i.ex.w > 1.0) { let v = clamp(-s / i.ex.w, 0.0, 1.0); c *= v * v * (3.0 - 2.0 * v); } else { c *= clamp(0.5 - s / max(fwidth(s), 0.001), 0.0, 1.0); }
  }
  c.a *= 1.0 - i.ex.z;
  return c;
}
