//! Turns words and icons into pictures and remembers them.
use crate::gfx::{Gfx, Image, TexId};
use ab_glyph::{Font, FontArc, GlyphId, PxScale, ScaleFont};
use std::collections::HashMap;

pub struct Label { pub tex: TexId, pub glow: TexId, pub w: f32, pub h: f32, used: u64 }
pub const PAD: f32 = 12.; // units of empty space around a label, so the glow fits

/// 0 = Crossbar's own; the others come with Windows: 1 Bahnschrift, 2 Segoe UI, 3 light, 4 semibold
pub struct Art { fonts: Vec<FontArc>, pub font: usize, labels: HashMap<(String, u32, usize), Label>, icons: HashMap<(&'static str, u8), TexId>, pub scale: f32, frame: u64 }

impl Art {
    pub fn new(scale: f32) -> Self { Self { fonts: Self::fonts(), font: 0, labels: HashMap::new(), icons: HashMap::new(), scale, frame: 0 } }
    fn fonts() -> Vec<FontArc> {
        let own = FontArc::try_from_slice(include_bytes!("../assets/MPLUS1p-Regular.ttf")).unwrap(); let dir = std::path::PathBuf::from(std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into())).join("Fonts");
        std::iter::once(own.clone()).chain(["bahnschrift.ttf", "segoeui.ttf", "segoeuil.ttf", "seguisb.ttf"].iter().map(|n| std::fs::read(dir.join(n)).ok().and_then(|b| FontArc::try_from_vec(b).ok()).unwrap_or_else(|| own.clone()))).collect()
    }
    /// Extra space between letters, measured in letter heights.
    fn gap(&self) -> f32 { match self.font { 0 => 0., 1 => 0.014, _ => 0.022 } }
    /// Line height of the font for letters of size 1.
    fn tall(&self) -> f32 { let f = &self.fonts[self.font]; if self.font == 0 { 1.35 } else { f.units_per_em().map_or(1.33, |u| f.height_unscaled() / u) } }
    pub fn set_scale(&mut self, g: &mut Gfx, s: f32) {
        if (s - self.scale).abs() < 0.001 { return; }
        self.scale = s;
        for (_, l) in self.labels.drain() { g.drop_tex(l.tex); g.drop_tex(l.glow); }
        for (_, t) in self.icons.drain() { g.drop_tex(t); }
    }
    /// Forgets words that have not been shown for a while.
    pub fn tidy(&mut self, g: &mut Gfx) {
        self.frame += 1;
        if self.frame % 600 != 0 || self.labels.len() < 300 { return; }
        let f = self.frame;
        self.labels.retain(|_, l| { let keep = f - l.used < 600; if !keep { g.drop_tex(l.tex); g.drop_tex(l.glow); } keep });
    }
    pub fn width(&self, s: &str, size: f32) -> f32 { let f = self.fonts[self.font].as_scaled(PxScale::from(size * self.tall())); let gap = self.gap() * size; let mut last: Option<GlyphId> = None;
        s.chars().map(|c| { let g = f.glyph_id(c); let k = last.map_or(0., |l| f.kern(l, g)); last = Some(g); f.h_advance(g) + k + gap }).sum() }
    /// Shortens a text with dots so it fits.
    pub fn fit(&self, s: &str, size: f32, max: f32) -> String {
        if self.width(s, size) <= max { return s.into(); }
        let mut t: String = s.into(); while !t.is_empty() && self.width(&t, size) + size > max { t.pop(); }
        t.trim_end().to_string() + "…"
    }
    /// Splits a text into lines that fit.
    pub fn wrap(&self, s: &str, size: f32, max: f32) -> Vec<String> {
        let mut out = vec![]; let mut line = String::new();
        for w in s.split_whitespace() {
            let t = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
            if self.width(&t, size) > max && !line.is_empty() { out.push(std::mem::replace(&mut line, w.into())); } else { line = t; }
        }
        if !line.is_empty() { out.push(line); } out
    }
    pub fn label(&mut self, g: &mut Gfx, s: &str, size: f32) -> &Label {
        let key = (s.to_string(), (size * 8.) as u32, self.font); let f = self.frame;
        if !self.labels.contains_key(&key) { let l = self.make(g, s, size); self.labels.insert(key.clone(), l); }
        let l = self.labels.get_mut(&key).unwrap(); l.used = f; l
    }
    fn make(&self, g: &mut Gfx, s: &str, size: f32) -> Label {
        let k = self.scale; let sc = PxScale::from(size * self.tall() * k); let f = self.fonts[self.font].as_scaled(sc); let pad = (PAD * k).ceil();
        let w = (self.width(s, size) * k + pad * 2.).ceil().max(1.) as usize; let h = (size * self.tall() * k + pad * 2.).ceil() as usize;
        let mut a = vec![0f32; w * h]; let mut x = pad; let base = pad + f.ascent(); let mut last: Option<GlyphId> = None;
        for c in s.chars() {
            let id = f.glyph_id(c); if let Some(l) = last { x += f.kern(l, id); } last = Some(id);
            if let Some(o) = self.fonts[self.font].outline_glyph(id.with_scale_and_position(sc, ab_glyph::point(x, base))) {
                let b = o.px_bounds();
                o.draw(|px, py, v| { let (X, Y) = (px as i32 + b.min.x as i32, py as i32 + b.min.y as i32); if X >= 0 && Y >= 0 && (X as usize) < w && (Y as usize) < h { let p = &mut a[Y as usize * w + X as usize]; *p = p.max(v.min(1.)); } });
            }
            x += f.h_advance(id) + self.gap() * size * k;
        }
        let img = |a: &[f32], m: f32| Image { w: w as u32, h: h as u32, px: a.iter().flat_map(|v| [((v * m).min(1.) * 255.) as u8; 4]).collect() };
        let tex = g.load(&img(&a, 1.), false);
        for _ in 0..3 { a = blur(&a, w, h, (1.5 * k).round().max(1.) as usize); }
        let glow = g.load(&img(&a, 2.0), false);
        Label { tex, glow, w: w as f32 / k, h: h as f32 / k, used: self.frame }
    }
    pub fn icon(&mut self, g: &mut Gfx, name: &'static str) -> TexId { self.icon_in(g, name, 0) }
    /// style 0 = silver with a shadow, 1 = plain white (to be coloured), 2 = big drawing
    pub fn icon_in(&mut self, g: &mut Gfx, name: &'static str, style: u8) -> TexId {
        if let Some(t) = self.icons.get(&(name, style)) { return *t; }
        let s = crate::icons::svg(name); let s = if style == 1 { let s = s.replace("url(#s)", "#fff").replace("url(#d)", "#fff").replace("url(#y)", "#fff"); s.replace(r#" filter="url(#f)""#, "") } else { s };
        let im = svg(&s, (if style == 2 { 420. } else { 112. } * self.scale).ceil() as u32); let t = g.load(&im, true); self.icons.insert((name, style), t); t
    }
}

pub fn svg(s: &str, px: u32) -> Image {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_str(s, &usvg::Options::default(), &usvg::Resolvers::default()).unwrap_or_else(|e| panic!("icon: {e}\n{s}"));
    let mut p = tiny_skia::Pixmap::new(px, px).unwrap(); let k = px as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut p.as_mut());
    Image { w: px, h: px, px: p.take() }
}

fn blur(a: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let n = (2 * r + 1) as f32; let mut b = vec![0f32; a.len()]; let mut c = vec![0f32; a.len()]; let at = |v: &[f32], i: i32, m: usize, f: &dyn Fn(usize) -> usize| if i < 0 || i as usize >= m { 0. } else { v[f(i as usize)] };
    for y in 0..h { let f = |x: usize| y * w + x; let mut s: f32 = (0..=r as i32).map(|i| at(a, i, w, &f)).sum(); for x in 0..w { b[f(x)] = s / n; s += at(a, x as i32 + r as i32 + 1, w, &f) - at(a, x as i32 - r as i32, w, &f); } }
    for x in 0..w { let f = |y: usize| y * w + x; let mut s: f32 = (0..=r as i32).map(|i| at(&b, i, h, &f)).sum(); for y in 0..h { c[f(y)] = s / n; s += at(&b, y as i32 + r as i32 + 1, h, &f) - at(&b, y as i32 - r as i32, h, &f); } }
    c
}
