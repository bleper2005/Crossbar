//! The default style: the crossbar of the PS3 with the boxes of the games on shelves, and a few things of the 360 (gamer card, button hints, bumpers).
//! Everything behind it, the lists, folders, side panel and pages, is the PS3 style.
use super::{dash::{c, D, WHITE3}, *};

pub(super) struct Shelf { name: &'static str, /** places in the list of the category */ at: Vec<usize>, ids: Vec<String>, sel: usize, pos: f32 }
const LEFT: f32 = 113.; const GAP: f32 = 16.; const SLIM: f32 = 0.72; const BIG: f32 = 306.; const SMALL: f32 = 206.; const NEXT: f32 = 150.;

impl Menu {
    fn on_shelves(&self) -> bool { self.cov && self.cats[self.cat].icon == "game" && self.stack.is_empty() }
    /// Sorts the games again. Whatever was chosen stays chosen.
    pub(super) fn make_shelves(&mut self) {
        let Some(k) = self.cats.iter().position(|c| c.icon == "game").filter(|_| self.cov) else { self.shelves.clear(); return }; let items = &self.cats[k].list.items; let g = &self.lib.games;
        let games: Vec<(usize, &Game)> = items.iter().enumerate().filter_map(|(n, it)| if let Act::Play(i) = it.act { Some((n, &g[i])) } else { None }).collect(); let some = |f: &dyn Fn(&Game) -> bool| games.iter().filter(|x| f(x.1)).map(|x| x.0).collect::<Vec<_>>();
        let mut recent: Vec<(u64, usize)> = games.iter().filter(|x| x.1.played > 0).map(|x| (x.1.played, x.0)).collect(); recent.sort_by_key(|x| std::cmp::Reverse(x.0)); recent.truncate(12);
        let (new, old) = (some(&|x| !x.old), some(&|x| x.old)); let all = [("Recently Played", recent.into_iter().map(|x| x.1).collect()), ("Favorites", some(&|x| self.cfg.favorites.contains(&x.file()))), ("Xbox 360", new), ("Original Xbox", old), ("More", (0..items.len()).filter(|n| !matches!(items[*n].act, Act::Play(_))).collect::<Vec<_>>())];
        let was = self.shelves.get(self.shelf).map(|s| s.name); let before = std::mem::take(&mut self.shelves);
        self.shelves = all.into_iter().filter(|s| !s.1.is_empty()).map(|(name, at)| { let ids: Vec<String> = at.iter().map(|n| items[*n].id.clone()).collect(); let (sel, pos) = before.iter().find(|s| s.name == name).map_or((0, 0.), |s| { let sel = ids.iter().position(|x| *x == s.ids[s.sel]).unwrap_or(s.sel.min(ids.len() - 1)); (sel, if sel == s.sel { s.pos } else { sel as f32 }) }); Shelf { name, at, ids, sel, pos } }).collect();
        if let (Some(w), true) = (was, before.iter().any(|s| s.name == "Recently Played") || self.shelf > 0) { self.shelf = self.shelves.iter().position(|s| s.name == w).unwrap_or(0); } else { self.shelf = 0; } self.shelf_pos = self.shelf as f32; self.to_list(k);
    }
    /// The list of the category follows, so Enter, Options and everything else know the game.
    fn to_list(&mut self, k: usize) { let Some(s) = self.shelves.get(self.shelf) else { return }; let l = &mut self.cats[k].list; l.sel = s.at[s.sel].min(l.items.len() - 1); l.pos = l.sel as f32; }
    /// True if the key is done.
    pub(super) fn press_shelves(&mut self, k: Key, held: bool) -> Option<Option<Do>> {
        if !self.on_shelves() || self.shelves.is_empty() { return None; } let n = self.shelves.len(); let s = &mut self.shelves[self.shelf];
        match k {
            Key::Left if s.sel > 0 => { s.sel -= 1; self.sounds.push(Snd::Move); } Key::Right if s.sel + 1 < s.at.len() => { s.sel += 1; self.sounds.push(Snd::Move); } Key::Left if !held => return None, Key::Left | Key::Right => {}
            Key::Up if self.shelf > 0 => { self.shelf -= 1; self.sounds.push(Snd::Move); } Key::Down if self.shelf + 1 < n => { self.shelf += 1; self.sounds.push(Snd::Move); } Key::Up | Key::Down => {}
            Key::Erase if !held => { if matches!(self.item().act, Act::Play(_)) { return Some(self.run(Act::GamePage)); } } _ => return None,
        }
        let c = self.cat; self.to_list(c); Some(None)
    }
    pub(super) fn tick_shelves(&mut self, dt: f32) { go(&mut self.shelf_pos, self.shelf as f32, dt * 0.8); for s in &mut self.shelves { go(&mut s.pos, s.sel as f32, dt * 0.9); } }

    /// A box, or a plain tile for what is not a game.
    fn box_of(&self, d: &mut D, it: &Item, r: [f32; 4], a: f32, dark: f32) {
        if let Pic::Cover(i) = it.pic { self.case(d, i, r, a, dark); return; } let b = 1. - dark; let k = r[3] / BIG;
        d.v(r, [0.30 * b, 0.31 * b, 0.34 * b], [0.13 * b, 0.13 * b, 0.15 * b], 0.92 * a, 4.); let n = match it.pic { Pic::Icon(n) => n, _ => "disc" }; d.ic(n, 0, r[0] + r[2] / 2., r[1] + r[3] * 0.42, 96. * k, [b; 3], a);
        let z = 19. * k; d.art.font = 1; let v = d.art.wrap(&it.title, z, r[2] - 22. * k); let n = v.len().min(3); for (i, l) in v.iter().take(3).enumerate() { d.tc(1, l, r[0] + r[2] / 2., r[1] + r[3] * 0.76 + (i as f32 - (n as f32 - 1.) / 2.) * z * 1.35, z, [b; 3], a, 0.); }
    }
    /// inner: a page of the chosen game is open. Then only its box stays.
    pub(super) fn draw_shelves(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32, m: f32, inner: f32) {
        let Some(list) = self.cats.iter().find(|c| c.icon == "game").map(|c| &c.list) else { return }; let pan = self.panel.a; let gone = (self.cats.iter().position(|c| c.icon == "game").unwrap_or(0) as f32 - self.cat_pos) * 130.;
        for (n, s) in self.shelves.iter().enumerate() {
            let rel = n as f32 - self.shelf_pos; if !(-0.95..1.9).contains(&rel) { continue; } let on = (1. - rel.abs()).max(0.); let far = if rel < 0. { (1. + rel * 1.7).max(0.) } else { (1.9 - rel).min(1.) }; let a = m * far * (1. - inner); let say = a * mix(1., 0.45, pan);
            let (head, foot) = if rel < 0. { (152. + rel * 240., 480. + rel * 240.) } else { (152. + rel * 438., 480. + rel * 282.) }; let (big, small) = (mix(NEXT, BIG, on), mix(NEXT, SMALL, on)); let (wb, ws) = (big * SLIM, small * SLIM);
            let t = Self::words(g, art, b, s.name, LEFT + gone, head, mix(15., 18., on), say * mix(0.62, 0.95, on), 0.); if on > 0.02 && s.at.len() > 1 { Self::words(g, art, b, &format!("{} of {}", s.sel + 1, s.at.len()), LEFT + gone + t + 16., head + 1., 14., say * on * 0.6, 0.); }
            for (i, at) in s.at.iter().enumerate() {
                let q = i as f32 - s.pos; let f = (1. - q.abs()).max(0.); let x = LEFT + gone + if q < 0. { q * (ws + GAP) } else { q.min(1.) * (wb + GAP) + (q - 1.).max(0.) * (ws + GAP) }; let (bw, bh) = (mix(ws, wb, f), mix(small, big, f)); if x > w || x + bw < 0. { continue; }
                let Some(it) = list.items.get(*at) else { continue }; if self.phase == Phase::Leaving && i == s.sel && n == self.shelf { continue; } let h = f * on; let a = if h > 0.5 { mix(a, m * far, ((h - 0.5) * 2.).min(1.)) } else { a } * if q < 0. { mix(1., 0.75, (-q).min(1.)) } else { 1. }; let dark = mix(mix(0.58, 0.34, on) + if q < 0. { 0.3 * (-q).min(1.) * on } else { 0. }, 0., h); let dark = mix(dark, 0.8, pan * mix(1., 0.35, h)); let r = [x, foot - bh, bw, bh]; let d = &mut D { g: &mut *g, art: &mut *art, b: &mut *b };
                d.soft([r[0], r[1] + 7., r[2], r[3]], 22., [0.; 3], a * mix(0.35, 0.6, h)); self.box_of(d, it, r, a, dark); if h > 0.02 { d.frame([r[0] - 3., r[1] - 3., r[2] + 6., r[3] + 6.], 2.5, WHITE3, a * h * h * (1. - 0.6 * inner) * mix(1., 0.4, pan)); } d.art.font = 0;
            }
            // the words belong to the chosen one
            let Some(it) = list.items.get(s.at[s.sel]) else { continue }; let a = say * on * on; let y = foot + 37.; if a > 0.01 {
                let t = art.fit(&it.title, 26., w - 2. * LEFT); Self::words(g, art, b, &t, LEFT + gone, y, 26., a, 0.); let mut x = LEFT + gone;
                let facts: Vec<String> = match it.act { Act::Play(i) => { let p = self.lib.games[i].points(); let t = self.cfg.played.get(&self.lib.games[i].time_key()); let mut v = vec![it.sub.clone()]; if let Some(t) = t.filter(|t| **t > 59) { v.push(format!("Played for {}", spent(*t))); } if p.3 > 0 { v.push(format!("{} of {} achievements", p.2, p.3)); } v } _ => vec![it.sub.clone()] };
                for t in facts.iter().filter(|t| !t.is_empty()) { let t = art.fit(t, 15., w - LEFT - x); x += Self::words(g, art, b, &t, x, y + 30., 15., a * 0.85, 0.) + 30.; }
            }
        }
    }
    /// The categories on top, with the bumpers at both ends.
    pub(super) fn draw_top(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32, m: f32) {
        let pan = self.panel.a; let a = m * mix(1., 0.5, pan); let y = 76.; let ps = self.pad == "ps"; let mut x = LEFT;
        let bump = |d: &mut D, t: &str, x: f32, a: f32| { d.v([x, y - 10., 30., 20.], [0.86; 3], [0.62; 3], a * 0.75, 5.); d.tc(2, t, x + 15., y, 13., c(0x202226), a, 0.); d.art.font = 0; };
        bump(&mut D { g: &mut *g, art: &mut *art, b: &mut *b }, if ps { "L1" } else { "LB" }, x, a * if self.cat == 0 { 0.4 } else { 1. }); x += 30. + 20.;
        for (i, k) in self.cats.iter().enumerate() { let s = (1. - (i as f32 - self.cat_pos).abs()).max(0.); let z = mix(36., 46., s); let t = art.icon(g, k.icon); b.add(t, [x, y - z / 2., z, z], Look::alpha(a * mix(0.55, 1., s))); x += z + 10.; let tw = art.width(k.name, 20.); if s > 0.02 { Self::words(g, art, b, k.name, x, y, 20., a * s * s, 0.); } x += (tw + 12.) * s + 10.; }
        bump(&mut D { g: &mut *g, art: &mut *art, b: &mut *b }, if ps { "R1" } else { "RB" }, x + 6., a * if self.cat + 1 == self.cats.len() { 0.4 } else { 1. });
        // the gamer card and the clock make room for the logo in the picture of a game
        let a = a * (1. - ease(self.art_a)); if a < 0.004 { return; } let d = &mut D { g: &mut *g, art: &mut *art, b: &mut *b }; let r = [w - LEFT - 44., y - 22., 44., 44.]; self.thumb(d, if self.me.is_some() { Pic::Me } else { Pic::Icon("user") }, r, 4., WHITE3, a); let tag = if self.lib.gamertag.is_empty() { "Player" } else { &self.lib.gamertag }; let s = self.score().0.to_string();
        let x = r[0] - 12.; d.tr(1, tag, x, y - 10., 17., WHITE3, a, 0.5); d.tr(1, &s, x, y + 12., 15., WHITE3, a * 0.85, 0.5); let sw = d.wide(1, &s, 15.); d.ic("score", 1, x - sw - 13., y + 12., 17., WHITE3, a * 0.85); let tw = d.wide(1, tag, 17.).max(sw + 24.); let n = now(); let ck = clock(n.hour, n.minute, self.cfg.clock24); d.tr(1, &ck, x - tw - 28., y, 19., WHITE3, a, 0.5);
        if let Some((on, new)) = self.live_counts().filter(|l| l.0 > 0 || l.1 > 0) { let mut x = x - tw - 28. - d.wide(1, &ck, 19.) - 28.; if on > 0 { let t = on.to_string(); d.tr(1, &t, x, y, 17., WHITE3, a * 0.9, 0.5); x -= d.wide(1, &t, 17.) + 17.; d.ic("friends", 1, x, y, 24., WHITE3, a * 0.9); x -= 30.; } if new > 0 { let t = new.to_string(); d.tr(1, &t, x, y, 17., WHITE3, a, 0.5); x -= d.wide(1, &t, 17.) + 17.; d.ic("words", 1, x, y, 24., WHITE3, a); } } d.art.font = 0;
    }
    pub(super) fn draw_hints(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32, m: f32) {
        let a = m * (1. - self.panel.a) * 0.95; if a < 0.004 { return; } let it = self.item(); let game = matches!(it.act, Act::Play(_)); let mut v = vec![('A', if game { "Play" } else { "Select" })]; if !self.stack.is_empty() { v.push(('B', "Back")); } if game && self.on_shelves() { v.push(('X', "Game Page")); } if !it.options.is_empty() { v.push(('Y', "Options")); }
        let d = &mut D { g: &mut *g, art: &mut *art, b: &mut *b }; let z = 15.; let all: f32 = v.iter().map(|(_, t)| z * 1.42 / 2. + 8. + d.wide(1, t, z) + z * 1.45).sum::<f32>() - z * 1.45; let mut x = w - LEFT - all; d.fade([0., 640., w, 80.], [0.; 3], 0., 0.55 * a, true); for (k, t) in v { x = d.hint(self.button(k), 1, t, x, 694., z, WHITE3, a); } d.art.font = 0;
    }
    /// The chosen box comes to the middle while everything else goes dark.
    pub(super) fn draw_box_start(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32, k: f32, a: f32) { let s = 1. + 0.22 * k; let (bw, bh) = (BIG * SLIM * s, BIG * s); let (x, y) = (mix(LEFT + BIG * SLIM / 2., w / 2., k), mix(480. - BIG / 2., 340., k)); let d = &mut D { g, art, b }; self.case(d, self.leaving, [x - bw / 2., y - bh / 2., bw, bh], a, 0.); d.art.font = 0; }
}
