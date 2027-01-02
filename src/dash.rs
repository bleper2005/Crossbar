//! The other menus: every dashboard the Xbox 360 had, and the best known ones for modded consoles.
//! Same contents as the crossbar, but arranged, moved and drawn like the originals.
//! Sizes and colours were measured from 1280x720 recordings (unit = 1 of 720 lines).
use super::*;

/// (name, what it is)
/// The order in which they are offered. The numbers are in the settings of people, so a new one goes to the end above and gets its place here.
pub const SHOWN: [usize; 10] = [9, 0, 1, 2, 3, 4, 5, 6, 7, 8];
pub const DASHES: [(&str, &str); 10] = [("PS3 Style", "The crossbar with a list, like on the PS3. Crossbar started with it."), ("Xbox 360 Blades (2005)", "The first Xbox 360 dashboard, with a blade for every area."),
    ("New Xbox Experience (2008)", "Channels above, cards that stand behind each other."), ("Kinect Dashboard (2010)", "The bright green one that came with Kinect."), ("Metro (2011)", "The first dashboard with tiles."), ("Metro (2012 and Later)", "The last Xbox 360 dashboard, still the current one."),
    ("Freestyle Dash 3", "From modded consoles: channels and a wall of covers."), ("Aurora", "From modded consoles: covers in front of northern lights."), ("XeXMenu", "From modded consoles: the plain file menu."), ("Crossbar", "Your games as boxes on shelves, in the style of the PS3 with a little Xbox 360.")];

pub(super) type C = [f32; 3];
pub(super) const WHITE3: C = [1.; 3]; pub(super) const BLACK: C = [0.; 3];
pub(super) const fn c(x: u32) -> C { [(x >> 16 & 255) as f32 / 255., (x >> 8 & 255) as f32 / 255., (x & 255) as f32 / 255.] }
pub(super) fn shade(a: C, b: C, k: f32) -> C { [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k)] }
/// How a list looks: 1 blades, 2 dark glass (NXE, Freestyle), 3 light page, 5 the same in the last green, 7 Aurora
#[derive(Clone, Copy)]
pub(super) struct Rows { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub n: f32, pub kind: u8, pub value: bool }
#[derive(Clone, Copy, PartialEq)]
pub(super) enum View { Rows, Grid(usize), Covers }

pub(super) struct D<'a> { pub g: &'a mut Gfx, pub art: &'a mut Art, pub b: &'a mut Batch }
impl D<'_> {
    pub fn r(&mut self, r: [f32; 4], c: C, a: f32) { self.b.add(WHITE, r, Look::color([c[0], c[1], c[2], a])); }
    /// top to bottom, with round corners
    pub fn v(&mut self, r: [f32; 4], t: C, u: C, a: f32, radius: f32) { self.b.add(WHITE, r, Look { c0: [t[0], t[1], t[2], a], c1: [u[0], u[1], u[2], a], radius, down: true, ..Look::alpha(1.) }); }
    /// from one see-through value to another
    pub fn fade(&mut self, r: [f32; 4], c: C, a0: f32, a1: f32, down: bool) { self.b.add(WHITE, r, Look { c0: [c[0], c[1], c[2], a0], c1: [c[0], c[1], c[2], a1], down, ..Look::alpha(1.) }); }
    pub fn soft(&mut self, r: [f32; 4], s: f32, c: C, a: f32) { let h = s / 2.; self.b.add(WHITE, [r[0] - h, r[1] - h, r[2] + s, r[3] + s], Look { radius: s, extra: s, ..Look::color([c[0], c[1], c[2], a]) }); }
    pub fn frame(&mut self, r: [f32; 4], t: f32, c: C, a: f32) { let [x, y, w, h] = r; self.r([x - t, y - t, w + 2. * t, t], c, a); self.r([x - t, y + h, w + 2. * t, t], c, a); self.r([x - t, y, t, h], c, a); self.r([x + w, y, t, h], c, a); }
    /// Words; y is the middle of the line. sh = strength of the shadow. Gives back the width.
    pub fn t(&mut self, f: usize, s: &str, x: f32, y: f32, z: f32, c: C, a: f32, sh: f32) -> f32 {
        self.art.font = f; if s.is_empty() || a < 0.004 { return 0.; } let l = self.art.label(self.g, s, z); let r = [x - PAD, y - l.h / 2., l.w, l.h];
        if sh > 0. { self.b.add(l.tex, [r[0] + 1.2, r[1] + 1.4, r[2], r[3]], Look::color([0., 0., 0., a * sh])); } self.b.add(l.tex, r, Look::color([c[0], c[1], c[2], a])); l.w - PAD * 2.
    }
    pub fn wide(&mut self, f: usize, s: &str, z: f32) -> f32 { self.art.font = f; self.art.width(s, z) }
    pub fn fit(&mut self, f: usize, s: &str, z: f32, max: f32) -> String { self.art.font = f; self.art.fit(s, z, max.max(10.)) }
    pub fn tr(&mut self, f: usize, s: &str, x: f32, y: f32, z: f32, c: C, a: f32, sh: f32) { let w = self.wide(f, s, z); self.t(f, s, x - w, y, z, c, a, sh); }
    pub fn tc(&mut self, f: usize, s: &str, x: f32, y: f32, z: f32, c: C, a: f32, sh: f32) { let w = self.wide(f, s, z); self.t(f, s, x - w / 2., y, z, c, a, sh); }
    /// From top to bottom. x = middle of the line, y = start
    pub fn tv(&mut self, f: usize, s: &str, x: f32, y: f32, z: f32, c: C, a: f32) { self.art.font = f; if s.is_empty() || a < 0.004 { return; } let l = self.art.label(self.g, s, z); self.b.add(l.tex, [x - l.h / 2., y - PAD, l.h, l.w], Look { extra: 1., ..Look::color([c[0], c[1], c[2], a]) }); }
    fn glow(&mut self, f: usize, s: &str, x: f32, y: f32, z: f32, c: C, a: f32) { self.art.font = f; if a < 0.004 { return; } let l = self.art.label(self.g, s, z); self.b.add(l.glow, [x - PAD, y - l.h / 2., l.w, l.h], Look { light: true, ..Look::color([c[0], c[1], c[2], a]) }); }
    pub fn lines(&mut self, f: usize, s: &str, x: f32, y: f32, z: f32, max: f32, step: f32, c: C, a: f32, sh: f32) -> f32 { self.art.font = f; let v = self.art.wrap(s, z, max); for (i, l) in v.iter().enumerate() { self.t(f, l, x, y + i as f32 * step, z, c, a, sh); } v.len() as f32 * step }
    /// style: 0 silver, 1 coloured, 2 big. x, y = middle
    pub fn ic(&mut self, n: &'static str, style: u8, x: f32, y: f32, z: f32, c: C, a: f32) { let t = self.art.icon_in(self.g, n, style); self.b.add(t, [x - z / 2., y - z / 2., z, z], Look::color([c[0], c[1], c[2], a])); }
    /// Fills the space with the middle of a picture.
    pub fn crop(&mut self, t: TexId, r: [f32; 4], radius: f32, bright: f32, a: f32) { let (w, h) = self.g.get(t); let (k, q) = (w / h, r[2] / r[3]); let (u, v) = if k > q { ((1. - q / k) / 2., 0.) } else { (0., (1. - k / q) / 2.) }; self.b.add(t, r, Look { radius, uv: [u, v, 1. - u, 1. - v], ..Look::color([bright, bright, bright, a]) }); }
    /// The same picture upside down below itself, fading out.
    fn mirror(&mut self, t: TexId, r: [f32; 4], part: f32, a: f32) { let (w, h) = self.g.get(t); let (k, q) = (w / h, r[2] / r[3]); let (u, v) = if k > q { ((1. - q / k) / 2., 0.) } else { (0., (1. - k / q) / 2.) }; self.b.add(t, [r[0], r[1] + r[3] + 2., r[2], r[3] * part], Look { c0: [1., 1., 1., a], c1: [1., 1., 1., 0.], down: true, uv: [u, 1. - v, 1. - u, 1. - v - part * (1. - 2. * v)], ..Look::alpha(1.) }); }
    pub fn hint(&mut self, n: &'static str, f: usize, s: &str, x: f32, y: f32, z: f32, c: C, a: f32) -> f32 { self.ic(n, 0, x, y, z * 1.42, WHITE3, a); x + z * 1.42 / 2. + 8. + self.t(f, s, x + z * 1.42 / 2. + 8., y, z, c, a, 0.) + z * 1.45 }
}

fn space(t: &str) -> Option<(u64, u64)> { let p: Vec<u16> = t.encode_utf16().chain([0]).collect(); let (mut a, mut b, mut f) = (0, 0, 0); (unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(p.as_ptr(), &mut a, &mut b, &mut f) } != 0).then_some((f, b)) }

impl Menu {
    fn ring(&self) -> bool { matches!(self.dash, 2 | 3 | 6) }
    /// Which icons the buttons have.
    pub(super) fn button(&self, k: char) -> &'static str { let g = matches!(self.dash, 1 | 2 | 6); if self.pad == "ps" { return match k { 'A' => "btnCross", 'B' => "btnCircle", 'X' => "btnSquare", _ => "btnTriangle" }; } match (k, self.dash == 7) { ('A', true) => "oA", ('B', true) => "oB", ('X', true) => "oX", (_, true) => "oY", ('A', _) => if g { "gA" } else { "fA" }, ('B', _) => if g { "gB" } else { "fB" }, ('X', _) => if g { "gX" } else { "fX" }, _ => if g { "gY" } else { "fY" } } }
    pub(super) fn view(&self, l: &List) -> View {
        match &l.items[0].act { Act::TrophyInfo(..) if matches!(self.dash, 1..=6) => View::Grid(if self.dash == 1 { 6 } else { 8 }), Act::Picture(_) if matches!(self.dash, 1..=6) => View::Grid(if self.dash == 1 { 6 } else { 8 }), Act::Play(_) if matches!(self.dash, 4..=6) => View::Covers, _ => View::Rows }
    }
    /// The places of the tiles on a Metro page.
    fn tiles_at(&self, cat: usize) -> Vec<[f32; 4]> {
        let new = self.dash == 5; let n = self.cats[cat].list.items.len();
        let v: Vec<[f32; 4]> = match (self.cats[cat].name, new) {
            ("settings", false) => (0..8).map(|i| [348. + (i % 4) as f32 * 151., 243. + (i / 4) as f32 * 152., 147., 148.]).collect(), ("settings", _) => (0..8).map(|i| [240. + (i % 4) as f32 * 201., 181. + (i / 4) as f32 * 201., 197., 197.]).collect(),
            ("social", false) => vec![[220., 243., 160., 98.], [220., 344., 160., 98.], [220., 445., 160., 98.], [404., 243., 650., 300.]], ("social", _) => vec![[225., 185., 174., 130.], [225., 319., 174., 130.], [225., 453., 174., 130.], [420., 185., 628., 398.]],
            ("home", true) => vec![[225., 185., 174., 130.], [225., 319., 174., 130.], [225., 453., 174., 130.], [404., 185., 465., 264.], [404., 453., 230., 130.], [639., 453., 230., 130.], [874., 185., 174., 130.], [874., 319., 174., 130.], [874., 453., 174., 130.]],
            (_, false) => vec![[241., 243., 198., 148.], [241., 395., 198., 148.], [443., 243., 400., 300.], [847., 243., 196., 148.], [847., 395., 196., 148.]], _ => vec![[240., 181., 197., 197.], [240., 382., 197., 197.], [441., 181., 398., 398.], [843., 181., 197., 197.], [843., 382., 197., 197.]] };
        v.into_iter().take(n).collect()
    }
    fn tab(&mut self, to: usize) {
        if to == self.cat { return; } let n = self.cats.len() as f32; if self.ring() { if to as f32 - self.cat_pos > n / 2. { self.cat_pos += n; } else if self.cat_pos - to as f32 > n / 2. { self.cat_pos -= n; } }
        self.old = None; self.stack.clear(); self.cat = to; self.inside = false; let l = &mut self.cats[to].list; l.pos = l.sel as f32; self.list_a = 0.; self.sounds.push(Snd::Tab);
    }
    fn step(&mut self, by: i32, ring: bool) { let l = self.list(); let n = l.items.len() as i32; let to = l.sel as i32 + by; let to = if ring { if to < 0 { l.pos += n as f32; } else if to >= n { l.pos -= n as f32; } to.rem_euclid(n) } else { to.clamp(0, n - 1) }; if to as usize != l.sel { l.sel = to as usize; self.sounds.push(Snd::Move); } }
    pub(super) fn press_x(&mut self, k: Key, held: bool) -> Option<Do> {
        let (n, top, d) = (self.cats.len(), self.stack.is_empty(), self.dash); let side = top && d == 7 && self.cat > 0 && !self.inside;
        match k {
            Key::TabLeft | Key::TabRight => { let right = k == Key::TabRight; let to = if self.ring() { (self.cat + if right { 1 } else { n - 1 }) % n } else if right { (self.cat + 1).min(n - 1) } else { self.cat.saturating_sub(1) }; self.tab(to); }
            Key::Enter if !held && side => { self.inside = true; self.sounds.push(Snd::Enter); }
            Key::Enter if !held => { let a = self.item().act.clone(); return self.run(a); }
            Key::Back if !held && !top => { self.old = self.stack.pop(); self.page_in = 0.; self.sounds.push(Snd::Back); }
            Key::Back if !held && d == 7 && self.cat > 0 => if self.inside { self.inside = false; self.sounds.push(Snd::Back); } else { self.tab(0); },
            Key::Erase if !held && top && d >= 7 => self.tab((self.cat + 1) % n),
            Key::Options if !held => self.options(),
            Key::Up | Key::Down | Key::Left | Key::Right => {
                let (dx, dy) = match k { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), _ => (0, 1) };
                if !top { let l = self.stack.last().unwrap(); match self.view(l) {
                    View::Rows => if dy != 0 { self.step(dy, false); }, View::Covers => if dx != 0 { self.step(dx, d == 6); },
                    View::Grid(w) => { let (s, m) = (l.sel, l.items.len()); if dx != 0 { if (dx > 0 && s % w < w - 1) || (dx < 0 && s % w > 0) { self.step(dx, false); } } else if dy < 0 { if s >= w { self.step(-(w as i32), false); } } else if s / w < (m - 1) / w { self.step(w as i32, false); } } } return None; }
                match d {
                    1 | 8 => if dy != 0 { self.step(dy, false); } else { let to = self.cat as i32 + dx; if to >= 0 && to < n as i32 { self.tab(to as usize); } },
                    7 if self.cat == 0 => if dx != 0 { self.step(dx, true); } else if dy > 0 && !held { self.tab(1); },
                    7 if side => if dy != 0 { let to = (self.cat as i32 + dy).clamp(1, n as i32 - 1); self.tab(to as usize); } else if dx > 0 && !held { self.inside = true; self.sounds.push(Snd::Move); },
                    7 => if dy != 0 { self.step(dy, false); } else if dx < 0 && !held { self.inside = false; self.sounds.push(Snd::Back); },
                    4 | 5 => {
                        let t = self.tiles_at(self.cat); let s = self.cats[self.cat].list.sel.min(t.len() - 1); let mid = |r: &[f32; 4]| (r[0] + r[2] / 2., r[1] + r[3] / 2.); let me = mid(&t[s]);
                        let best = t.iter().enumerate().filter(|(i, r)| { let m = mid(r); *i != s && if dx != 0 { (m.0 - me.0) * dx as f32 > 20. && r[1] < t[s][1] + t[s][3] && r[1] + r[3] > t[s][1] } else { (m.1 - me.1) * dy as f32 > 20. && r[0] < t[s][0] + t[s][2] && r[0] + r[2] > t[s][0] } })
                            .min_by(|a, b| { let f = |r: &[f32; 4]| { let m = mid(r); if dx != 0 { (m.0 - me.0).abs() * 4. + (r[1] - t[s][1]).abs() } else { (m.1 - me.1).abs() * 4. + (r[0] - t[s][0]).abs() } }; f(a.1).total_cmp(&f(b.1)) }).map(|x| x.0);
                        if let Some(b) = best { let l = self.list(); l.sel = b; self.sounds.push(Snd::Move); }
                        else if dx != 0 { let to = self.cat as i32 + dx; if to >= 0 && to < n as i32 { self.tab(to as usize); // go on at the same height of the next page
                            let t2 = self.tiles_at(self.cat); let b = t2.iter().enumerate().min_by(|a, b| { let f = |r: &[f32; 4]| (r[0] * dx as f32) * 10. + (mid(r).1 - me.1).abs(); f(a.1).total_cmp(&f(b.1)) }).map_or(0, |x| x.0); let l = self.list(); l.sel = b; l.pos = b as f32; } }
                    }
                    _ => if dx != 0 { self.step(dx, false); } else { let to = (self.cat as i32 - dy).rem_euclid(n as i32); self.tab(to as usize); },
                }
            }
            _ => {}
        }
        None
    }

    /// Words about an entry: heading, facts and a sentence.
    pub(super) fn about(&self, it: &Item) -> (String, Vec<(&'static str, String)>, String) {
        let c24 = self.cfg.clock24; let g = &self.lib.games;
        match &it.act {
            Act::Play(i) | Act::Start(i) => { let x = &g[*i]; let p = x.points(); let mut r = vec![]; if p.3 > 0 { r.push(("Gamerscore", format!("{} / {}", p.0, p.1))); r.push(("Achievements", format!("{} / {}", p.2, p.3))); }
                r.push(("Last Played", if x.played == 0 { "Never".into() } else { date(x.played, c24).split("  ").next().unwrap_or("").to_string() })); if let Some(t) = self.cfg.played.get(&x.time_key()) { r.push(("Time Played", spent(*t).replace("Less than a minute", "0 min"))); } r.push(("Size", size(x.size))); (x.name.clone(), r, String::new()) }
            Act::SaveInfo(i, k) => { let s = &g[*i].saves[*k]; (it.title.clone(), vec![("Game", g[*i].name.clone()), ("Changed", date(s.when, c24)), ("Size", size(s.size))], "Press Y to copy it to a USB drive, make a backup copy and more.".into()) }
            Act::TrophyInfo(i, k) => { let a = &g[*i].achievements[*k]; (a.name.clone(), vec![("Gamerscore", a.score.to_string()), ("Earned", if a.done { earned(a.when, c24, a.day) } else if g[*i].nameless() { "Not known".into() } else { "Not yet".into() })], if a.done { a.text.clone() } else if g[*i].nameless() { format!("Your Xbox profile has {} of these, but does not say publicly which ones.", g[*i].points().2) } else { String::new() }) }
            Act::XboxGame(i) => { let x = &self.lib.xbox.games[*i]; (x.name.clone(), vec![("Gamerscore", format!("{} / {}", x.score, x.max)), ("Achievements", format!("{} / {}", x.unlocked, x.all.max(x.unlocked))), ("Last Played", x.last.clone())], format!("Copied from your Xbox profile on {}.", self.lib.xbox.copied)) }
            Act::Setting(Set::Dash) => (it.title.clone(), vec![("Now", it.sub.clone())], "Choose how this menu looks. All of them have the same games, saves and settings.".into()),
            Act::Setting(s) => (it.title.clone(), vec![("Current Setting", it.sub.clone())], match s { Set::Backups => "After every game, a copy of each changed save is kept. Get one back with Y on the save, then Restore a Backup.", Set::Order => "Which game comes first in the list. Favorites are always at the top.", Set::Music => "How loud the music of the menu is. The real Xbox 360 menus had none.", Set::Sounds => "How loud the sounds of the menu are.", Set::Cheats => "Lets you open the cheat menu in a game with Back and D-pad up.", Set::Clock => "Shows the time with 12 or with 24 hours.", Set::Window => "Crossbar and its games fill the screen, or stay in a window. F11 changes it at any time.", Set::Intro => "Plays the opening animation when Crossbar starts.", Set::Updates => "Gets new versions of Crossbar and better settings for your games by itself.", _ => "" }.into()),
            Act::Load(i) => (it.title.clone(), vec![], if *i == usize::MAX { format!("Copies every new game to this PC.  {}", it.sub) } else { it.sub.clone() }),
            _ => { let n = g.len(); let t = match it.id.as_str() { "games" if n == 0 => "You have no games on this PC yet. Select this option to add your own .iso files, or drop them onto this window.".into(), "games" => format!("You have {n} {} on this PC. Select this option to play a game now.", if n == 1 { "game" } else { "games" }), "achievements" => "See what you have achieved in your games.".into(), "saves" => "See your saved games, copy them to a USB drive and make backup copies.".into(), "usb" => match &self.loading { Some(l) => format!("Loading {}: {:.0}%", l.name, (l.bar * 100.).floor()), None => "Load games from a USB drive and copy saves in both directions. Your Xbox 360 can install its discs to one.".into() }, "add" | "none" => "Add .iso files of your own games from any drive.".into(), "check" => format!("You have version {}. Press to look for a new one.", env!("CARGO_PKG_VERSION")),
                "discord" => "Opens the Discord server of Crossbar in your browser. Ask questions, report problems and share ideas there.".into(), "name" => "Change your gamertag.".into(), "picture" => "Choose the picture everyone sees next to your name.".into(), "motto" => "Say something about yourself in a few words.".into(), "info" if it.act == Act::Profile => "See your games, achievements and the time you played.".into(), "info" | "xbox" => "See the games and gamerscore of your real Xbox profile.".into(), "close" => "Close Crossbar and go back to Windows.".into(), "settings" => "Change the dashboard, sounds, clock and more.".into(), "pads" => "Choose what every button does, set dead zones for the sticks and the strength of the vibration. Every game can have its own.".into(), "setup" => "Opens the questions from the first start again.".into(), _ => it.sub.clone() }; (it.title.clone(), vec![], t) }
        }
    }
    pub(super) fn score(&self) -> (u32, u32, usize) { let mut ids = vec![]; let (mut s, mut n) = (0, 0); for g in &self.lib.games { if ids.contains(&g.id) { continue; } ids.push(g.id); let p = g.points(); s += p.0; n += p.2; }
        for x in &self.lib.xbox.games { if !u32::from_str_radix(&x.id, 16).is_ok_and(|i| ids.contains(&i)) { s += x.score; n += x.unlocked; } } (s, 0, n) }
    pub(super) fn badge(&self, d: &mut D, i: usize, k: usize) -> Option<TexId> { self.badge_of(d.g, Pic::Badge(i, k)) }
    /// Badges are read only when they are shown for the first time.
    pub(super) fn badge_of(&self, g: &mut Gfx, p: Pic) -> Option<TexId> {
        let (id, name, png) = match p { Pic::Badge(i, k) => { let g = self.lib.games.get(i)?; let a = g.achievements.get(k)?; (g.id, &a.name, &a.badge) } Pic::Online(i) => { let e = self.lib.xbox.games.get(i)?.earned.first()?; (0, &e.name, &e.png) } _ => return None };
        if png.is_empty() { return None; } let key = (id, name.clone()); if let Some(t) = self.badges.borrow().get(&key) { return (*t != WHITE).then_some(*t); }
        let t = crate::profile::decode(png).map_or(WHITE, |i| g.load(&i, true)); self.badges.borrow_mut().insert(key, t); (t != WHITE).then_some(t)
    }
    fn cover(&self, i: usize) -> Option<(TexId, TexId)> { self.covers.get(i).copied().flatten() }
    /// Any picture into a place; icons get the colour.
    pub(super) fn thumb(&self, d: &mut D, p: Pic, r: [f32; 4], radius: f32, col: C, a: f32) {
        let own = match p { Pic::Me => self.me, Pic::Tile(i) => self.tiles.get(i).map(|t| t.1), Pic::Cover(i) => self.cover(i).map(|c| c.0), p => self.badge_of(d.g, p) };
        if let Some(t) = own { d.crop(t, r, radius, 1., a); return; } let z = r[2].min(r[3]) * 0.72; let n = match p { Pic::Icon(n) => n, Pic::Cover(_) | Pic::Online(_) => "disc", Pic::Badge(..) => "gold", _ => "user" }; d.ic(n, 1, r[0] + r[2] / 2., r[1] + r[3] / 2., z, col, a);
    }
    /// A game's box like it stood in the shop: green strip on top, art below.
    pub(super) fn case(&self, d: &mut D, i: usize, r: [f32; 4], a: f32, dark: f32) {
        let k = r[3] / 325.; let b = 1. - dark; d.r([r[0] - 2. * k, r[1] - 2. * k, r[2] + 4. * k, r[3] + 4. * k], [0.36 * b, 0.66 * b, 0.12 * b], a); let top = 27. * k; d.v([r[0], r[1], r[2], top], [0.93 * b, 0.95 * b, 0.93 * b], [0.74 * b, 0.77 * b, 0.74 * b], a, 0.); d.v([r[0] + r[2] * 0.72, r[1], r[2] * 0.28, top], [0.55 * b, 0.82 * b, 0.16 * b], [0.30 * b, 0.58 * b, 0.06 * b], a, 0.);
        d.ic("orb", 0, r[0] + 16. * k, r[1] + top / 2., 19. * k, [b; 3], a); let x = r[0] + 30. * k; let x = x + d.t(2, "XBOX", x, r[1] + top / 2., 13. * k, [0.33 * b, 0.55 * b, 0.10 * b], a, 0.) + 3. * k; if !self.lib.games.get(i).is_some_and(|g| g.old) { d.t(3, "360", x, r[1] + top / 2., 13. * k, [0.35 * b; 3], a, 0.); }
        let q = [r[0], r[1] + top, r[2], r[3] - top]; match self.cover(i) { Some((t, _)) => d.crop(t, q, 0., b, a), None => { d.v(q, [0.24 * b; 3], [0.08 * b; 3], a, 0.); let z = 27. * k; d.art.font = 2; let v = d.art.wrap(&self.lib.games[i].name, z, q[2] - 20. * k); for (n, l) in v.iter().take(4).enumerate() { let l = d.fit(2, l, z, q[2] - 14. * k); d.tc(2, &l, q[0] + q[2] / 2., q[1] + 46. * k + n as f32 * 34. * k, z, [0.92 * b; 3], a, 0.); } d.ic("disc", 1, q[0] + q[2] / 2., q[1] + q[3] * 0.78, 58. * k, [0.55 * b; 3], a); } }
        d.fade([r[0], r[1], r[2] * 0.05, r[3]], WHITE3, 0.30 * a * b, 0., false);
    }

    pub(super) fn rows(&self, d: &mut D, l: &List, s: Rows, focus: f32, a: f32) {
        let n = l.items.len() as f32; let first = (l.pos - (s.n - 1.) / 2.).clamp(0., (n - s.n).max(0.)); let f = if matches!(self.dash, 1 | 2 | 6) { 1 } else { 2 }; let big = s.h > 58.; let z = if big { 21. } else { (s.h * 0.46).min(22.) };
        for (i, it) in l.items.iter().enumerate() {
            let k = i as f32 - first; let al = a * ((k + 1.).min(s.n - k) * 1.0).clamp(0., 1.); if al < 0.004 { continue; } let y = s.y + k * s.h; let m = y + s.h / 2.; let on = (1. - (i as f32 - l.pos).abs()).max(0.) * focus; let sel = (i == l.sel) as u8 as f32 * focus;
            let (x, w) = (s.x, s.w);
            let ink = match s.kind {
                1 => { d.r([x, y + s.h - 1.5, w, 1.6], BLACK, 0.42 * al); d.r([x, y + s.h, w, 1.], WHITE3, 0.22 * al); if on > 0. { d.fade([x, y + 1., w * 0.42, s.h - 3.], WHITE3, 0.02 * al * on, 0.80 * al * on, false); d.fade([x + w * 0.42, y + 1., w * 0.58, s.h - 3.], WHITE3, 0.80 * al * on, 0.52 * al * on, false); } c(0x141a14) }
                2 => { d.r([x + 4., y + s.h - 1., w - 8., 1.], WHITE3, 0.16 * al); if on > 0. { d.v([x - 6., y + 1., w + 12., s.h - 2.], c(0xa9d566), c(0x5f9a12), al * on, 3.); d.v([x - 4., y + s.h * 0.34, w + 8., s.h * 0.62], c(0x3f7a04), c(0x86bb34), 0.85 * al * on, 3.); } shade(c(0xb6c0c6), WHITE3, sel) }
                7 => { if on > 0. { d.r([x - 10., y + 1., w + 20., s.h - 2.], c(0x2ff2a8), al * on); } shade(c(0x1c1c1c), WHITE3, sel) }
                k => { d.r([x, y + s.h - 1., w, 1.2], c(0x8f9696), 0.75 * al); if on > 0. { let (t, u) = if k == 5 { (c(0x17a817), c(0x109410)) } else { (c(0x5fae08), c(0x3f8204)) }; d.v([x, y, w, s.h], t, u, al * on, 0.); } shade(c(0x26292b), WHITE3, sel) }
            };
            let dim = if it.act == Act::None { 0.55 } else { 1. }; let mut tx = x + 16.;
            let small = !matches!(it.pic, Pic::Icon(_)); if it.pic == Pic::Icon("none") {} else if small || big { let q = s.h - 8.; self.thumb(d, it.pic, [x + 9., y + 4., q, q], 0., ink, al * dim); tx = x + q + 20.; } else if s.kind != 3 && s.kind != 5 || it.id == "snap" || (matches!(it.act, Act::Open | Act::Usb | Act::Browse(_) | Act::Resume | Act::CheatsNow) || matches!(&it.act, Act::Ask(a) if **a == Act::Leave)) { self.thumb(d, it.pic, [x + 8., m - 17., 34., 34.], 0., ink, al * dim * 0.92); tx = x + 52.; }
            let right = x + w - 14.; let val = if s.value || big { it.sub.clone() } else { String::new() };
            if big { let t = d.fit(f, &it.title, z, right - tx); d.t(f, &t, tx, m - 14., z, ink, al * dim, 0.); let t = d.fit(f, &val, 17., right - tx); d.t(f, &t, tx, m + 15., 17., ink, al * 0.72, 0.); }
            else { let vw = if val.is_empty() { 0. } else { let v = d.fit(f, &val, z * 0.9, w * 0.55); let vw = d.wide(f, &v, z * 0.9); d.t(f, &v, right - vw, m, z * 0.9, ink, al * 0.8, 0.); vw + 16. }; let t = d.fit(f, &it.title, z, right - tx - vw); d.t(f, &t, tx, m, z, ink, al * dim, 0.); }
        }
    }
    pub(super) fn count(&self, l: &List) -> String { format!("{} of {}", l.sel + 1, l.items.len()) }
    /// Facts about the chosen entry.
    fn facts(&self, d: &mut D, it: &Item, x: f32, y: f32, w: f32, ink: C, a: f32) {
        let f = if matches!(self.dash, 1 | 2 | 6) { 1 } else { 2 }; let (t, rows, text) = self.about(it); let mut y = y;
        if let Pic::Cover(i) = it.pic { if let Some((c, _)) = self.cover(i) { let ww = (w * 0.86).min(330.); d.crop(c, [x, y - 16., ww, ww * 320. / 420.], 0., 1., a); y += ww * 320. / 420. + 12.; } }
        for l in { d.art.font = f; d.art.wrap(&t, 24., w) }.iter().take(2) { d.t(f, l, x, y, 24., ink, a, 0.); y += 31.; } y += 4.;
        for (k, v) in &rows { d.t(f, k, x, y, 18., ink, a * 0.72, 0.); let kw = d.wide(f, k, 18.); let v2 = d.fit(f, v, 18., w - 8.); let vw = d.wide(f, &v2, 18.); if kw + vw + 14. > w { y += 24.; d.t(f, &v2, x + 8., y, 18., ink, a, 0.); } else { d.tr(f, &v2, x + w, y, 18., ink, a, 0.); } y += 28.; }
        if !text.is_empty() { if !rows.is_empty() { y += 10.; } d.lines(f, &text, x, y, 19., w, 28., ink, a * 0.9, 0.); }
    }
    /// Achievements or pictures side by side.
    fn grid(&self, d: &mut D, l: &List, cols: usize, x: f32, y: f32, step: f32, cell: f32, vis: f32, a: f32) {
        let rows = l.items.len().div_ceil(cols) as f32; let row = l.pos / cols as f32; let first = (row.floor().min((l.sel / cols) as f32) - (vis - 1.) / 2.).ceil().clamp(0., (rows - vis).max(0.)); let _ = row;
        for (i, it) in l.items.iter().enumerate() {
            let r = (i / cols) as f32 - first; if r < 0. || r >= vis { continue; } let (px, py) = (x + (i % cols) as f32 * step, y + r * step); let q = [px, py, cell, cell]; let on = i == l.sel;
            match self.dash { 1 => { d.v([px - 4., py - 4., cell + 8., cell + 8.], if on { WHITE3 } else { c(0xd8e8d0) }, if on { c(0xf4ffe8) } else { c(0x708868) }, a * if on { 1. } else { 0.55 }, 9.); d.v([px, py, cell, cell], [0.1, 0.28, 0.08], [0.2, 0.42, 0.16], a * 0.55, 6.); }
                _ => if on { let t = if self.dash == 5 { c(0x17a817) } else { c(0x55a006) }; d.r([px - (step - cell) / 2. + 1., py - (step - cell) / 2. + 1., step - 2., step - 2.], t, a); } }
            let inn = if self.dash == 1 { 7. } else { 4. }; let q = [q[0] + inn, q[1] + inn, cell - 2. * inn, cell - 2. * inn];
            if let Act::TrophyInfo(g, k) = it.act { match self.badge(d, g, k) { Some(t) => d.crop(t, q, 0., 1., a), None => { let done = self.lib.games[g].achievements[k].done; let ink = if self.dash == 2 || self.dash == 6 { c(0x93a0a8) } else { WHITE3 }; if self.dash > 2 && !on { d.ic("tlock", 1, px + cell / 2. + 1., py + cell / 2. + 1., cell * 0.86, BLACK, a * 0.25); } d.ic(if done { "trophies" } else { "tlock" }, 1, px + cell / 2., py + cell / 2., cell * 0.86, ink, a * if on { 1. } else { 0.85 }); } } }
            else { self.thumb(d, it.pic, q, 0., WHITE3, a); }
        }
    }
    pub(super) fn gamercard(&self, d: &mut D, x: f32, y: f32, w: f32, f: usize, a: f32) {
        let (s, _, n) = self.score(); let k = w / 389.; let h = 140. * k; let tag = if self.lib.gamertag.is_empty() { "Player" } else { &self.lib.gamertag };
        d.v([x - 2., y - 2., w + 4., h + 4.], WHITE3, c(0xe8e8e0), a * 0.75, 10. * k); d.v([x, y, w, h], [0.90, 0.92, 0.90], WHITE3, a * 0.80, 8. * k); d.fade([x, y + 3., w, 32. * k], c(0x6a6a66), a * 0.50, a * 0.08, false);
        d.t(f, tag, x + 13. * k, y + 18. * k, 25. * k, c(0x161616), a, 0.); let q = [x + 14. * k, y + 48. * k, 80. * k, 80. * k]; d.r([q[0] - 2., q[1] - 2., q[2] + 4., q[3] + 4.], c(0x4a5a30), a); self.thumb(d, if self.me.is_some() { Pic::Me } else { Pic::Icon("user") }, q, 0., c(0x203010), a);
        for (i, (t, v)) in [("Games", self.lib.games.len().to_string()), ("amerscore", s.to_string()), ("Achievements", n.to_string())].iter().enumerate() { let yy = y + (52. + i as f32 * 31.7) * k; let mut tx = x + 106. * k; if i == 1 { d.ic("score", 1, tx + 12. * k, yy, 27. * k, c(0x101010), a); tx += 27. * k; } d.t(f, t, tx, yy, 23. * k, c(0x161616), a, 0.); d.tr(f, v, x + w - 13. * k, yy, 23. * k, c(0x161616), a, 0.); }
    }

    // ---- 2005 ----
    fn blade_places(&self, w: f32) -> ([f32; 4], [f32; 4]) {
        let (cp, d1, d2) = (self.cat_pos, self.depth.min(1.), (self.depth - 1.).clamp(0., 1.)); let o = w - 1280.;
        let x = std::array::from_fn(|i| { let i = i as f32; let l = 78. + 52. * i - 52. * cp * d1 - 185. * d2; let r = o + 1189. - 59. * (4. - i) * (1. - d1) + 185. * d2; mix(r, l, (cp - i + 1.).clamp(0., 1.)) }); (x, [o + 1189. + 185. * d2, 70. - 185. * d2, 0., 0.])
    }
    fn draw_blades(&self, d: &mut D, w: f32, m: f32) {
        let (bx, _) = self.blade_places(w); let side = |x: f32| ((x - 200.) / (w - 400.)).clamp(0., 1.);
        for (i, cat) in self.cats.iter().enumerate() { let act = (1. - (i as f32 - self.cat_pos).abs()).clamp(0., 1.); let right = side(bx[i]) > 0.5; let top = mix(if right { 137. + 10. * (i as f32 - 1.) } else { 129. }, 105., act); let y = top + 74.; let v = (y - 360.) / 360.; let x = bx[i] + mix(23., -20., side(bx[i])) * (1. - v * v) + if right { 23. } else { 28. };
            if x > -30. && x < w + 30. && !(right && self.depth > 0.6) { d.tv(1, &cat.name.to_lowercase(), x, top + 27., 28., shade(c(0x565b58), c(0x1c2418), act), m); } }
        let k = m * ease((self.list_a - 0.25) / 0.75); if k < 0.004 { return; } let o = w - 1280.; let top = self.stack.is_empty(); let ink = c(0x141a14);
        let l = self.stack.last().unwrap_or(&self.cats[self.cat].list); let it = &l.items[l.sel]; let ox = if top { 55. * self.cat as f32 } else { 0. };
        let title = if top { self.cats[self.cat].name.to_string() } else { let up = if self.stack.len() > 1 { &self.stack[self.stack.len() - 2] } else { &self.cats[self.cat].list }; up.items[up.sel].title.clone() };
        d.t(1, &title, 180. + ox, 62., 27., WHITE3, k, 0.35); let right = if top { 952. + ox + o } else { 1113. + o };
        if top {
            self.gamercard(d, 170. + ox, 94., 389., 1, k); let x = 177. + ox; d.r([x, 243., 378., 1.6], BLACK, 0.42 * k); let tray = matches!(l.items.last().map(|i| &i.act), Some(Act::Play(_))); let n = l.items.len() - tray as usize; let rows = List { items: l.items[..n].to_vec(), sel: l.sel, pos: l.pos }; let on = if l.sel < n { 1. } else { 0. };
            self.rows(d, &rows, Rows { x, y: 245., w: 378., h: 49., n: 5.4, kind: 1, value: false }, on, k);
            if on > 0. { let y = 245. + l.pos * 49.; d.r([x + 379., 262., 2., (y - 262.).max(0.)], BLACK, 0.45 * k); d.fade([x + 379., y + 47., 2., (500. - y - 47.).max(0.)], BLACK, 0.45 * k, 0., true); d.r([x + 381., 262., 1.2, (y - 262.).max(0.)], WHITE3, 0.35 * k); }
            if tray { let p = l.items.last().unwrap(); let on = if l.sel >= n { 1. } else { 0. }; d.v([183. + ox, 525., 768. + o, 46.], BLACK, WHITE3, 0.34 * k, 23.); d.v([184.5 + ox, 526.5, 765. + o, 43.], self.blade_light(), self.blade_light(), k * 0.55, 21.5); if on > 0. { d.b.add(WHITE, [186. + ox, 527., 764. + o, 42.], Look { c0: [1., 1., 1., 0.02 * k], c1: [1., 1., 1., 0.92 * k], radius: 21., ..Look::alpha(1.) }); }
                d.v([170. + ox, 510., 75., 75.], [0.3; 3], WHITE3, 0.40 * k, 37.5); d.v([173. + ox, 513., 69., 69.], self.blade_light(), self.blade_light(), 0.80 * k, 34.5); d.v([186. + ox, 526., 43., 43.], [0.25; 3], WHITE3, 0.35 * k, 21.5); d.ic("play", 1, 207.5 + ox, 547.5, 30., ink, 0.55 * k); let t = d.fit(1, &p.title, 24., 640. + o); d.t(1, &t, 260. + ox, 547., 24., ink, k, 0.); }
            let cx = 766. + ox + o / 2.; d.ic("orb", 2, cx, 128., 74., WHITE3, k); let a = d.wide(1, "CROSSBAR", 27.); let b = d.wide(3, " 360", 27.); let xx = cx - (a + b) / 2.; d.t(1, "CROSSBAR", xx, 188., 27., c(0x5f9a10), k * 0.95, 0.25); d.t(3, " 360", xx + a, 188., 27., c(0x5c605c), k, 0.2);
            d.fade([cx - 170., 241., 170., 1.6], BLACK, 0., 0.35 * k, false); d.fade([cx, 241., 170., 1.6], BLACK, 0.35 * k, 0., false);
            let (t, rows, text) = self.about(it); let x = 585. + ox; let wide = right - x - 4.; if let (Act::Play(i), true) = (&it.act, l.sel >= n) { if let Some((c, _)) = self.cover(*i) { d.v([x - 3., 256., 256., 196.], WHITE3, [0.5; 3], 0.6 * k, 4.); d.crop(c, [x, 259., 250., 190.], 2., 1., k); } let mut y = 474.; for (a, b) in rows.iter().take(2) { d.t(1, a, x, y, 19., ink, k, 0.); d.tr(1, b, x + 250., y, 19., ink, k, 0.); y += 27.; } }
            else { let t = d.fit(1, &t, 25., wide); d.t(1, &t, x, 268., 25., ink, k, 0.); let mut y = 306.; for (a, b) in &rows { d.t(1, a, x, y, 22., ink, k * 0.8, 0.); y += 31.; let b = d.fit(1, b, 22., wide - 10.); d.t(1, &b, x + 10., y, 22., ink, k, 0.); y += 36.; } d.lines(1, &text, x, y, 23., wide, 33., ink, k, 0.); }
        } else {
            match self.view(l) {
                View::Grid(n) => { let (h, f, s) = (it.title.clone(), self.about(it).1, self.about(it).2); d.v([348., 94., right - 336., 92.], BLACK, BLACK, 0.40 * k, 8.); d.v([350., 96., right - 340., 88.], self.blade_light(), self.blade_light(), 0.75 * k, 7.); let t = d.fit(1, &h, 23., right - 620.); d.t(1, &t, 366., 119., 23., ink, k, 0.); if let Some(v) = f.first() { d.tr(1, &v.1, right - 26., 119., 23., ink, k, 0.); d.ic("score", 1, right - 8., 119., 22., ink, k); } if !s.is_empty() || f.len() > 1 { let t = if s.is_empty() { format!("Earned: {}", f[1].1) } else { s }; let t = d.fit(1, &t, 19., right - 380.); d.t(1, &t, 366., 155., 19., ink, k * 0.85, 0.); }
                    let up = if self.stack.len() > 1 { &self.stack[self.stack.len() - 2] } else { &self.cats[self.cat].list }; let p = up.items[up.sel].pic; d.fade([176., 212., 170., 92.], WHITE3, 0.05 * k, 0.6 * k, false); self.thumb(d, p, [225., 218., 80., 80.], 4., ink, k); d.r([176., 210., 170., 1.6], BLACK, 0.4 * k); d.r([176., 304., 170., 1.6], BLACK, 0.4 * k); d.fade([346., 306., 1.6, 250.], BLACK, 0.45 * k, 0., true);
                    self.grid(d, l, n, 376., 214., 118., 88., 3., k); d.tr(1, &self.count(l), right, 580., 19., ink, k * 0.8, 0.); }
                _ => { let big = l.items.iter().any(|i| matches!(i.pic, Pic::Cover(_) | Pic::Tile(_))); let h = if big { 72. } else { 49. }; let n = if big { 6. } else { 9. }; self.rows(d, l, Rows { x: 167., y: 100., w: 478., h, n, kind: 1, value: false }, 1., k); let y = 100. + (l.pos - (l.pos - (n - 1.) / 2.).clamp(0., (l.items.len() as f32 - n).max(0.))) * h; d.r([646., 100., 2., (y - 100.).max(0.)], BLACK, 0.45 * k); d.fade([646., y + h - 2., 2., (570. - y - h).max(0.)], BLACK, 0.45 * k, 0.05 * k, true);
                    d.v([664., 100., right - 640., 472.], BLACK, BLACK, 0.35 * k, 9.); d.v([666., 102., right - 644., 468.], self.blade_light(), self.blade_light(), 0.80 * k, 8.); d.v([666., 102., right - 644., 468.], WHITE3, WHITE3, 0.10 * k, 8.); self.facts(d, it, 684., 134., right - 684., ink, k); if l.items.len() > n as usize { d.tr(1, &self.count(l), 640., 584., 18., ink, k * 0.8, 0.); } }
            }
        }
        // the four buttons, grey when they do nothing
        let lx = if top { 180. + ox } else { 173. }; let y_on = !it.options.is_empty(); d.ic(if y_on { self.button('Y') } else { "nY" }, 0, lx + 20., 617., 29., WHITE3, k * if y_on { 1. } else { 0.8 }); if y_on { d.t(1, "Options", lx + 42., 617., 23., WHITE3, k, 0.3); } d.ic("nX", 0, lx, 648., 29., WHITE3, k * 0.8);
        d.ic(if top { "nB" } else { self.button('B') }, 0, right - 20., 617., 29., WHITE3, k * if top { 0.8 } else { 1. }); if !top { d.tr(1, "Back", right - 42., 617., 23., WHITE3, k, 0.3); } d.ic(self.button('A'), 0, right, 648., 31., WHITE3, k); d.tr(1, "Select", right - 21., 648., 23., WHITE3, k, 0.3);
    }
    fn blade_light(&self) -> C { [c(0xf6b840), c(0x7cf05c), c(0x62acf4), c(0xaa78f2)][self.cat.min(3)] }

    // ---- 2008, 2010 and Freestyle: channels and cards ----
    fn card(&self, d: &mut D, it: &Item, r: [f32; 4], z: f32, a: f32) {
        let [x, y, w, h] = r; let f = if self.dash == 3 { 2 } else { 1 }; let art = if let Pic::Cover(i) = it.pic { self.cover(i) } else { None }; let id = it.id.as_str();
        match self.dash {
            2 => { d.v([x - 1.5, y - 1.5, w + 3., h + 3.], c(0xc4e03a), c(0x3b5c0a), a, 6. * z); d.v(r, c(0xbad42e), c(0x7ea81c), a, 5. * z); d.fade([x + 2., y + h * 0.50, w - 4., h * 0.5 - 2.], c(0x1f3a02), 0., 0.92 * a, true); d.fade([x + 2., y + 2., w - 4., h * 0.28], WHITE3, 0.20 * a, 0., true); }
            3 => { let k = h * 0.622; d.v([x, y, w, k], c(0x4d7cae), c(0xc3d5e2), a, 0.); d.fade([x, y, w * 0.7, k], WHITE3, 0.10 * a, 0., false); d.v([x, y + k, w, h - k], c(0x6ec507), c(0x459b04), a, 0.); let t = d.art.icon_in(d.g, "swoosh", 2); d.b.add(t, [x + w * 0.70, y + k, w * 0.30, h - k], Look::alpha(a)); }
            _ => { d.v([x - 1.5, y - 1.5, w + 3., h + 3.], [0.5, 0.7, 0.95], [0.1, 0.06, 0.0], a, 0.); let t = d.art.icon_in(d.g, "slash", 2); d.b.add(t, r, Look::alpha(a)); d.fade([x, y + h * 0.55, w, h * 0.45], BLACK, 0., 0.88 * a, true); d.fade([x, y, w, h * 0.3], WHITE3, 0.18 * a, 0., true); } }
        let label = |d: &mut D, t: &str, s: &str, dark: bool| { let ink = if dark { c(0x20242a) } else { WHITE3 }; let (ty, sy) = if self.dash == 3 { (h * 0.715, h * 0.80) } else { (h - 54. * z, h - 25. * z) }; let px = x + if self.dash == 3 { 20. } else { 17. } * z; let max = w - 34. * z; let t = d.fit(f, t, 21. * z, max); let one = s.is_empty() && self.dash != 3; d.t(f, &t, px, y + if one { h - 34. * z } else { ty }, 21. * z, ink, a, if dark { 0. } else { 0.3 });
            if self.dash == 3 { d.art.font = f; let v = d.art.wrap(s, 18. * z, max); for (i, l) in v.iter().take(2).enumerate() { d.t(f, l, px, y + sy + i as f32 * 23. * z, 18. * z, ink, a * 0.68, 0.); } } else { let s = d.fit(f, s, 17. * z, max); d.t(f, &s, px, y + sy, 17. * z, ink, a * 0.72, 0.); } };
        if let Some((t, _)) = art { d.crop(t, r, if self.dash == 2 { 5. * z } else { 0. }, 1., a); d.fade([x, y + h * 0.62, w, h * 0.38], BLACK, 0., 0.82 * a, true); let now = id.starts_with("play:"); let t = it.title.clone(); let s = if now { "" } else { &it.sub }; let px = x + 18. * z; let max = w - if now { 108. } else { 36. } * z; let t = d.fit(f, &t, 21. * z, max); d.t(f, &t, px, y + h - if s.is_empty() { 42. } else { 56. } * z, 21. * z, WHITE3, a, 0.4); let s = d.fit(f, s, 16. * z, max); d.t(f, &s, px, y + h - 27. * z, 16. * z, WHITE3, a * 0.75, 0.);
            if now { let q = [x + w - 70. * z, y + h - 70. * z, 54. * z, 54. * z]; if self.dash == 3 { d.ic("disc", 1, q[0] + q[2] / 2., q[1] + q[3] / 2., 60. * z, WHITE3, a); } else { d.v(q, c(0xb8d63a), c(0x74a010), a, 3.); d.ic("disc", 1, q[0] + q[2] / 2., q[1] + q[3] / 2., 46. * z, WHITE3, a); } } return; }
        if id == "info" && self.dash != 6 { // the player's own card
            let (s, _, _) = self.score(); let tag = self.lib.gamertag.clone(); if self.dash == 3 { d.v(r, c(0xf6f8f8), c(0xd4dada), a, 0.); let t = d.art.icon_in(d.g, "swoosh", 2); d.v([x, y + h * 0.80, w, h * 0.2], c(0xe6ebea), c(0xc3caca), a, 0.); let _ = t; } let ink = if self.dash == 3 { c(0x23272b) } else { WHITE3 };
            let tw = d.fit(f, &tag, 25. * z, w - 190. * z); d.t(f, &tw, x + 18. * z, y + 40. * z, 25. * z, ink, a, 0.); let sw = d.t(f, &s.to_string(), x + 18. * z, y + 73. * z, 19. * z, ink, a * 0.8, 0.); d.ic("score", 1, x + 18. * z + sw + 13. * z, y + 73. * z, 19. * z, ink, a * 0.8);
            d.t(f, "Latest Games", x + 18. * z, y + 154. * z, 16. * z, ink, a * 0.6, 0.); for (i, g) in self.lib.games.iter().take(3).enumerate() { let _ = g; self.thumb(d, Pic::Cover(i), [x + (18. + i as f32 * 62.) * z, y + 170. * z, 54. * z, 54. * z], 0., ink, a); }
            let m = 150. * z; self.thumb(d, if self.me.is_some() { Pic::Me } else { Pic::Icon("user") }, [x + w - m - 18. * z, y + 30. * z, m, m], 0., ink, a); d.t(f, "Gamer Profile", x + 18. * z, y + h - 50. * z, 20. * z, ink, a, 0.); let mo = d.fit(f, if self.cfg.motto.is_empty() { "Signed in" } else { &self.cfg.motto }, 16. * z, w - 36. * z); d.t(f, &mo, x + 18. * z, y + h - 24. * z, 16. * z, ink, a * 0.65, 0.); return; }
        if id == "games" && self.lib.games.len() > 1 && self.cover(0).is_some() { // a few boxes side by side
            let n = self.lib.games.len().min(3); let cw = 92. * z; let gap = 12. * z; let all = n as f32 * cw + (n - 1) as f32 * gap; for i in 0..n { let q = [x + (w - all) / 2. + i as f32 * (cw + gap), y + 42. * z, cw, 128. * z]; d.soft([q[0], q[1] + 4., q[2], q[3]], 16. * z, BLACK, 0.5 * a); self.case(d, i, q, a, 0.); } }
        else { let q = if self.dash == 3 { (h * 0.311, 116.) } else { (h * 0.40, 132.) }; let n = match it.pic { Pic::Icon(n) => n, _ => "disc" }; if self.dash == 3 { d.ic(n, 1, x + w / 2. + 2., y + q.0 + 3., q.1 * z, c(0x284a6a), a * 0.35); d.ic(n, 1, x + w / 2., y + q.0, q.1 * z, WHITE3, a); } else { d.ic(n, 0, x + w / 2., y + q.0, q.1 * z, WHITE3, a); } }
        let s = if self.dash == 3 { self.about(it).2 } else { it.sub.clone() }; let s = if s.is_empty() { it.sub.clone() } else { s }; label(d, &it.title, &s, false);
    }
    fn draw_channels(&self, d: &mut D, w: f32, m: f32) {
        let n = self.cats.len() as f32; let kin = self.dash == 3; let f = if kin { 2 } else { 1 }; let x0 = if kin { 144. } else if self.dash == 6 { 98. } else { 92. }; let away = self.depth.min(1.); let home = m * (1. - ease(away * 1.25)); let dy = if self.dash == 6 { 6. } else { 0. };
        if home > 0.004 {
            // names of the channels: the next ones wait above and get smaller
            for (i, cat) in self.cats.iter().enumerate() { let mut k = (i as f32 - self.cat_pos).rem_euclid(n); if k > n - 1. { k -= n; } if k > 3.6 { continue; }
                let (y, z, a) = if kin { (201. - 35. * k, 25., if k < 0. { 1. + k } else { mix(1., 0.62, k.min(1.)) * (1. - 0.32 * (k - 1.).max(0.)) }) } else { let k0 = k.max(0.); (206. - 43. * k0 + 5.2 * (k0 - 1.).max(0.) * k0 - k.min(0.) * 30., 29. * (1. / (1. + 0.27 * k0)), if k < 0. { 1. + k * 1.6 } else { (1. - 0.30 * k).max(0.) }) }; let s = 1. - k.abs().min(1.);
                d.t(if kin { 2 } else { f }, cat.name, x0, y + dy, z, WHITE3, home * a.clamp(0., 1.), 0.30); if !kin && s > 0.5 { d.r([x0 - 13., y + dy - 4., 7., 7.], WHITE3, home * (s * 2. - 1.)); } }
            let l = &self.cats[self.cat].list; let la = home * ease(self.list_a * 1.4); let come = (1. - ease(self.list_a)) * 26.; let push = ease(away) * 60.;
            let mut order: Vec<usize> = (0..l.items.len()).collect(); order.sort_by(|a, b| (*b as f32 - l.pos).total_cmp(&(*a as f32 - l.pos)));
            for i in order {
                let k = i as f32 - l.pos; let on = i == l.sel;
                if kin { if !(-1.6..3.5).contains(&k) { continue; } let s = (1. - k.abs()).max(0.); let (cw, ch) = (mix(327., 420., s), mix(250., 320., s)); let x = if k >= 0. { if k < 1. { x0 + k * 420. } else { x0 + 420. + (k - 1.) * 337. } } else { x0 + k * 337. }; let y = 392. - ch / 2.; let r = [x - push, y + come * 0.3, cw, ch]; d.fade([r[0], y + ch + 26., cw, 14.], BLACK, 0.10 * la, 0.0, true); d.r([r[0] - 1., r[1], 1., ch], BLACK, 0.12 * la); self.card(d, &l.items[i], r, ch / 320., la); if k < -0.02 { d.r(r, c(0x9ad060), 0.25 * la * (-k).min(1.)); } }
                else { if !(-1.2..7.5).contains(&k) { continue; } let s = 1. / (1. + 0.365 * k); let (cw, ch) = (420. * s, 320. * s); let r = [x0 - 92. + (512. + 612. * k) * s - cw - push * s, 387. + 25. * s - ch / 2. + dy + come, cw, ch]; if r[0] > w + 40. || r[0] + cw < -10. { continue; } let a = la * if k < 0. { (1. + k * 1.1).clamp(0., 1.) } else { (7.5 - k).clamp(0., 1.) };
                    d.soft([r[0] + 6., r[1] + 8., cw, ch], 26. * s, BLACK, 0.42 * a); if let (Pic::Cover(g), true) = (l.items[i].pic, k < 4.) { if let Some((t, _)) = self.cover(g) { d.mirror(t, r, 0.14, 0.30 * a); } } else { d.fade([r[0], r[1] + ch + 2., cw, 34. * s], if self.dash == 2 { c(0x2c4408) } else { c(0x201000) }, 0.35 * a, 0., true); }
                    self.card(d, &l.items[i], r, s, a); if !on && k > 0.02 { d.r(r, BLACK, 0.05 * a * k.min(4.)); } } }
            if !kin { d.t(f, &self.count(l), x0, 592. + dy, 18., if self.dash == 6 { c(0x3a2400) } else { c(0x3f4650) }, home * 0.9, 0.); }
            // the player, top right
            let (s, _, _) = self.score(); let px = w - 1280. + if kin { 1112. } else { 1115. }; let q = if self.dash == 6 { [px, 66., 60., 60.] } else if kin { [px, 52., 64., 64.] } else { [px, 66., 66., 66.] }; if !self.lib.gamertag.is_empty() { d.tr(f, &self.lib.gamertag, px - 10., q[1] + 20., 23., WHITE3, home, 0.3); d.ic("score", 1, px - 20., q[1] + 50., 18., WHITE3, home); d.tr(f, &s.to_string(), px - 33., q[1] + 50., 19., WHITE3, home, 0.3); if !kin { d.r([q[0] - 2., q[1] - 2., 70., 70.], c(0xd8dcd8), home * 0.7); } self.thumb(d, if self.me.is_some() { Pic::Me } else { Pic::Icon("user") }, q, 0., WHITE3, home); }
        }
        // pages
        if let Some(o) = &self.old { let a = m * ease(self.depth - self.stack.len() as f32); self.page_x(d, w, o, 1 + self.stack.len(), a, (1. - a) * 40.); }
        if let Some(l) = self.stack.last() { let a = m * ease(self.page_in); self.page_x(d, w, l, self.stack.len(), a, (1. - ease(self.page_in)) * 50.); }
        // the buttons
        let l = self.stack.last().unwrap_or(&self.cats[self.cat].list); let it = &l.items[l.sel]; let ink = if kin || self.dash == 2 { c(0xf4f6f4) } else { WHITE3 }; let mut x = x0 + 12.; let y = if self.dash == 6 { 650. } else { 651. }; let z = 18.;
        if self.dash == 6 && matches!(self.stack.last().map(|l| self.view(l)), Some(View::Covers)) { let r = [18., 484., 182., 160.]; d.v(r, c(0x1a1a1a), BLACK, 0.92 * m, 5.); d.frame(r, 1., c(0x6a6a6a), 0.5 * m); let mut yy = 512.; for (k, t) in [('A', "Play Game"), ('B', "Back"), ('Y', "Options")] { d.hint(self.button(k), 1, t, 44., yy, 17., WHITE3, m); yy += 34.; } d.tc(1, "LB   Main Menu   RB", 109., 622., 13., [0.75; 3], m, 0.); }
        else { x = d.hint(self.button('A'), f, "Select", x, y, z, ink, m); if !self.stack.is_empty() { x = d.hint(self.button('B'), f, "Back", x, y, z, ink, m); } if !it.options.is_empty() { d.hint(self.button('Y'), f, "Options", x, y, z, ink, m); } }
        if self.dash != 6 { let ox = w - 132.; d.soft([ox - 24., 668., 48., 10.], 14., BLACK, 0.35 * m); d.ic("orb", 2, ox, 632., 54., WHITE3, m); }
        if self.dash == 6 { self.freestyle_bars(d, w, m); }
    }
    fn freestyle_bars(&self, d: &mut D, w: f32, m: f32) {
        d.v([0., 0., w, 50.], c(0x26282c), c(0x08090a), 0.92 * m, 0.); d.r([0., 50., w, 1.], c(0x8a8a8a), 0.5 * m); d.v([0., 683., w, 37.], c(0x2a2118), c(0x0c0803), 0.92 * m, 0.); d.r([0., 682., w, 1.], c(0xc8a060), 0.5 * m); let mut x = 34.;
        let mut gauge = |d: &mut D, n: &str, v: &str, k: f32| { d.t(1, n, x, 16., 14., [0.85; 3], m, 0.); let nw = d.wide(1, n, 14.); d.t(1, v, x + nw + 8., 16., 14., [0.6; 3], m, 0.); d.frame([x + 2., 29., 92., 9.], 1., [0.55; 3], 0.7 * m); d.v([x + 3., 30., 90. * k.clamp(0.02, 1.), 7.], c(0xb6e04a), c(0x4c8a08), m, 0.); x += nw + 92.; x += 40.; };
        let (used, total) = unsafe { let mut s: windows_sys::Win32::System::SystemInformation::MEMORYSTATUSEX = std::mem::zeroed(); s.dwLength = size_of_val(&s) as u32; windows_sys::Win32::System::SystemInformation::GlobalMemoryStatusEx(&mut s); (s.ullTotalPhys - s.ullAvailPhys, s.ullTotalPhys.max(1)) };
        gauge(d, "MEM", &format!("{:.1} of {:.0} GB", used as f64 / 1073741824., total as f64 / 1073741824.), used as f32 / total as f32);
        for (n, p) in [("GAMES", self.cfg.folder(0)), ("SYSTEM", std::path::PathBuf::from("C:\\"))] { if let Some((f, t)) = *self.disk.borrow_mut().entry(n).or_insert_with(|| space(&p.to_string_lossy())) { gauge(d, n, &format!("{:.0} GB free", f as f64 / 1e9), 1. - f as f32 / t.max(1) as f32); } }
        let n = now(); d.tr(1, &format!("{}/{}   {}", n.month, n.day, super::clock(n.hour, n.minute, self.cfg.clock24)), w - 34., 702., 15., [0.85; 3], m, 0.); d.t(1, &match &self.loading { Some(l) => format!("Status: Loading {}  {:.0}%", l.name, (l.bar * 100.).floor()), None => "Status: Idle".into() }, 34., 702., 15., [0.85; 3], m, 0.);
    }
    /// What a folder shows: a list with facts, a grid, or covers.
    fn page_x(&self, d: &mut D, w: f32, l: &List, level: usize, a: f32, come: f32) {
        if a < 0.004 { return; } let it = &l.items[l.sel.min(l.items.len() - 1)]; let up = if level > 1 { self.stack.get(level - 2).unwrap_or(&self.cats[self.cat].list) } else { &self.cats[self.cat].list }; let title = match up.items[up.sel].act { Act::Play(g) => self.lib.games[g].name.clone(), _ => up.items[up.sel].title.clone() }; let ox = (w - 1280.) / 2.; let v = self.view(l); let big = l.items.iter().any(|i| matches!(i.pic, Pic::Cover(_) | Pic::Tile(_)));
        match self.dash {
            6 if v == View::Covers => { d.t(1, &title, 60., 84., 28., WHITE3, a, 0.4); let n = l.items.len() as i32; let c0 = w / 2.; let mut ks: Vec<i32> = (-5..=5).collect(); ks.sort_by_key(|k| -k.abs());
                for k in ks { let i = (l.pos.round() as i32 + k).rem_euclid(n) as usize; let e = l.pos.round() + k as f32 - l.pos; let s = (1. - e.abs()).max(0.); let (cw, ch) = (mix(160., 192., s), mix(222., 272., s)); let x = c0 + e * 176. + e.clamp(-1., 1.) * 14. - cw / 2.; let r = [x, mix(192., 178., s) + come * 0.4, cw, ch]; let Act::Play(g) = l.items[i].act else { continue }; if x > w || x + cw < 0. { continue; } d.soft([r[0], r[1] + 5., cw, ch], 24., BLACK, 0.5 * a); let y2 = r[1] + ch + 3.; d.r([r[0] - 2., y2, cw + 4., 200.], c(0x0a0805), 0.80 * a); if let Some((t, _)) = self.cover(g) { d.mirror(t, r, 0.62, 0.34 * a); } self.case(d, g, r, a, mix(0.18, 0., s)); }
                let bw = 430.; let r = [c0 - bw / 2., 552., bw, 40.]; d.soft([r[0], r[1] + 4., bw, 40.], 12., BLACK, 0.6 * a); d.v(r, c(0xb4b4b4), c(0x5c5c5c), a, 3.); d.r([r[0] + 3., r[1] + 2., bw - 6., 1.], WHITE3, 0.6 * a); for (x, y) in [(10., 10.), (bw - 10., 10.), (10., 30.), (bw - 10., 30.)] { d.v([r[0] + x - 3., r[1] + y - 3., 6., 6.], c(0xe0e0e0), c(0x404040), a, 3.); } let t = d.fit(1, &it.title, 22., bw - 50.); d.tc(1, &t, c0, 572., 22., c(0x1e1e1e), a, 0.); d.tc(1, &self.count(l), c0, 607., 17., WHITE3, a, 0.4); }
            2 | 6 => { let bl = self.dash == 6; let y0 = if bl { 24. } else { 0. }; d.t(1, &title, if bl { 60. } else { 92. }, 72. + y0 * 0.5, 28., WHITE3, a, 0.35); let r = [190. + ox, 115. + y0 + come, 892., 483. - y0]; d.soft([r[0], r[1] + 6., r[2], r[3]], 30., BLACK, 0.45 * a); if bl { d.v(r, c(0x16181a), c(0x050505), 0.90 * a, 3.); d.frame(r, 1.5, c(0x5e5e5e), 0.8 * a); } else { d.v(r, c(0x44586a), c(0x1f2c38), 0.96 * a, 3.); d.fade([r[0], r[1], r[2], r[3]], c(0x7f98aa), 0.0, 0.16 * a, false); } let ink = c(0xd2dade);
                if let View::Grid(n) = v { let (t, f, s) = self.about(it); let t = d.fit(1, &t, 25., 600.); d.t(1, &t, r[0] + 40., r[1] + 38., 25., WHITE3, a, 0.); if let Some(x) = f.first() { d.tr(1, &format!("{}  {}", x.0, x.1), r[0] + r[2] - 40., r[1] + 38., 19., ink, a, 0.); } let s = if s.is_empty() { f.get(1).map_or(String::new(), |x| format!("{}: {}", x.0, x.1)) } else { s }; d.lines(1, &s, r[0] + 40., r[1] + 74., 18., 800., 25., ink, a * 0.8, 0.); d.r([r[0] + 24., r[1] + 122., r[2] - 48., 1.], WHITE3, 0.25 * a); self.grid(d, l, n, r[0] + 52., r[1] + 138., 100., 76., 3., a); d.tr(1, &self.count(l), r[0] + r[2] - 34., r[1] + r[3] - 18., 17., ink, a * 0.8, 0.); }
                else if big { self.rows(d, l, Rows { x: r[0] + 22., y: r[1] + 18., w: r[2] - 44., h: 72., n: ((r[3] - 52.) / 72.).floor(), kind: 2, value: true }, 1., a); d.tr(1, &self.count(l), r[0] + r[2] - 34., r[1] + r[3] - 18., 17., ink, a * 0.8, 0.); }
                else { self.rows(d, l, Rows { x: r[0] + 20., y: r[1] + 14., w: 424., h: 46., n: ((r[3] - 24.) / 46.).floor().min(9.7), kind: 2, value: false }, 1., a); self.facts(d, it, r[0] + 476., r[1] + 38., 380., ink, a); } }
            4 | 5 if v == View::Covers => { let new = self.dash == 5; let t = title.to_lowercase(); let y = if new { 106. } else { 127. }; d.tr(3, &t, w - 98., y, 36., WHITE3, a, 0.); d.tr(2, &self.count(l), w - 98., y + 36., 19., WHITE3, a * 0.9, 0.); let (sp, cw, ch, y0) = if new { (229., 224., 396., 186.) } else { (223., 220., 300., 221.) }; let x0 = if new { 55. } else { 102. }; let fit = ((w - x0) / sp).floor() - 1.; let sc = (l.pos - fit + 1.).clamp(0., (l.items.len() as f32 - fit).max(0.));
                for pass in 0..2 { for (i, it) in l.items.iter().enumerate() { if (i == l.sel) != (pass == 1) { continue; } let x = x0 + (i as f32 - sc) * sp + come * 1.6; if x > w || x + cw < -20. { continue; } let s = (1. - (i as f32 - l.pos).abs()).max(0.); let g = if let Act::Play(g) = it.act { Some(g) } else { None }; let ab = self.about(it);
                    if new { let k = 1. + 0.075 * s; let r = [x - cw * (k - 1.) / 2., y0 - ch * (k - 1.) / 2., cw * k, ch * k]; if s > 0. { d.soft([r[0], r[1] + 5., r[2], r[3]], 34., BLACK, 0.65 * a * s); } d.v(r, c(0xf6f6f6), c(0xe2e2e2), a, 0.); if let Some(g) = g { self.case(d, g, [r[0] + 9. * k, r[1] + 9. * k, r[2] - 18. * k, 282. * k], a, 0.); } let t = d.fit(2, &it.title, 18. * k, r[2] - 20.); d.t(2, &t, r[0] + 10. * k, r[1] + 310. * k, 18. * k, c(0x333333), a, 0.); if let Some(v) = ab.1.iter().find(|v| v.0 == "Achievements") { let t = v.1.replace(" / ", "/"); let tw = d.t(2, &t, r[0] + 10. * k, r[1] + 337. * k, 16. * k, c(0x666666), a, 0.); d.ic("trophies", 1, r[0] + 21. * k + tw, r[1] + 337. * k, 15. * k, c(0x666666), a); let p = ab.1[0].1.replace(" / ", "/"); let x2 = r[0] + 36. * k + tw; let t2 = d.t(2, &p, x2, r[1] + 337. * k, 16. * k, c(0x666666), a, 0.); d.ic("score", 1, x2 + t2 + 11. * k, r[1] + 337. * k, 14. * k, c(0x666666), a); } d.ic("game", 1, r[0] + r[2] - 24. * k, r[1] + r[3] - 18. * k, 26. * k, c(0x555555), a); }
                    else { let e = 4. * s; let r = [x - e, y0 - e, cw + 2. * e, ch + 2. * e]; d.v(r, c(0x1e2422), c(0x2c3230), 0.9 * a, 0.); if let Some(g) = g { self.case(d, g, r, a, mix(0.12, 0., s)); } if s > 0. { d.frame(r, 2., c(0xdfe6e0), a * s); } let t = d.fit(2, &it.title, 19., cw); d.t(2, &t, x, 541., 19., c(0xe6eae6), a * mix(0.8, 1., s), 0.); } } } }
            _ => { let grn = if self.dash == 5 { 5 } else { 3 }; let (hd, pl0, pl1) = ((c(0xb9bec0), c(0x9da3a6)), c(0xe2e8e6), c(0xbfc8ca)); let side = |d: &mut D, r: [f32; 4]| d.v(r, c(0x8a9296), c(0x5a6369), a, 0.);
                if let View::Grid(n) = v { let r = [208. + ox, 92. + come, 864., 524.]; d.soft([r[0], r[1] + 6., r[2], r[3]], 30., BLACK, 0.4 * a); d.v(r, pl0, pl1, a, 0.); side(d, [r[0], r[1], r[2], 158.]); let (t, f, s) = self.about(it); let t = d.fit(2, &t, 24., 620.); d.t(2, &t, r[0] + 20., r[1] + 32., 24., WHITE3, a, 0.); if let Some(x) = f.first() { d.ic("score", 1, r[0] + r[2] - 30., r[1] + 32., 21., WHITE3, a); d.tr(2, &x.1, r[0] + r[2] - 46., r[1] + 32., 21., WHITE3, a, 0.); }
                    d.t(2, &title, r[0] + 20., r[1] + 66., 19., WHITE3, a * 0.7, 0.); if let Some(x) = f.get(1).filter(|x| !x.1.starts_with("Not ")) { d.tr(2, &x.1, r[0] + r[2] - 20., r[1] + 66., 17., WHITE3, a * 0.7, 0.); } d.lines(2, &s, r[0] + 20., r[1] + 100., 19., 820., 27., WHITE3, a * 0.85, 0.); self.grid(d, l, n, r[0] + 46., r[1] + 176., 100., 76., 3., a); let done = if let Act::TrophyInfo(g, _) = it.act { let p = self.lib.games[g].points(); format!("{} of {} unlocked", p.2, p.3) } else { self.count(l) }; d.t(2, &done, r[0] + 40., r[1] + 496., 18., c(0x303436), a, 0.); }
                else if big { d.t(4, &title, 144. + ox, 70. + come * 0.3, 30., WHITE3, a, 0.35); let r = [144. + ox, 100. + come, 450., 494.]; d.soft([594. + ox, 159. + come, 351., 386.], 26., BLACK, 0.3 * a); d.soft([r[0], r[1] + 5., 450., r[3]], 26., BLACK, 0.3 * a); d.v([594. + ox, 154. + come, 351., 386.], pl0, pl1, a, 0.); d.v([594. + ox, 154. + come, 351., 55.], hd.0, hd.1, a, 0.); d.t(2, "Details", 617. + ox, 183. + come, 19., c(0x4a5054), a, 0.); d.v(r, pl0, pl1, a, 0.); d.v([r[0], r[1], 450., 71.], hd.0, hd.1, a, 0.); d.t(2, &self.count(l), r[0] + 30., r[1] + 37., 22., c(0x4a5054), a, 0.);
                    self.rows(d, l, Rows { x: r[0], y: r[1] + 71., w: 450., h: 72., n: 5.4, kind: grn, value: true }, 1., a); let (t, f, s) = self.about(it); let mut y = 236. + come; let ink = c(0x26292b); let t = d.fit(2, &t, 20., 305.); d.t(2, &t, 617. + ox, y, 20., ink, a, 0.); y += 38.; for (k, v) in &f { d.t(2, k, 617. + ox, y, 17., ink, a * 0.7, 0.); let v = d.fit(2, v, 17., 180.); d.tr(2, &v, 924. + ox, y, 17., ink, a, 0.); y += 33.; } d.lines(2, &s, 617. + ox, y, 17., 305., 25., ink, a, 0.); }
                else { d.t(4, &title, 144. + ox, 70. + come * 0.3, 30., WHITE3, a, 0.35); let r = [202. + ox, 114. + come, 440., 480.]; d.soft([r[0], r[1] + 5., 880., r[3]], 26., BLACK, 0.3 * a); d.v(r, pl0, pl1, a, 0.); side(d, [r[0] + 440., r[1], 440., 480.]); self.rows(d, l, Rows { x: r[0], y: r[1], w: 440., h: 47., n: 10., kind: grn, value: false }, 1., a); self.facts(d, it, r[0] + 470., r[1] + 42., 380., WHITE3, a); } }
        }
    }

    // ---- 2011 and 2012: tiles ----
    fn draw_metro(&self, d: &mut D, w: f32, m: f32) {
        let new = self.dash == 5; let away = ease(self.depth.min(1.) * 1.2); let home = m * (1. - away); let ox = (w - 1280.) / 2.;
        if home > 0.004 {
            let (mut x, y, gap, z) = if new { (157. + ox, 141., 43., 28.) } else { (193. + ox, 172., 38., 26.) };
            for (i, cat) in self.cats.iter().enumerate() { let s = (1. - (i as f32 - self.cat_pos).abs()).clamp(0., 1.); let tw = d.wide(3, cat.name, z); if !new && s > 0.05 { let mv = (i as f32 - self.cat_pos).abs().min(0.5) * 2.; d.glow(3, cat.name, x, y, z, WHITE3, home * (0.10 + 0.5 * mv) * s); } let f = if new && s > 0.5 { 2 } else { 3 }; let tw2 = d.wide(f, cat.name, z); d.t(f, cat.name, x - (tw2 - tw) / 2., y, z, WHITE3, home * mix(if new { 0.55 } else { 0.34 }, if new { 1. } else { 0.92 }, s), if new { 0.12 } else { 0. }); x += tw + gap; }
            for (i, cat) in self.cats.iter().enumerate() {
                let p = i as f32 - self.cat_pos; if p.abs() > 1.6 { continue; } let k = p.abs().min(1.); let s = 1. - 0.22 * k; let cx = 640. + ox + p * (880. + ox); let vis = home * mix(1., 0.42, k); let t = self.tiles_at(i); let place = |r: &[f32; 4]| [cx + (r[0] - 640.) * s, 393. + (r[1] - 393.) * s + away * 20., r[2] * s, r[3] * s];
                if !new && p.abs() < 0.6 { let (l, r) = t.iter().fold((2000f32, 0f32), |a, r| (a.0.min(r[0]), a.1.max(r[0] + r[2]))); let q = place(&[l, 575., r - l, 14.]); d.soft([q[0] - 10., q[1] - 6., q[2] + 20., 16.], 30., BLACK, 0.26 * vis); }
                let l = &cat.list; let here = i == self.cat; for pass in 0..2 { for (j, it) in l.items.iter().enumerate().take(t.len()) { let on = here && j == l.sel; if on != (pass == 1) { continue; } let g = if on { self.tile_a } else { 0. }; let mut r = place(&t[j]); let e = if new { 0.037 * g * r[2].min(210.) } else { 4. * g }; r = [r[0] - e, r[1] - e, r[2] + 2. * e, r[3] + 2. * e]; if r[0] > w || r[0] + r[2] < 0. { continue; } if on && new { d.soft([r[0], r[1] + 5., r[2], r[3]], 30., BLACK, 0.55 * vis * g); } self.tile(d, it, r, s, vis, if on { g } else { 0. }); if on && !new { d.frame(r, 1.8, c(0xdcebd2), vis * g); } } }
            }
            let px = w - 98.; let (s, _, _) = self.score(); if !self.lib.gamertag.is_empty() { let q = if new { [px - 32., 38., 33., 33.] } else { [px - 30., 56., 32., 32.] }; self.thumb(d, if self.me.is_some() { Pic::Me } else { Pic::Icon("user") }, q, 0., WHITE3, home); let y = q[1] + 17.; if new { d.ic("score", 1, q[0] - 21., y, 17., WHITE3, home); d.tr(2, &s.to_string(), q[0] - 35., y, 18., WHITE3, home, 0.); let sw = d.wide(2, &s.to_string(), 18.); d.tr(2, &self.lib.gamertag, q[0] - 60. - sw, y, 18., WHITE3, home, 0.); } else { d.tr(2, &self.lib.gamertag, q[0] - 14., y, 18., WHITE3, home, 0.); } }
        }
        if let Some(o) = &self.old { let a = m * ease(self.depth - self.stack.len() as f32); self.page_x(d, w, o, 1 + self.stack.len(), a, -(1. - a) * 40.); }
        if let Some(l) = self.stack.last() { let a = m * ease(self.page_in); self.page_x(d, w, l, self.stack.len(), a, (1. - ease(self.page_in)) * 60.); }
        let l = self.stack.last().unwrap_or(&self.cats[self.cat].list); let it = &l.items[l.sel]; let mut x = if new && self.stack.is_empty() { 104. + ox } else { 156. + ox }; let y = 651. + if new { 9. } else { 0. }; let ink = c(0xf2f4f2); let cov = !self.stack.is_empty() && self.view(l) == View::Covers;
        x = d.hint(self.button('A'), 2, if cov { "Launch" } else { "Select" }, x, y, 18., ink, m); if !self.stack.is_empty() { x = d.hint(self.button('B'), 2, "Back", x, y, 18., ink, m); } if !it.options.is_empty() { d.hint(self.button('Y'), 2, "Options", x, y, 18., ink, m); }
    }
    fn tile(&self, d: &mut D, it: &Item, r: [f32; 4], s: f32, a: f32, on: f32) {
        let new = self.dash == 5; let [x, y, w, h] = r; let big = w > 300. * s; let g = if new { c(0x10a010) } else { c(0x509a18) }; let px = x + 10. * s; let z = if new { 18.5 } else { 20. } * s;
        if it.id == "info" && big { // the player, not a tile
            if on > 0. { d.v([x, y, w, h], WHITE3, WHITE3, 0.07 * a * on, 0.); } let (sc, _, n) = self.score(); let mut yy = y + 32. * s; let tag = &self.lib.gamertag; d.t(3, tag, x + 20. * s, yy, 32. * s, WHITE3, a, 0.); yy += 36. * s; let sw = d.t(2, &sc.to_string(), x + 20. * s, yy, 19. * s, WHITE3, a, 0.); d.ic("score", 1, x + 33. * s + sw, yy, 18. * s, WHITE3, a); yy += 24. * s;
            let mut k = 0; let mut seen = vec![]; for (gi, g) in self.lib.games.iter().enumerate() { if seen.contains(&g.id) { continue; } seen.push(g.id); for (ai, ac) in g.achievements.iter().enumerate() { if k < 12 && ac.done { if let Some(t) = self.badge(d, gi, ai) { d.crop(t, [x + (20. + (k % 4) as f32 * 50.) * s, yy + (k / 4) as f32 * 50. * s, 46. * s, 46. * s], 0., 1., a); k += 1; } } } }
            let q = if new { 196. } else { 168. } * s; let ix = x + 270. * s; self.thumb(d, if self.me.is_some() { Pic::Me } else { Pic::Icon("user") }, [ix, y + 24. * s, q, q], 0., WHITE3, a); let tx = ix + q + 24. * s; let mw = (x + w - tx - 8.).max(20.); d.lines(3, if self.cfg.motto.is_empty() { "No motto yet" } else { &self.cfg.motto }, tx, y + 44. * s, 23. * s, mw, 30. * s, WHITE3, a * 0.9, 0.); d.t(2, &format!("{n} achievements"), ix, y + q + 48. * s, 18. * s, WHITE3, a * 0.8, 0.); return; }
        let art = if let Pic::Cover(i) = it.pic { self.cover(i) } else { None };
        if let Some((t, b)) = art { d.crop(if b != WHITE && w / h > 1.45 { b } else { t }, r, 0., 1., a); let bar = if big { 44. } else { 32. } * s; if new { d.r([x, y + h - bar, w, bar], BLACK, 0.60 * a); } else { d.fade([x, y + h * 0.55, w, h * 0.45], BLACK, 0., 0.85 * a, true); } let t = d.fit(2, &it.title, z, w - 20. * s); d.t(2, &t, px, y + h - bar / 2., z, WHITE3, a, 0.3); }
        else { let (t, u) = if new { (shade(g, c(0x3cc03c), on * 0.8), shade(g, c(0x0c900c), 0.4)) } else { (shade(g, c(0x4a9010), 0.5), c(0x5ca526)) }; d.v(r, t, u, a, 0.); if new && on > 0. { d.fade([x, y, w, h * 0.6], WHITE3, 0.12 * a * on, 0., true); }
            let flat = h < 110. * s; let iz = if flat { 34. } else if h > 180. * s { 62. } else { 54. } * s; let (ix, iy) = if flat { (x + w - 26. * s, y + 26. * s) } else { (x + w / 2., y + h * if h > 180. * s { 0.445 } else { 0.42 }) }; if it.id == "picture" && self.me.is_some() { let q = iz * 0.95; self.thumb(d, Pic::Me, [ix - q / 2., iy - q / 2., q, q], 0., WHITE3, a); } else { let n = match it.pic { Pic::Icon(n) => n, Pic::Cover(_) => "disc", _ => "user" }; d.ic(n, 1, ix, iy, iz, WHITE3, a * 0.95); }
            d.art.font = 2; let v = d.art.wrap(&it.title, z, w - 14. * s); let v = &v[..v.len().min(2)]; for (i, l) in v.iter().enumerate() { d.t(2, l, px, y + h - (18. + (v.len() - 1 - i) as f32 * 23.) * s, z, WHITE3, a, 0.); } }
    }

    // ---- Aurora ----
    fn draw_aurora(&self, d: &mut D, w: f32, m: f32) {
        let open = self.dialog; let l = &self.cats[0].list; let n = l.items.len() as i32; let c0 = w / 2.; let mut ks: Vec<i32> = (-6..=6).collect(); ks.sort_by_key(|k| -k.abs());
        for k in ks { let e = l.pos.round() + k as f32 - l.pos; let i = (l.pos.round() as i32 + k).rem_euclid(n) as usize; let s = (1. - e.abs()).max(0.); let (cw, ch) = (mix(156., 232., s), mix(216., 324., s)); let x = c0 + e * 162. + e.clamp(-1., 1.) * 38. - cw / 2.; if x > w || x + cw < 0. { continue; } let r = [x, mix(446., 497., s) - ch, cw, ch]; let Act::Play(g) = l.items[i].act else { if k == 0 { d.tc(2, "No Titles Found", c0, 340., 24., WHITE3, m, 0.4); } continue };
            d.soft([r[0], r[1] + 8., cw, ch], 34., BLACK, 0.6 * m); if let Some((t, _)) = self.cover(g) { d.mirror(t, r, 0.30, 0.34 * m); } self.case(d, g, r, m, mix(0.42, 0., s)); }
        let it = &l.items[l.sel]; d.r([0., 602., w, 52.], c(0x2b2b2b), 0.97 * m); d.r([0., 654., w, 66.], c(0xfbfbfb), m); d.tc(2, &it.title, c0, 622., 24., WHITE3, m, 0.); d.tc(2, &self.count(l), c0, 644., 14., WHITE3, m * 0.85, 0.);
        let step = w / 6.4; for (i, (b, t)) in [('A', "Launch"), ('X', "Menu"), ('Y', "Details")].iter().enumerate() { let x = 56. + i as f32 * step; d.ic(self.button(*b), 0, x, 687., 30., WHITE3, m); d.t(2, t, x + 32., 687., 15., c(0x8f8f8f), m, 0.); }
        let (s, _, _) = self.score(); if !self.lib.gamertag.is_empty() { self.thumb(d, if self.me.is_some() { Pic::Me } else { Pic::Icon("user") }, [40., 30., 58., 58.], 0., WHITE3, m); d.t(2, &self.lib.gamertag, 110., 44., 21., WHITE3, m, 0.4); d.ic("score", 1, 119., 73., 17., WHITE3, m); d.t(2, &s.to_string(), 134., 73., 17., WHITE3, m, 0.4); } let t = now(); d.tr(2, &super::clock(t.hour, t.minute, self.cfg.clock24), w - 40., 44., 21., WHITE3, m, 0.4); d.tr(2, "Show All", w - 40., 73., 16., WHITE3, m * 0.85, 0.4);
        let o = m * ease(open); if o > 0.004 && self.cat > 0 {
            d.r([0., 0., w, 720.], BLACK, 0.52 * o); let x0 = (w - 1130.) / 2.; let y0 = 76. + (1. - open) * 26.; let r = [x0, y0, 1130., 570.]; d.soft([x0, y0 + 8., 1130., 570.], 34., BLACK, 0.7 * o); d.r(r, WHITE3, o); d.r([x0, y0, 330., 570.], c(0xcfcfcf), o); let side = !self.inside;
            for (i, cat) in self.cats.iter().enumerate().skip(1) { let y = y0 + 28. + (i as f32 - 1.) * 64.; let on = i == self.cat; d.r([x0, y, 330., 60.], if on { if side { c(0x2ff2a8) } else { c(0x48cd91) } } else { c(0xa5a5a5) }, o); d.t(2, cat.name, x0 + 40., y + 30., 24., WHITE3, o, 0.); }
            let l = &self.cats[self.cat].list; let k = o * ease(self.list_a); d.t(2, self.cats[self.cat].name, x0 + 370., y0 + 44., 27., c(0x1c1c1c), k, 0.); self.rows(d, l, Rows { x: x0 + 380., y: y0 + 76., w: 710., h: if matches!(l.items[0].pic, Pic::Cover(_)) { 64. } else { 48. }, n: 7., kind: 7, value: true }, if self.inside && self.stack.is_empty() { 1. } else { 0. }, k); let about = self.about(&l.items[l.sel]).2; if self.inside { d.lines(2, &about, x0 + 370., y0 + 462., 17., 720., 24., c(0x6a6a6a), k, 0.); }
            let mut x = x0 + 374.; for (b, t) in [('A', "Select"), ('B', "Back")] { x = d.hint(self.button(b), 2, t, x, y0 + 540., 16., c(0x8f8f8f), o); } }
        for (l, a, level) in self.old.iter().map(|o| (o, ease(self.depth - self.stack.len() as f32), self.stack.len() + 1)).chain(self.stack.last().map(|l| (l, ease(self.page_in), self.stack.len()))) { let a = a * m; if a < 0.004 { continue; } let up = if level > 1 { self.stack.get(level - 2).unwrap_or(&self.cats[self.cat].list) } else { &self.cats[self.cat].list };
            d.r([0., 0., w, 720.], BLACK, 0.55 * a); let r = [(w - 840.) / 2., 100. + (1. - a) * 24., 840., 520.]; self.aurora_box(d, r, &up.items[up.sel].title, a); let big = !matches!(l.items[0].pic, Pic::Icon(_)); self.rows(d, l, Rows { x: r[0] + 40., y: r[1] + 78., w: 760., h: if big { 64. } else { 44. }, n: if big { 5.5 } else { 8. }, kind: 7, value: true }, 1., a); let mut x = r[0] + 46.; let it = &l.items[l.sel.min(l.items.len() - 1)]; for (b, t) in [('A', "Select"), ('B', "Back"), ('Y', "Options")] { if b == 'Y' && it.options.is_empty() { continue; } x = d.hint(self.button(b), 2, t, x, r[1] + 490., 16., c(0x8f8f8f), a); } d.tr(2, &self.count(l), r[0] + 800., r[1] + 490., 16., c(0x8f8f8f), a, 0.); }
    }
    pub(super) fn aurora_box(&self, d: &mut D, r: [f32; 4], t: &str, a: f32) { d.soft([r[0], r[1] + 8., r[2], r[3]], 34., BLACK, 0.8 * a); d.r(r, WHITE3, a); d.r([r[0], r[1], r[2], 60.], c(0x2b2b2b), a); let t = d.fit(2, t, 24., r[2] - 60.); d.t(2, &t, r[0] + 30., r[1] + 30., 24., WHITE3, a, 0.); }

    // ---- XeXMenu ----
    fn draw_xex(&self, d: &mut D, w: f32, m: f32) {
        d.ic("orb", 2, 121., 112., 52., WHITE3, m); if let Some((f, t)) = *self.disk.borrow_mut().entry("GAMES").or_insert_with(|| space(&self.cfg.folder(0).to_string_lossy())) { d.tr(2, &format!("Device Usage : {:.2} GB / {:.2} GB", (t - f) as f64 / 1e9, t as f64 / 1e9), w - 56., 127., 17., c(0xd4dcde), m, 0.); }
        let mut path = format!("{}:", self.cats[self.cat].name); let mut up = &self.cats[self.cat].list; for l in &self.stack { path = format!("{path}\\{}", up.items[up.sel].title); up = l; } d.t(2, &path, 131., 196., 17., c(0xe6ecee), m, 0.);
        let l = up; let vis = 7.; let first = (l.pos - 3.).clamp(0., (l.items.len() as f32 - vis).max(0.)); let set = l.items.iter().all(|i| matches!(i.act, Act::Setting(_) | Act::EditName | Act::EditMotto | Act::Quit));
        for (i, it) in l.items.iter().enumerate() { let k = i as f32 - first; let a = m * ease(self.list_a) * ((k + 1.).min(vis - k)).clamp(0., 1.); if a < 0.004 { continue; } let y = 281. + k * 40.; let on = i == l.sel; let ink = if on { c(0x3f9be8) } else { c(0xe0e6e8) };
            if set { let t = if it.sub.is_empty() || it.act == Act::Quit { it.title.clone() } else { format!("{} : {}", it.title, it.sub) }; d.t(2, &t, 162., y, 17., ink, a, 0.); }
            else { match it.pic { Pic::Tile(_) | Pic::Me | Pic::Badge(..) => self.thumb(d, it.pic, [118., y - 14., 28., 28.], 0., WHITE3, a), _ => d.ic(match it.act { Act::Play(_) | Act::Load(_) | Act::IsoMenu(_) => "greenFile", Act::Open | Act::Usb | Act::Browse(_) => "blueFolder", _ => "page" }, 0, 132., y, 28., WHITE3, a) } let t = d.fit(2, &it.title, 17., 560.); d.t(2, &t, 162., y, 17., ink, a, 0.); } }
        let it = &l.items[l.sel]; let (_, f, s) = self.about(it); let t = if f.is_empty() || matches!(it.act, Act::Setting(_)) { s } else { f.iter().map(|x| format!("{} : {}", x.0, x.1)).collect::<Vec<_>>().join("     ") }; let t = d.fit(2, &t, 16., w - 200.); d.t(2, &t, 131., 606., 16., c(0xc4ced2), m, 0.);
        let mut x = 128.; for (b, t) in [('A', if matches!(it.act, Act::Play(_)) { "Launch" } else { "Select" }), ('B', "Back"), ('X', "Change Drive"), ('Y', "Options")] { if (b == 'Y' && it.options.is_empty()) || (b == 'B' && self.stack.is_empty()) || (b == 'X' && !self.stack.is_empty()) { continue; } x = d.hint(self.button(b), 2, t, x, 668., 16., c(0xb0bcc0), m * 0.9); }
    }

    // ---- windows over the menu: options, choices, facts, loading ----
    fn draw_windows(&self, d: &mut D, w: f32, m: f32) {
        self.draw_view(d.g, d.art, d.b, w, m);
        let ox = (w - 1280.) / 2.; let p = ease(self.panel.a) * m; let now_ = now(); let time = super::clock(now_.hour, now_.minute, self.cfg.clock24); let inf = ease(self.info.a) * m; let me = if self.me.is_some() { Pic::Me } else { Pic::Icon("user") }; let green = if self.dash == 5 { 5 } else { 3 };
        let choice = self.panel.now.is_some(); let head = self.panel.title.clone(); let list = List { items: self.panel.rows.iter().enumerate().map(|(i, r)| Item::new(Pic::Icon("none"), r.0.clone(), if self.panel.now == Some(i) { "Now" } else { "" }, r.1.clone())).collect(), sel: self.panel.sel, pos: self.panel.pos };
        if self.dash == 1 { let k = p.max(inf); if k > 0.004 { // the Guide comes in from the left
            d.r([0., 0., w, 720.], BLACK, 0.80 * k); let x = -970. * (1. - ease(self.panel.a.max(self.info.a))); let q = |r: [f32; 4]| [r[0] + x, r[1], r[2], r[3]]; d.v(q([-10., 0., 900., 720.]), c(0xd3d5d2), c(0xb9bbb8), m, 0.); for i in 0..60 { let y = 96. + i as f32 * 7.9; d.r(q([0., y, 890., 1.]), if i % 3 == 0 { WHITE3 } else { BLACK }, 0.05 * m); } d.v(q([-10., 0., 905., 92.]), c(0x4d5148), c(0x8a8e88), m, 0.); d.v(q([-10., 568., 895., 152.]), c(0x555a55), c(0x8b918b), m, 0.); d.r(q([-10., 91., 895., 2.]), c(0x2a2c2a), 0.8 * m); d.r(q([-10., 93., 895., 1.5]), WHITE3, 0.8 * m); d.r(q([-10., 567., 890., 2.]), c(0x2a2c2a), 0.8 * m);
            let t = d.art.icon_in(d.g, "guide", 2); d.b.add(t, [874. + x, 0., 720., 720.], Look::alpha(m)); d.ic("score", 1, 917. + x, 146., 22., c(0x6f7672), m); d.tv(1, if self.lib.gamertag.is_empty() { "Player" } else { &self.lib.gamertag }, 905. + x, 300., 25., c(0x202220), m); d.tr(1, &time, 865. + x, 73., 23., WHITE3, m, 0.3); let ink = c(0x191b19);
            if p >= inf { let t = d.fit(1, &head, 27., 560.); d.t(1, &t, 105. + x, 72., 27., WHITE3, m, 0.3); let pick = choice && matches!(self.panel.rows[0].1, Act::Pick(Set::Dash, _)); self.rows(d, &list, Rows { x: 100. + x, y: 104., w: if pick { 470. } else { 380. }, h: 41., n: 11., kind: 1, value: true }, 1., m); if pick { d.lines(1, DASHES[SHOWN[self.panel.sel.min(9)]].1, 594. + x, 124., 21., 268., 31., ink, m, 0.); } else { self.gamercard(d, 505. + x, 106., 360., 1, m); } }
            else { d.t(1, "Details", 105. + x, 72., 27., WHITE3, m, 0.3); self.thumb(d, self.info.pic, [104. + x, 112., 150., 114.], 2., ink, m); let mut y = 262.; for (k, v) in &self.info.rows { d.t(1, k, 105. + x, y, 21., ink, m * 0.75, 0.); let v = d.fit(1, v, 21., 540.); d.t(1, &v, 300. + x, y, 21., ink, m, 0.); y += 33.; } y += 8.; d.lines(1, &self.info.text, 105. + x, y, 21., 740., 30., ink, m, 0.); }
            d.ic(self.button('B'), 0, 852. + x, 594., 29., WHITE3, m); d.tr(1, "Back", 832. + x, 594., 23., WHITE3, m, 0.3); d.ic(self.button('A'), 0, 869. + x, 623., 29., WHITE3, m); d.tr(1, "Select", 849. + x, 623., 23., WHITE3, m, 0.3); } }
        else if self.dash == 7 { for (a, inf) in [(p, false), (inf, true)] { if a < 0.004 { continue; } d.r([0., 0., w, 720.], BLACK, 0.55 * a); let n = if inf { self.info.rows.len() as f32 * 31. + if self.info.text.is_empty() { 0. } else { 84. } + 20. } else { list.items.len().min(9) as f32 * 44. }; let h = 60. + 30. + n + 62.; let r = [(w - 760.) / 2., 360. - h / 2. + (1. - a) * 20., 760., h]; self.aurora_box(d, r, if inf { "Details" } else { &head }, a); let mut y = r[1] + 74.;
            if inf { y += 14.; for (k, v) in &self.info.rows { d.t(2, k, r[0] + 40., y, 19., c(0x7a7a7a), a, 0.); let v = d.fit(2, v, 19., 480.); d.t(2, &v, r[0] + 240., y, 19., c(0x1c1c1c), a, 0.); y += 31.; } d.lines(2, &self.info.text, r[0] + 40., y + 6., 19., 680., 27., c(0x1c1c1c), a, 0.); } else { self.rows(d, &list, Rows { x: r[0] + 40., y, w: 680., h: 44., n: 9., kind: 7, value: true }, 1., a); }
            let mut x = r[0] + 46.; for (b, t) in [('A', "Select"), ('B', "Back")] { if inf && b == 'A' { continue; } x = d.hint(self.button(b), 2, t, x, r[1] + h - 30., 16., c(0x8f8f8f), a); } } }
        else if self.dash == 8 { if p > 0.004 { let y0 = 281.; d.v([372., 262., 430., list.items.len().min(8) as f32 * 40. + 4.], c(0x222b30), c(0x1c2429), 0.96 * p, 0.); d.frame([372., 262., 430., list.items.len().min(8) as f32 * 40. + 4.], 1., c(0x3f7a88), 0.7 * p); let first = (list.pos - 3.5).clamp(0., (list.items.len() as f32 - 8.).max(0.)); for (i, it) in list.items.iter().enumerate() { let k = i as f32 - first; let a = p * ((k + 1.).min(8. - k)).clamp(0., 1.); d.t(2, &format!("{}{}", it.title, if it.sub.is_empty() { "" } else { "   *" }), 390., y0 + k * 40., 17., if i == list.sel { c(0x3f9be8) } else { c(0xe0e6e8) }, a, 0.); } }
            if inf > 0.004 { let r = [108., 254., w - 216., 320.]; d.v(r, c(0x222b30), c(0x1c2429), 0.97 * inf, 0.); d.frame(r, 1., c(0x3f7a88), 0.7 * inf); let mut y = 282.; for (k, v) in &self.info.rows { let v = d.fit(2, &format!("{k} : {v}"), 17., r[2] - 60.); d.t(2, &v, 162., y, 17., c(0xe0e6e8), inf, 0.); y += 32.; } d.lines(2, &self.info.text, 162., y + 6., 17., r[2] - 70., 26., c(0xe0e6e8), inf, 0.); } }
        else {
            if p > 0.004 { d.r([0., 0., w, 720.], BLACK, 0.80 * p); let f = if matches!(self.dash, 2 | 6) { 1 } else { 2 }; let n = list.items.len().clamp(4, 10) as f32; let note = choice && matches!(self.panel.rows[0].1, Act::Pick(Set::Dash, _)); let h = 46. + n * 45. + if note { 62. } else { 16. }; let r = [365. + ox, 345. - h / 2. + (1. - ease(self.panel.a)) * 18., 550., h];
                d.v(r, c(0xf4faf8), c(0xccd4d4), p, 0.); d.v([r[0], r[1], 550., 46.], c(0x9aa2a6), c(0x5c656a), p, 0.); let t = d.fit(f, &head, 22., 500.); d.t(f, &t, r[0] + 24., r[1] + 23., 22., WHITE3, p, 0.); self.rows(d, &list, Rows { x: r[0], y: r[1] + 46., w: 550., h: 45., n, kind: green, value: true }, 1., p); if note { d.t(f, DASHES[SHOWN[self.panel.sel.min(9)]].1, r[0] + 16., r[1] + h - 30., 17., c(0x4a5054), p, 0.); }
                let mut x = r[0] + 12.; for (b, t) in [('A', "Select"), ('B', "Back")] { x = d.hint(self.button(b), f, t, x, r[1] + h + 26., 20., WHITE3, p); } }
            if inf > 0.004 { d.r([0., 0., w, 720.], BLACK, 0.86 * inf); let y0 = 92. + (1. - ease(self.info.a)) * 18.; let f = if self.dash == 2 || self.dash == 6 { 1 } else { 2 }; d.t(f, "Details", 234. + ox, 72., 21., WHITE3, inf, 0.); self.thumb(d, me, [616. + ox, 38., 48., 48.], 0., WHITE3, inf); d.tr(f, &time, 1040. + ox, 72., 20., WHITE3, inf, 0.); d.v([208. + ox, y0, 864., 524.], c(0xf4faf8), c(0xd2dada), inf, 0.); d.v([208. + ox, y0, 864., 158.], c(0x8a9296), c(0x5a6369), inf, 0.); self.thumb(d, self.info.pic, [230. + ox, y0 + 18., 160., 122.], 0., WHITE3, inf);
                if let Some((k, v)) = self.info.rows.first() { d.t(f, k, 412. + ox, y0 + 44., 19., WHITE3, inf * 0.75, 0.); let v = d.fit(f, v, 28., 630.); d.t(f, &v, 412. + ox, y0 + 82., 28., WHITE3, inf, 0.); } let ink = c(0x26292b); let mut y = y0 + 190.; for (k, v) in self.info.rows.iter().skip(1) { d.t(f, k, 234. + ox, y, 20., ink, inf * 0.7, 0.); let v = d.fit(f, v, 20., 580.); d.t(f, &v, 450. + ox, y, 20., ink, inf, 0.); d.r([208. + ox, y + 17., 864., 1.], c(0x9aa2a2), 0.5 * inf); y += 35.; } d.lines(f, &self.info.text, 234. + ox, y + 6., 20., 810., 29., ink, inf, 0.); d.hint(self.button('B'), f, "Back", 244. + ox, 640., 20., WHITE3, inf); } }
        // loading from USB: a window with a bar, or a small line while the menu is used
        if let Some(l) = &self.loading { let f = if matches!(self.dash, 1 | 2 | 6) { 1 } else { 2 }; let pg = ease(self.page_a) * m; let left = match l.left { Some(s) => format!("{} left", wait_text(s)), None => "Working out the time…".into() }; let pc = format!("{:.0}%", (l.bar * 100.).floor()); let teal = self.dash == 7; let bar = |d: &mut D, x: f32, y: f32, bw: f32, h: f32, a: f32| { d.r([x - 2., y - 2., bw + 4., h + 4.], c(0x5a6266), a); d.r([x, y, bw, h], c(0x20262a), a); let (t, u) = if teal { (c(0x2ff2a8), c(0x22cf8c)) } else { (c(0x9be02c), c(0x4d9606)) }; d.v([x, y, (bw * l.bar).max(3.), h], t, u, a, 0.); };
            if pg > 0.004 { d.r([0., 0., w, 720.], BLACK, 0.80 * pg); let r = [365. + ox, 190., 550., 330.]; if teal { self.aurora_box(d, r, "Load Games from USB", pg); } else { d.v(r, c(0xf4faf8), c(0xccd4d4), pg, 0.); d.v([r[0], r[1], 550., 46.], c(0x9aa2a6), c(0x5c656a), pg, 0.); d.t(f, "Load Games from USB", r[0] + 24., r[1] + 23., 22., WHITE3, pg, 0.); } let ink = c(0x26292b); let t = d.fit(f, &if l.of > 1 { format!("{}  ({} of {})", l.name, l.at, l.of) } else { l.name.clone() }, 24., 500.); d.t(f, &t, r[0] + 26., r[1] + 96., 24., ink, pg, 0.); bar(d, r[0] + 28., r[1] + 130., 494., 20., pg); d.t(f, &pc, r[0] + 26., r[1] + 178., 21., ink, pg, 0.); d.tr(f, &left, r[0] + 524., r[1] + 178., 21., ink, pg, 0.); d.lines(f, if l.checking { "Checking that the copy is perfect." } else { "Copying to this PC. Leave the USB drive plugged in." }, r[0] + 26., r[1] + 226., 19., 500., 27., ink, pg * 0.75, 0.);
                let x = d.hint(self.button('B'), f, "Keep Loading in the Background", r[0] + 10., 546., 18., WHITE3, pg); d.hint(self.button('X'), f, if self.sure { "Press again to cancel" } else { "Cancel" }, x, 546., 18., WHITE3, pg); }
            let a = (m - pg) * (1. - self.note_a) * (1. - p) * (1. - inf); if a > 0.004 && self.dash != 6 { let x = w / 2. - 130.; let y = if self.dash == 1 { 672. } else if self.dash == 7 { 610. } else { 684. }; if self.dash != 7 { d.v([x - 16., y - 14., 292., 38.], c(0x2c3033), c(0x15181a), 0.85 * a, 8.); let t = d.fit(f, &format!("Loading {}", l.name), 14., 200.); d.t(f, &t, x, y - 1., 14., WHITE3, a, 0.); d.tr(f, &pc, x + 260., y - 1., 14., WHITE3, a, 0.); bar(d, x, y + 12., 260., 5., a); } } }
        // messages: the pill with the ring
        if self.note_a > 0.004 { let a = ease(self.note_a); let f = if matches!(self.dash, 1 | 2 | 6) { 1 } else { 2 }; d.art.font = f; let v = d.art.wrap(&self.note, 19., 330.); let tw = v.iter().map(|l| d.art.width(l, 19.)).fold(0f32, f32::max); let full = tw + 112.; let k = ease((self.note_a - 0.25) / 0.75); let bw = mix(70., full, k); let r = [w / 2. - full / 2., 587., bw, 70.]; let r = [w / 2. - r[2] / 2., r[1], r[2], r[3]]; d.soft([r[0], r[1], bw, 70.], 26., WHITE3, 0.22 * a); d.v([r[0] - 2.5, r[1] - 2.5, bw + 5., 75.], c(0xd8dcda), c(0x8f9492), a, 37.); d.v(r, c(0x474c4b), c(0x2e3231), a, 35.);
            let q = r[0] + 35.; d.v([q - 29., 593., 58., 58.], c(0x9aa09e), c(0x3a3f3d), a, 29.); d.v([q - 29., 593., 29., 29.], c(0xb8f03a), c(0x6cb80e), a, 0.); d.v([q - 24., 598., 48., 48.], c(0x1c201e), c(0x1c201e), a, 24.); d.ic("orb", 2, q, 622., 44., WHITE3, a); let h = 24.; let y = 622. - (v.len() as f32 - 1.) * h / 2.; for (i, l) in v.iter().take(2).enumerate() { d.t(f, l, r[0] + 78., y + i as f32 * h, 19., WHITE3, a * k, 0.); } }
    }
    /// The Xbox starting up. 3 seconds.
    fn draw_boot(&self, d: &mut D, w: f32) {
        let t = self.clock; let cx = w / 2.; let word = |d: &mut D, y: f32, z: f32, a: f32, old: bool| { let g = if old { c(0x77bd22) } else { c(0x5cb81e) }; let e = d.wide(3, "XBOX", z); let f = d.wide(3, " 360", z); let x = cx - (e + f) / 2.; for o in [0., 0.8, 1.6] { d.t(3, "XBOX", x + o, y, z, g, a, 0.); } d.t(3, " 360", x + e, y, z, c(0x9aa09c), a, 0.); };
        if self.dash <= 2 { let a = ease((t - 0.35) / 0.7); let z = mix(330., 212., ease((t - 0.2) / 1.1)); for i in 0..5 { let k = ((t * 0.7 + i as f32 * 0.2) % 1.0) * 700. + 120.; d.v([cx - k / 2., 292. - k / 2., k, k], WHITE3, c(0xc8f0a0), 0.10 * (1. - k / 820.) * a, k / 2.); } d.soft([cx - z / 2., 292. - z / 2., z, z], 90., WHITE3, 0.8 * a); d.ic("orb", 2, cx, 292., z, WHITE3, a); word(d, 464., 92., ease((t - 1.0) / 0.6), true); }
        else { let roll = ease((t - 0.1) / 1.0); let (x, y) = (cx - 40. + 40. * roll, mix(-120., 288., roll)); let r = 1. - ease((t - 1.15) / 0.55); if r > 0.01 { let k = mix(560., 760., roll); let i = d.art.icon_in(d.g, "ribbons", 2); d.b.add(i, [x - k * 0.50, y - k * 0.86, k, k], Look::alpha(r * ease(t / 0.3))); } d.soft([cx - 130., 592., 260., 26.], 60., BLACK, 0.30 * roll); let z = 238.; d.ic("ball", 2, x, y, z, WHITE3, 1.); d.ic("orb", 2, x, y, z, WHITE3, ease((t - 1.05) / 0.35)); word(d, 494., 96., ease((t - 1.35) / 0.5), false); }
    }

    pub(super) fn draw_x(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch) -> Globals {
        let w = g_width(g); let boot = matches!(self.dash, 1..=5); let mut d = D { g, art, b }; let mut black = 0f32; let mut m = 1f32; let depth = ease(self.depth.min(1.));
        let (xs, xs2) = if self.dash == 1 { self.blade_places(w) } else { Default::default() }; let mut gl = Globals { view: [w, 720., self.time, 0.], mode: [self.dash as f32, self.time, if self.dash == 1 { ease(self.list_a * 1.5) } else { depth }, self.cat_pos], xs, xs2, ..Default::default() };
        match self.phase {
            Phase::Intro => { if boot { gl.mode = [if self.dash <= 2 { 20. } else { 21. }, self.time, self.clock, 0.]; self.draw_boot(&mut d, w); d.r([0., 0., w, 720.], if self.dash <= 2 { WHITE3 } else { WHITE3 }, ease((self.clock - 2.65) / 0.35)); } else { m = 0.; d.r([0., 0., w, 720.], BLACK, 1.); let a = ease((self.clock - 0.2) / 0.5) * ease((3. - self.clock) / 0.4); let t = DASHES[self.dash].0; d.tc(2, t, w / 2., 352., 40., WHITE3, a, 0.); } if self.sw.is_none() { black = if boot { 1. - ease(self.clock / 0.35) } else { 0. }; } }
            Phase::Menu => { m = ease((self.clock - 0.12) / 0.5); }
            Phase::Leaving => { m = 1. - ease(self.clock / 0.4); black = ease((self.clock - 0.35) / 0.55); }
            Phase::Gone => { m = 0.; black = 1.; }
            Phase::Returning => { m = ease((self.clock - 0.2) / 0.6); black = 1. - ease(self.clock / 0.6); }
        }
        if self.phase != Phase::Intro {
            match self.dash { 1 => self.draw_blades(&mut d, w, m), 2 | 3 | 6 => self.draw_channels(&mut d, w, m), 4 | 5 => self.draw_metro(&mut d, w, m), 7 => self.draw_aurora(&mut d, w, m), _ => self.draw_xex(&mut d, w, m) }
            self.draw_windows(&mut d, w, m); d.art.font = 0; let k = ease(self.typing.a) * m; self.draw_typing(d.g, d.art, d.b, w, k);
            if self.phase == Phase::Menu && boot && self.cfg.intro && self.clock < 0.6 { d.r([0., 0., w, 720.], WHITE3, 1. - ease(self.clock / 0.55)); }
        }
        if let Some(t) = self.sw { black = black.max(ease(t / 0.28)); } if black > 0.002 { d.r([0., 0., w, 720.], BLACK, black); }
        d.art.font = if matches!(self.dash, 1 | 2 | 6) { 1 } else { 2 }; self.draw_start(d.g, d.art, d.b, w); self.draw_setup(d.g, d.art, d.b, w); d.art.font = 0; self.draw_guide(d.g, d.art, d.b, w); gl
    }
}
