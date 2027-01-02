//! The Guide: what the Xbox button opens over a game or a menu. Every dashboard has its own look,
//! the PS3 style gets what the PS button did there: the crossbar over the dimmed game.
use super::{dash::*, *};

/// The game's last picture, shown behind the Guide.
pub struct Shot(pub TexId);
struct Leaf { title: String, note: String, list: List }
pub(super) struct Tab { name: &'static str, icon: &'static str, first: List }
#[derive(Default)]
pub struct Guide {
    pub open: bool, a: f32, pub game: Option<usize>, shot: Option<TexId>, tabs: Vec<Tab>, tab: usize, tab_pos: f32, leaf: Vec<Leaf>, page_a: f32, before: usize,
    /// the game is being ended: fade to black and wait
    leaving: bool, dark: f32, /** the picture of this moment is saved */ snapped: bool,
}
impl Guide {
    pub fn seen(&self) -> bool { self.open || self.a > 0. || self.leaving }
    /// 0 = closed, 1 = fully open
    pub fn shown(&self) -> f32 { ease(self.a) }
    /// Still on its way out? The game may go on once this is false.
    pub fn done(&self) -> bool { !self.open && self.a <= 0. && !self.leaving }
    pub fn in_game(&self) -> bool { self.game.is_some() }
    pub fn end(&mut self) { self.open = false; self.a = 0.; self.leaving = false; self.game = None; self.dark = 0.; }
    /// The picture is not needed any more.
    pub fn take_shot(&mut self) -> Option<TexId> { if self.done() { self.shot.take() } else { None } }
}
fn ask(title: &str, note: &str, a: Act) -> Leaf { Leaf { title: title.into(), note: note.into(), list: List { items: vec![Item::new(Pic::Icon("none"), "Yes", "", a), Item::new(Pic::Icon("none"), "No", "", Act::Stay)], sel: 1, pos: 1. } } }
/// Modern Warfare 2 and Black Ops have a cheat menu in the emulator.
pub(super) fn has_cheats(id: u32) -> bool { matches!(id, 0x41560817 | 0x41560855) }

impl Menu {
    /// The button was pressed. In a game the main program calls guide_over instead.
    pub(super) fn guide_button(&mut self) -> Option<Do> {
        if self.guide.leaving { return None; }
        if self.guide.open { return self.shut(false); }
        if self.phase != Phase::Menu || self.sw.is_some() || self.typing.open || self.guide.seen() { return None; }
        self.guide.game = None; self.fill(); None
    }
    /// Opens the Guide over the game with this number. Gives back an old picture that can be thrown away.
    pub fn guide_over(&mut self, i: usize, shot: Option<Shot>) -> Option<TexId> { let old = self.guide.shot.take(); self.guide.shot = shot.map(|s| s.0); self.guide.game = Some(i); self.guide.a = 0.; self.guide.snapped = false; self.fill(); old }
    /// The picture was saved.
    pub fn snapped(&mut self) { if !self.guide.in_game() || !self.guide.open { return; } self.guide.snapped = true; let old: Vec<usize> = self.guide.tabs.iter().map(|t| t.first.sel).collect(); self.guide.tabs = self.guide_tabs(); for (t, s) in self.guide.tabs.iter_mut().zip(old) { t.first.sel = s.min(t.first.items.len() - 1); t.first.pos = t.first.sel as f32; } }
    fn fill(&mut self) {
        self.guide.tabs = self.guide_tabs(); self.guide.leaf.clear(); self.guide.tab = if self.dash == 0 { 2 } else { self.guide.tabs.len().min(3) / 2 }; self.guide.tab_pos = self.guide.tab as f32;
        self.guide.open = true; self.guide.leaving = false; self.guide.dark = 0.; self.guide.page_a = 0.; self.sounds.push(Snd::Panel);
    }
    fn shut(&mut self, cheats: bool) -> Option<Do> { self.guide.open = false; self.sounds.push(Snd::Back); self.guide.in_game().then_some(Do::Resume(cheats)) }
    fn guide_tabs(&self) -> Vec<Tab> {
        let it = |p, t: &str, s: String, a| Item::new(Pic::Icon(p), t, s, a); let (ps, now) = (self.dash == 0, self.guide.game); let g = &self.lib.games; let vol = |v: u32| if v == 0 { "Off".into() } else { v.to_string() };
        let first = |items: Vec<Item>| List { items, sel: 0, pos: 0. };
        let mut main = vec![]; if let Some(i) = now { main.push(it("play", if ps { "Resume Game" } else { "Resume" }, g.get(i).map_or(String::new(), |g| g.name.clone()), Act::Resume)); }
        let of = now.or_else(|| match self.item().act { Act::Play(i) | Act::GameInfo(i) => Some(i), _ => None }).or((!g.is_empty()).then_some(0)).filter(|i| g.get(*i).is_some_and(|g| !g.achievements.is_empty()));
        if let Some(i) = of { let p = g[i].points(); let mut t = it("trophies", if ps { "Trophies" } else { "Achievements" }, if now.is_some() { format!("{} of {}", p.2, p.3) } else { g[i].name.clone() }, Act::Open).id("ach"); t.kids = g[i].achievements.iter().enumerate().map(|(k, a)| Item::new(if a.badge.is_empty() { Pic::Icon(if a.done { "gold" } else { "locked" }) } else { Pic::Badge(i, k) }, a.name.clone(), format!("{} G", a.score), Act::TrophyInfo(i, k))).collect(); main.push(t); }
        if let Some(i) = now { if self.cheats(i) && g.get(i).is_some_and(|g| has_cheats(g.id)) { main.push(it("cheat", "Cheat Menu", String::new(), Act::CheatsNow)); } main.push(if self.guide.snapped { it("camera", "Picture Saved", String::new(), Act::None).id("snap") } else { it("camera", "Take a Picture", String::new(), Act::Snap).id("snap") }); }
        let (s, _, n) = self.score(); let mut me = it("user", if ps { "Profile" } else { "Gamer Profile" }, self.lib.gamertag.clone(), Act::Open).id("me"); let t: u64 = self.cfg.played.values().sum();
        me.kids = vec![it("user", "Name", if self.lib.gamertag.is_empty() { "Player".into() } else { self.lib.gamertag.clone() }, Act::None), it("words", "Motto", if self.cfg.motto.is_empty() { "None".into() } else { self.cfg.motto.clone() }, Act::None), it("gold", "Gamerscore", s.to_string(), Act::None), it("trophies", "Achievements", n.to_string(), Act::None), it("clock", "Time Played", spent(t), Act::None)];
        let friends = it("friends", "Crossbar Live", self.live_words(), Act::Live).id("live"); if !ps || now.is_some() { main.push(friends.clone()); } if !ps { main.push(me.clone()); } if now.is_some() { main.push(if ps { it("power", "Quit Game", String::new(), Act::Ask(Box::new(Act::Leave))) } else { it("screen", self.leave_name(), String::new(), Act::Ask(Box::new(Act::Leave))) }); }
        let mut games: Vec<Item> = g.iter().enumerate().filter(|(i, _)| Some(*i) != now).take(12).map(|(i, x)| Item::new(Pic::Cover(i), x.name.clone(), "", if now.is_some() { Act::Ask(Box::new(Act::Switch(i))) } else { Act::Switch(i) }).id(x.file())).collect(); if games.is_empty() { games.push(it("disc", "No other games", String::new(), Act::None)); }
        let mut set = vec![it("music", "Menu Music", vol(if ps { self.cfg.music } else { self.cfg.music360 }), Act::Setting(Set::Music)), it("speaker", "Menu Sounds", vol(self.cfg.sounds), Act::Setting(Set::Sounds)), it("clock", "Clock", if self.cfg.clock24 { "24 hours" } else { "12 hours" }.into(), Act::Setting(Set::Clock))];
        let off = it("power", if ps { "Turn Off System" } else { "Turn Off" }, String::new(), Act::Ask(Box::new(Act::TurnOff))); let tab = |name, icon, v| Tab { name, icon, first: first(v) };
        if ps { if main.is_empty() && g.is_empty() { main.push(it("disc", "No games found", String::new(), Act::None)); } if now.is_none() { main.extend(games.clone()); } else { let mut f = it("game", "Other Games", String::new(), Act::Open).id("games"); f.kids = games; main.insert(main.len() - 1, f); } return vec![tab("Users", "user", vec![me, friends, off]), tab("Settings", "settings", set), tab("Game", "game", main)]; }
        set.push(off); vec![tab("Games", "game", games), tab("Xbox Guide", "orb", main), tab("Settings", "settings", set)]
    }
    fn leave_name(&self) -> &'static str { ["Quit Game", "Xbox Dashboard", "Return to Dashboard", "Return to Aurora", "Exit to XeXMenu"][match self.dash { 0 => 0, 1..=5 => 1, d => d - 4 }] }
    fn guide_list(&self) -> &List { self.guide.leaf.last().map_or(&self.guide.tabs[self.guide.tab].first, |l| &l.list) }
    fn guide_list_mut(&mut self) -> &mut List { let t = self.guide.tab; match self.guide.leaf.last_mut() { Some(l) => &mut l.list, None => &mut self.guide.tabs[t].first } }
    /// Takes back a loudness that was only tried out.
    fn undo(&mut self) { if let Act::Pick(s, _) = self.guide_list().items[0].act { let b = self.guide.before; self.apply(s, b); } }
    pub(super) fn press_guide(&mut self, k: Key, held: bool) -> Option<Do> {
        if self.guide.leaving { return None; } let flat = self.guide.leaf.is_empty(); let n = self.guide.tabs.len();
        match k {
            Key::Up | Key::Down => { let l = self.guide_list_mut(); let (old, m) = (l.sel, l.items.len()); l.sel = if k == Key::Up { old.saturating_sub(1) } else { (old + 1).min(m - 1) }; if l.sel != old { let a = l.items[l.sel].act.clone(); self.sounds.push(Snd::Move); if let Act::Pick(s, v) = a { self.apply(s, v); } } }
            Key::Left | Key::Right | Key::TabLeft | Key::TabRight if flat => { let to = if matches!(k, Key::Left | Key::TabLeft) { self.guide.tab.saturating_sub(1) } else { (self.guide.tab + 1).min(n - 1) }; if to != self.guide.tab { self.guide.tab = to; self.guide.page_a = 0.; self.sounds.push(Snd::Tab); } }
            Key::Back | Key::Left if !held && !flat => { self.undo(); self.guide.leaf.pop(); self.guide.page_a = 0.; self.sounds.push(Snd::Back); }
            Key::Back if !held => return self.shut(false),
            // Y was "Xbox Dashboard" in the original
            Key::Options if !held && flat && self.guide.in_game() => self.push_leaf(Act::Ask(Box::new(Act::Leave))),
            Key::Enter | Key::Done if !held => { let a = self.guide_list().items[self.guide_list().sel].act.clone(); return self.run_guide(a); }
            _ => {}
        }
        None
    }
    fn push_leaf(&mut self, a: Act) {
        let it = self.guide_list().items[self.guide_list().sel].clone();
        let l = match a {
            Act::Ask(a) => { let loading = self.loading.is_some(); match *a { Act::Leave => ask(self.leave_name(), "Do you want to quit the game? Anything you have not saved will be lost.", Act::Leave), Act::Switch(i) => ask(&self.lib.games.get(i).map_or(String::new(), |g| g.name.clone()), "Do you want to quit this game and start the other one? Anything you have not saved will be lost.", Act::Switch(i)),
                a => ask(if self.dash == 0 { "Turn Off System" } else { "Turn Off" }, if loading { "A game is still loading from USB. Do you want to stop it and close Crossbar?" } else if self.guide.in_game() { "Do you want to quit the game and close Crossbar? Anything you have not saved will be lost." } else { "Do you want to close Crossbar?" }, a) } }
            Act::Setting(s) => { let v = self.value(s); self.guide.before = v; Leaf { title: it.title, note: String::new(), list: List { items: Self::choices(s).into_iter().enumerate().map(|(i, t)| Item::new(Pic::Icon("none"), t, if i == v { "Now" } else { "" }, Act::Pick(s, i))).collect(), sel: v, pos: v as f32 } } }
            _ => Leaf { title: it.title, note: String::new(), list: List { items: it.kids, sel: 0, pos: 0. } },
        };
        self.guide.leaf.push(l); self.guide.page_a = 0.; self.sounds.push(Snd::Page);
    }
    fn run_guide(&mut self, a: Act) -> Option<Do> {
        match a {
            Act::Snap => { self.sounds.push(Snd::Enter); return Some(Do::Snap); }
            Act::Live => self.open_live(), Act::Resume => return self.shut(false), Act::CheatsNow => return self.shut(true),
            Act::Stay => { self.guide.leaf.pop(); self.guide.page_a = 0.; self.sounds.push(Snd::Back); }
            Act::Open | Act::Ask(_) | Act::Setting(_) => self.push_leaf(a),
            Act::Pick(s, v) => { self.apply(s, v); self.guide.leaf.pop(); let (t, l) = (self.guide.tab, self.guide.tabs[self.guide.tab].first.sel); self.guide.tabs = self.guide_tabs(); self.guide.tabs[t].first.sel = l; self.guide.tabs[t].first.pos = l as f32; self.guide.page_a = 0.; self.build(); self.sounds.push(Snd::Enter); return Some(Do::Saved); }
            Act::Leave => { self.guide.leaving = true; self.sounds.push(Snd::Enter); return Some(Do::Leave(None)); }
            Act::Switch(i) if self.guide.in_game() => { self.guide.leaving = true; self.sounds.push(Snd::Enter); return Some(Do::Leave(Some(i))); }
            Act::Switch(i) if i < self.lib.games.len() => { self.guide.end(); self.stack.clear(); self.panel.open = false; self.info.open = false; self.page = false; return self.run(Act::Play(i)); }
            Act::TurnOff => { self.guide.leaving = self.guide.in_game(); self.sounds.push(Snd::Back); return Some(Do::TurnOff); }
            _ => {}
        }
        None
    }
    /// Starts a game without any button, after another one ended.
    pub fn start(&mut self, i: usize) -> Option<Do> { if i >= self.lib.games.len() { return None; } self.stack.clear(); self.old = None; self.phase = Phase::Menu; self.clock = 9.; self.run(Act::Play(i)) }
    pub(super) fn tick_guide(&mut self, dt: f32) {
        let g = &mut self.guide; let to = g.open as u8 as f32; let step = dt / if g.open { 0.26 } else { 0.18 }; g.a = if to > g.a { (g.a + step).min(1.) } else { (g.a - step).max(0.) };
        go(&mut g.tab_pos, g.tab as f32, dt * 0.85); go(&mut g.page_a, 1., dt * 0.8); g.dark = if g.leaving { (g.dark + dt / 0.45).min(1.) } else { 0. };
        for t in &mut g.tabs { go(&mut t.first.pos, t.first.sel as f32, dt); } for l in &mut g.leaf { go(&mut l.list.pos, l.list.sel as f32, dt); }
    }

    // ---- drawing ----
    /// Over a game nothing else is drawn, only its last picture.
    pub(super) fn guide_only(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32) -> Option<Globals> {
        if self.phase != Phase::Gone || !self.playing || !self.guide.in_game() { return None; }
        b.add(WHITE, [0., 0., w, 720.], Look::color([0., 0., 0., 1.])); if let Some(t) = self.guide.shot { let (a, c) = g.get(t); let v = (1. - 720. / w * a / c).max(0.) / 2.; b.add(t, [0., 0., w, 720.], Look { uv: [0., v, 1., 1. - v], ..Look::alpha(1.) }); }
        self.draw_guide(g, art, b, w); if self.page_live.a > 0. { self.draw_live(g, art, b, w); self.draw_typing(g, art, b, w, ease(self.typing.a)); } Some(Globals { view: [w, 720., self.time, 0.], ..Default::default() })
    }
    pub(super) fn draw_guide(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32) {
        if !self.guide.seen() || self.guide.tabs.is_empty() { return; }
        let k = ease(self.guide.a); let mut d = D { g, art, b };
        match self.dash { 0 => self.guide_ps3(&mut d, w, k), 1 => self.guide_blade(&mut d, w, k), 2..=5 => self.guide_page(&mut d, w, k), 6 => self.guide_freestyle(&mut d, w, k), 7 => self.guide_aurora(&mut d, w, k), _ => self.guide_xex(&mut d, w, k) }
        d.art.font = 0; if self.guide.dark > 0. { d.r([0., 0., w, 720.], BLACK, ease(self.guide.dark)); }
    }
    fn guide_time(&self) -> String { let n = now(); super::clock(n.hour, n.minute, self.cfg.clock24) }
    fn face(&self) -> Pic { if self.me.is_some() { Pic::Me } else { Pic::Icon("user") } }
    fn game_name(&self) -> String { self.guide.game.and_then(|i| self.lib.games.get(i)).map_or(String::new(), |g| g.name.clone()) }
    /// Title, sentence above the list, list.
    fn guide_now(&self) -> (String, &str, &List) { match self.guide.leaf.last() { Some(l) => (l.title.clone(), &l.note, &l.list), None => (self.guide.tabs[self.guide.tab].name.into(), "", &self.guide.tabs[self.guide.tab].first) } }
    /// What the chosen achievement is for.
    fn guide_about(&self, l: &List) -> Option<(Pic, String, String, String)> { let it = &l.items[l.sel.min(l.items.len() - 1)]; if !matches!(it.act, Act::TrophyInfo(..)) { return None; } let (t, r, s) = self.about(it); Some((it.pic, t, r.get(1).map_or(String::new(), |x| x.1.clone()), s)) }

    /// 2005: the silver blade that comes in from the left.
    fn guide_blade(&self, d: &mut D, w: f32, k: f32) {
        let (title, note, l) = self.guide_now(); let p = ease(self.guide.page_a); let ink = c(0x191b19); let flat = self.guide.leaf.is_empty();
        d.r([0., 0., w, 720.], BLACK, 0.55 * k); let x = -970. * (1. - k); let q = |r: [f32; 4]| [r[0] + x, r[1], r[2], r[3]];
        d.v(q([-10., 0., 900., 720.]), c(0xd3d5d2), c(0xb9bbb8), 1., 0.); for i in 0..60 { let y = 96. + i as f32 * 7.9; d.r(q([0., y, 890., 1.]), if i % 3 == 0 { WHITE3 } else { BLACK }, 0.05); }
        d.v(q([-10., 0., 905., 92.]), c(0x4d5148), c(0x8a8e88), 1., 0.); d.v(q([-10., 568., 895., 152.]), c(0x555a55), c(0x8b918b), 1., 0.); d.r(q([-10., 91., 895., 2.]), c(0x2a2c2a), 0.8); d.r(q([-10., 93., 895., 1.5]), WHITE3, 0.8); d.r(q([-10., 567., 890., 2.]), c(0x2a2c2a), 0.8);
        let t = d.art.icon_in(d.g, "guide", 2); d.b.add(t, [874. + x, 0., 720., 720.], Look::alpha(1.)); d.ic("score", 1, 917. + x, 146., 22., c(0x6f7672), 1.); d.tv(1, if self.lib.gamertag.is_empty() { "Player" } else { &self.lib.gamertag }, 905. + x, 300., 25., c(0x202220), 1.); d.tr(1, &self.guide_time(), 865. + x, 73., 23., WHITE3, 1., 0.3);
        if flat { let mut tx = 105. + x; for (i, t) in self.guide.tabs.iter().enumerate() { let s = (1. - (i as f32 - self.guide.tab_pos).abs()).max(0.); tx += d.t(1, t.name, tx, 72., 25., WHITE3, mix(0.45, 1., s), 0.3) + 34.; } } else { let t = d.fit(1, &title, 27., 600.); d.t(1, &t, 105. + x, 72., 27., WHITE3, 1., 0.3); }
        let mut y = 104.; if !note.is_empty() { y += 10. + d.lines(1, note, 105. + x, 128., 22., 380., 31., ink, p, 0.) + 18.; }
        let covers = matches!(l.items[0].pic, Pic::Cover(_) | Pic::Badge(..)); let h = if covers { 49. } else { 41. }; self.rows(d, l, Rows { x: 100. + x, y, w: 385., h, n: if covers { 9. } else { 11. }, kind: 1, value: true }, 1., p);
        self.gamercard(d, 505. + x, 106., 360., 1, 1.);
        if let Some((pic, t, when, text)) = self.guide_about(l) { self.thumb(d, pic, [505. + x, 268., 84., 84.], 3., ink, p); d.art.font = 1; for (i, t) in d.art.wrap(&t, 22., 260.).iter().take(3).enumerate() { d.t(1, t, 604. + x, 284. + i as f32 * 27., 22., ink, p, 0.); } d.t(1, &when, 505. + x, 380., 19., ink, p * 0.75, 0.); d.lines(1, &text, 505. + x, 412., 20., 360., 28., ink, p, 0.); }
        else if let Some((c, _)) = self.guide.game.and_then(|i| self.covers.get(i).copied().flatten()) { d.r([503. + x, 268., 364., 262.], BLACK, 0.35); d.crop(c, [505. + x, 270., 360., 258.], 0., 1., 1.); }
        if l.items.len() > 11 { let n = self.count(l); d.tr(1, &n, 865. + x, 548., 18., ink, 0.7, 0.); }
        if flat && self.guide.in_game() { d.ic(self.button('Y'), 0, 118. + x, 594., 29., WHITE3, 1.); d.t(1, "Xbox Dashboard", 140. + x, 594., 23., WHITE3, 1., 0.3); }
        d.ic(self.button('B'), 0, 852. + x, 594., 29., WHITE3, 1.); d.tr(1, "Back", 832. + x, 594., 23., WHITE3, 1., 0.3); d.ic(self.button('A'), 0, 869. + x, 623., 29., WHITE3, 1.); d.tr(1, "Select", 849. + x, 623., 23., WHITE3, 1., 0.3);
    }

    /// 2008 to 2012: a page in the middle, the next ones stand at its sides.
    fn guide_page(&self, d: &mut D, w: f32, k: f32) {
        let ox = (w - 1280.) / 2.; let f = if self.dash == 2 { 1 } else { 2 }; let flat = self.guide.leaf.is_empty(); let up = (1. - k) * 26.; let (title, note, l) = self.guide_now(); let ink = c(0x26292b); let p = k * ease(self.guide.page_a);
        d.r([0., 0., w, 720.], BLACK, 0.76 * k); let green = if self.dash == 5 { 5 } else { 3 }; let (x0, y0, hh) = (365. + ox, 98. + up, 514.);
        if flat { for side in [-1i32, 1] { let to = self.guide.tab as i32 + side; if to < 0 || to >= self.guide.tabs.len() as i32 { continue; } let t = &self.guide.tabs[to as usize]; let x = if side < 0 { x0 - 74. } else { x0 + 550. + 12. }; let r = [x, y0 + 34., 62., hh - 68.]; d.v(r, c(0x9aa2a6), c(0x5c656a), 0.80 * k, 0.); d.ic(t.icon, if t.icon == "orb" { 2 } else { 1 }, x + 31., y0 + 72., 38., WHITE3, k); let tw = d.wide(f, t.name, 22.); d.tv(f, t.name, x + 31., y0 + hh / 2. - tw / 2. + 12., 22., WHITE3, k); } }
        self.thumb(d, self.face(), [x0 + 251., y0 - 58., 48., 48.], 0., WHITE3, k); let t = d.fit(f, &title, 22., 228.); d.t(f, &t, x0 + 24., y0 - 24., 22., WHITE3, k, 0.); d.tr(f, &self.guide_time(), x0 + 526., y0 - 24., 21., WHITE3, k, 0.);
        d.soft([x0, y0 + 6., 550., hh], 34., BLACK, 0.5 * k); d.v([x0, y0, 550., hh], c(0xf4faf8), c(0xccd4d4), k, 0.);
        let about = self.guide_about(l); let ach = about.is_some(); let mut y = y0;
        if let Some((pic, t, when, text)) = about { d.v([x0, y0, 550., 150.], c(0x8a9296), c(0x5a6369), k, 0.); self.thumb(d, pic, [x0 + 20., y0 + 20., 76., 76.], 0., WHITE3, p); let t = d.fit(f, &t, 21., 420.); d.t(f, &t, x0 + 112., y0 + 32., 21., WHITE3, p, 0.); d.t(f, &when, x0 + 112., y0 + 60., 17., WHITE3, p * 0.75, 0.); d.art.font = f; for (i, t) in d.art.wrap(&text, 17., 420.).iter().take(3).enumerate() { d.t(f, t, x0 + 112., y0 + 88. + i as f32 * 23., 17., WHITE3, p, 0.); } y += 150.; }
        else if flat || !note.is_empty() { // the player, or the question
            d.v([x0, y0, 550., 104.], c(0x8a9296), c(0x5a6369), k, 0.); if note.is_empty() { self.thumb(d, self.face(), [x0 + 18., y0 + 17., 70., 70.], 0., WHITE3, k); let t = if self.lib.gamertag.is_empty() { "Player" } else { &self.lib.gamertag }; d.t(f, t, x0 + 104., y0 + 36., 25., WHITE3, k, 0.); let sw = d.t(f, &self.score().0.to_string(), x0 + 104., y0 + 69., 19., WHITE3, k * 0.9, 0.); d.ic("score", 1, x0 + 120. + sw, y0 + 69., 19., WHITE3, k * 0.9); let g = self.game_name(); let g = d.fit(f, &g, 18., 250.); d.tr(f, &g, x0 + 526., y0 + 69., 18., WHITE3, k * 0.9, 0.); }
            else { d.lines(f, note, x0 + 24., y0 + 28., 19., 505., 27., WHITE3, p, 0.); } y += 104.; }
        let big = matches!(l.items[0].pic, Pic::Cover(_) | Pic::Badge(..)); let h = if big { 52. } else { 46. }; let n = ((y0 + hh - y - 4.) / h).floor(); self.rows(d, l, Rows { x: x0, y, w: 550., h, n, kind: green, value: true }, 1., p); if ach || l.items.len() > n as usize { let n = self.count(l); d.tr(f, &n, x0 + 550., y0 + hh + 26., 17., WHITE3, k * 0.8, 0.); }
        let _ = ink; let mut x = x0 + 12.; for (b, t) in [('A', "Select"), ('B', "Back"), ('Y', "Xbox Dashboard")] { if b == 'Y' && !(flat && self.guide.in_game()) { continue; } x = d.hint(self.button(b), f, t, x, y0 + hh + 26., 19., WHITE3, k); }
    }

    /// Freestyle had its own small window in games, black glass with a metal edge.
    fn guide_freestyle(&self, d: &mut D, w: f32, k: f32) {
        let (title, note, l) = self.guide_now(); let p = k * ease(self.guide.page_a); let flat = self.guide.leaf.is_empty(); let r = [(w - 760.) / 2., 104. + (1. - k) * 30., 760., 500.]; let ink = c(0xd2dade);
        d.r([0., 0., w, 720.], BLACK, 0.52 * k); d.soft([r[0], r[1] + 8., r[2], r[3]], 40., BLACK, 0.8 * k); d.v(r, c(0x1c1f22), c(0x050505), 0.94 * k, 5.); d.frame(r, 1.5, c(0x7a7a7a), 0.8 * k); d.v([r[0], r[1], r[2], 52.], c(0xb4b4b4), c(0x5c5c5c), k, 3.); d.r([r[0] + 3., r[1] + 2., r[2] - 6., 1.], WHITE3, 0.6 * k); for (x, y) in [(13., 12.), (r[2] - 13., 12.), (13., 40.), (r[2] - 13., 40.)] { d.v([r[0] + x - 3., r[1] + y - 3., 6., 6.], c(0xe0e0e0), c(0x404040), k, 3.); }
        if flat { let mut x = r[0] + 34.; for (i, t) in self.guide.tabs.iter().enumerate() { let s = (1. - (i as f32 - self.guide.tab_pos).abs()).max(0.); let n = if t.icon == "orb" { "Freestyle Guide" } else { t.name }; x += d.t(1, n, x, r[1] + 26., 22., c(0x1e1e1e), k * mix(0.45, 1., s), 0.) + 30.; } } else { let t = d.fit(1, &title, 23., 540.); d.t(1, &t, r[0] + 34., r[1] + 26., 23., c(0x1e1e1e), k, 0.); } d.tr(1, &self.guide_time(), r[0] + r[2] - 34., r[1] + 26., 20., c(0x1e1e1e), k, 0.);
        let side = r[0] + 470.; let mut y = r[1] + 66.; if !note.is_empty() { y += 14. + d.lines(1, note, r[0] + 34., y + 18., 20., 410., 29., ink, p, 0.) + 12.; }
        self.rows(d, l, Rows { x: r[0] + 24., y, w: 424., h: 46., n: ((r[1] + r[3] - 54. - y) / 46.).floor(), kind: 2, value: true }, 1., p);
        if let Some((pic, t, when, text)) = self.guide_about(l) { self.thumb(d, pic, [side, r[1] + 76., 84., 84.], 0., ink, p); d.art.font = 1; let v = d.art.wrap(&t, 21., 256.); for (i, t) in v.iter().take(2).enumerate() { d.t(1, t, side, r[1] + 186. + i as f32 * 27., 21., WHITE3, p, 0.); } d.t(1, &when, side, r[1] + 242., 17., ink, p * 0.75, 0.); d.lines(1, &text, side, r[1] + 274., 18., 256., 26., ink, p, 0.); }
        else { let (i, name) = (self.guide.game, self.game_name()); if let Some(i) = i { if i < self.lib.games.len() { self.case(d, i, [side + 40., r[1] + 76., 176., 248.], k, 0.); let t = d.fit(1, &name, 18., 256.); d.tc(1, &t, side + 128., r[1] + 350., 18., WHITE3, k, 0.); } } else { self.thumb(d, self.face(), [side + 52., r[1] + 90., 150., 150.], 0., ink, k); let t = self.lib.gamertag.clone(); d.tc(1, &t, side + 128., r[1] + 270., 21., WHITE3, k, 0.); }
            let s = self.score().0.to_string(); let sw = d.wide(1, &s, 18.); d.ic("score", 1, side + 128. - sw / 2. - 12., r[1] + 384., 17., ink, k); d.t(1, &s, side + 128. - sw / 2. + 2., r[1] + 384., 18., ink, k, 0.); }
        let mut x = r[0] + 40.; for (b, t) in [('A', "Select"), ('B', "Back"), ('Y', "Quit Game")] { if b == 'Y' && !(flat && self.guide.in_game()) { continue; } x = d.hint(self.button(b), 1, t, x, r[1] + r[3] - 26., 17., ink, k); } if l.items.len() > 8 { let n = self.count(l); d.tr(1, &n, r[0] + 448., r[1] + r[3] - 26., 16., ink, k * 0.8, 0.); }
    }

    /// Aurora: a white panel with gray buttons, the chosen one teal.
    fn guide_aurora(&self, d: &mut D, w: f32, k: f32) {
        let (title, note, l) = self.guide_now(); let p = k * ease(self.guide.page_a); let flat = self.guide.leaf.is_empty(); let dark = c(0x1c1c1c); let r = [(w - 1010.) / 2., 92. + (1. - k) * 26., 1010., 536.]; d.r([0., 0., w, 720.], BLACK, 0.58 * k); d.soft([r[0], r[1] + 8., r[2], r[3]], 34., BLACK, 0.8 * k); d.r(r, WHITE3, k); d.r([r[0], r[1], 290., r[3]], c(0xcfcfcf), k);
        self.thumb(d, self.face(), [r[0] + 30., r[1] + 26., 62., 62.], 0., c(0x6a6a6a), k); let t = d.fit(2, &self.lib.gamertag, 20., 170.); d.t(2, &t, r[0] + 108., r[1] + 42., 20., dark, k, 0.); d.ic("score", 1, r[0] + 116., r[1] + 73., 16., dark, k); d.t(2, &self.score().0.to_string(), r[0] + 130., r[1] + 73., 17., dark, k, 0.);
        for (i, t) in self.guide.tabs.iter().enumerate() { let y = r[1] + 116. + i as f32 * 64.; let on = i == self.guide.tab; d.r([r[0], y, 290., 60.], if on { c(0x48cd91) } else { c(0xa5a5a5) }, k); let n = if t.icon == "orb" { "Aurora Guide" } else { t.name }; d.t(2, n, r[0] + 36., y + 30., 23., WHITE3, k, 0.); }
        if let Some(i) = self.guide.game.filter(|i| *i < self.lib.games.len()) { self.thumb(d, Pic::Cover(i), [r[0] + 30., r[1] + 340., 96., 130.], 0., c(0x6a6a6a), k); d.art.font = 2; for (n, t) in d.art.wrap(&self.game_name(), 17., 136.).iter().take(4).enumerate() { d.t(2, t, r[0] + 138., r[1] + 352. + n as f32 * 24., 17., dark, k, 0.); } }
        let x = r[0] + 326.; let t = d.fit(2, &if flat && self.guide.tab == 1 { "Aurora Guide".into() } else { title }, 27., 500.); d.t(2, &t, x, r[1] + 42., 27., dark, p, 0.); d.tr(2, &self.guide_time(), r[0] + r[2] - 34., r[1] + 42., 20., c(0x7a7a7a), k, 0.);
        let mut y = r[1] + 76.; if !note.is_empty() { y += d.lines(2, note, x, y + 14., 19., 640., 28., c(0x4a4a4a), p, 0.) + 16.; } let about = self.guide_about(l); let bottom = r[1] + r[3] - if about.is_some() { 148. } else { 60. };
        self.rows(d, l, Rows { x: x + 10., y, w: 630., h: 46., n: ((bottom - y) / 46.).floor(), kind: 7, value: true }, 1., p); if let Some((_, t, when, text)) = about { d.r([x, bottom + 4., 650., 1.], c(0xb0b0b0), p); d.t(2, &format!("{t}   {when}"), x, bottom + 24., 17., dark, p, 0.); d.art.font = 2; for (i, t) in d.art.wrap(&text, 16., 650.).iter().take(2).enumerate() { d.t(2, t, x, bottom + 50. + i as f32 * 22., 16., c(0x5a5a5a), p, 0.); } }
        let mut hx = x + 6.; for (b, t) in [('A', "Select"), ('B', "Back"), ('Y', "Quit Game")] { if b == 'Y' && !(flat && self.guide.in_game()) { continue; } hx = d.hint(self.button(b), 2, t, hx, r[1] + r[3] - 28., 16., c(0x8f8f8f), k); }
    }

    /// XeXMenu: plain text in a dark box.
    fn guide_xex(&self, d: &mut D, w: f32, k: f32) {
        let (title, note, l) = self.guide_now(); let p = k * ease(self.guide.page_a); let flat = self.guide.leaf.is_empty(); let r = [(w - 700.) / 2., 130., 700., 460.]; let (ink, blue) = (c(0xe0e6e8), c(0x3f9be8)); d.r([0., 0., w, 720.], BLACK, 0.55 * k); d.v(r, c(0x222b30), c(0x1c2429), 0.97 * k, 0.); d.frame(r, 1., c(0x3f7a88), 0.8 * k); d.ic("orb", 2, r[0] + 40., r[1] + 38., 40., WHITE3, k);
        let path = if flat { format!("Guide:\\{}", self.guide.tabs[self.guide.tab].name) } else { format!("Guide:\\{}\\{title}", self.guide.tabs[self.guide.tab].name) }; let t = d.fit(2, &path, 17., 470.); d.t(2, &t, r[0] + 74., r[1] + 38., 17., ink, k, 0.); d.tr(2, &self.guide_time(), r[0] + 672., r[1] + 38., 17., c(0xd4dcde), k, 0.); d.r([r[0] + 24., r[1] + 68., 652., 1.], c(0x3f7a88), 0.6 * k);
        let mut y = r[1] + 98.; if !note.is_empty() { y += d.lines(2, note, r[0] + 40., y, 17., 620., 26., ink, p, 0.) + 16.; } let about = self.guide_about(l); let n = ((r[1] + r[3] - if about.is_some() { 126. } else { 64. } - y) / 36.).floor().max(2.); let first = (l.pos - (n - 1.) / 2.).clamp(0., (l.items.len() as f32 - n).max(0.));
        for (i, it) in l.items.iter().enumerate() { let q = i as f32 - first; let a = p * (q + 1.).min(n - q).clamp(0., 1.); if a < 0.004 { continue; } let t = if it.sub.is_empty() { it.title.clone() } else { format!("{} : {}", it.title, it.sub) }; let t = d.fit(2, &t, 17., 600.); d.t(2, &t, r[0] + 56., y + q * 36., 17., if i == l.sel { blue } else { ink }, a, 0.); }
        if let Some((_, _, when, text)) = about { d.art.font = 2; for (i, t) in d.art.wrap(&format!("{when}.  {text}"), 15., 620.).iter().take(3).enumerate() { d.t(2, t, r[0] + 40., r[1] + r[3] - 106. + i as f32 * 21., 15., c(0xc4ced2), p, 0.); } }
        let mut x = r[0] + 40.; for (b, t) in [('A', "Select"), ('B', "Back"), ('Y', "Quit Game")] { if b == 'Y' && !(flat && self.guide.in_game()) { continue; } x = d.hint(self.button(b), 2, t, x, r[1] + r[3] - 28., 16., c(0xb0bcc0), k); }
    }

    /// PS3: the crossbar itself, over the darkened game.
    fn guide_ps3(&self, d: &mut D, w: f32, k: f32) {
        let g = &self.guide; let deep = g.leaf.len() as f32; let p = k * ease(g.page_a); d.r([0., 0., w, 720.], BLACK, if g.in_game() { 0.62 } else { 0.25 } * k); let bx = 376. - (1. - k) * 40.; let shift = if deep > 0. { 190. } else { 0. }; let glow = 0.55 + 0.25 * (self.time * 2.6).sin();
        for (i, t) in g.tabs.iter().enumerate() { let e = i as f32 - g.tab_pos; let s = (1. - e.abs()).max(0.); if deep > 0. && s < 0.5 { continue; } let x = bx + e * 141. - shift; let z = mix(58., 74., s); let i = d.art.icon(d.g, t.icon); d.b.add(i, [x - z / 2., 195. - z / 2., z, z], Look::alpha(k * mix(0.6, 1., s))); if deep == 0. { let tw = d.art.width(t.name, 14.); Self::words(d.g, d.art, d.b, t.name, x - tw / 2., 239., 14., k * s * s, 0.); } }
        // the game that is waiting
        if let Some(i) = g.game { let n = self.game_name(); let x = w - 113.; let mut right = x; if let Some((c, _)) = self.covers.get(i).copied().flatten() { let (cw, ch) = d.g.get(c); let hh = 62.; let ww = hh * cw / ch; d.b.add(c, [x - ww, 104., ww, hh], Look { radius: 2., ..Look::alpha(k) }); right -= ww + 16.; } Self::words_right(d.g, d.art, d.b, &n, right, 126., 16., k); Self::words_right(d.g, d.art, d.b, "Paused", right, 148., 13., k * 0.75); }
        let n = now(); Self::words_right(d.g, d.art, d.b, &format!("{}/{}  {}", n.month, n.day, self.guide_time()), w - 113., 70., 19., k);
        let (_, note, l) = self.guide_now(); let x = bx - if deep > 0. { 60. } else { 0. }; let base = 333.; let any = l.items.iter().any(|i| matches!(i.pic, Pic::Cover(_) | Pic::Badge(..)));
        if deep > 0. { let i = d.art.icon(d.g, "arrow"); d.b.add(i, [x - 88., base - 12., 24., 24.], Look::alpha(p * 0.9)); }
        if !note.is_empty() { d.art.font = 0; for (i, t) in d.art.wrap(note, 17., 620.).iter().enumerate() { Self::words(d.g, d.art, d.b, t, x - 24., 228. + i as f32 * 26., 17., p, 0.); } }
        for (i, it) in l.items.iter().enumerate() {
            let e = i as f32 - l.pos; let s = (1. - e.abs()).max(0.); let step = if any { 60. } else { 53. }; let y = base + if e > 0. { let f = e.min(1.); f * if note.is_empty() { 88. } else { 48. } + (e - f) * step } else { let f = (-e).min(1.); -f * if deep > 0. && note.is_empty() { 88. } else if deep > 0. { 48. } else { 253. } - (-e - f) * step };
            let cross = if deep == 0. && e < 0. && e > -1. { ((-e - 0.5).abs() * 2.).powi(2) } else { 1. }; let a = p * cross * mix(0.66, 1., s) * ((y - 40.) / 60.).clamp(0., 1.) * ((if any && matches!(it.act, Act::TrophyInfo(..)) { 610. } else { 650. } - y) / 60.).clamp(0., 1.); if a < 0.004 { continue; }
            let none = it.pic == Pic::Icon("none"); let half = if none { 0. } else { self.pic(d.g, d.art, d.b, it.pic, x, y, s * 0.62, a) }; let tx = if none { x - 24. } else { x + half.max(mix(48., 0., s)) + 20. }; let dy = if it.sub.is_empty() || none { 0. } else { 10. };
            let t = d.art.fit(&it.title, 19., w - tx - 80.); Self::words(d.g, d.art, d.b, &t, tx, y - dy, 19., a, s * s * glow); let t = if none && !it.sub.is_empty() { String::new() } else { d.art.fit(&it.sub, 13., w - tx - 80.) }; Self::words(d.g, d.art, d.b, &t, tx, y + 11., 13., a * 0.85, 0.);
        }
        if let Some((_, _, when, text)) = self.guide_about(l) { let y = 640.; d.fade([0., 600., w, 120.], BLACK, 0., 0.75 * p, true); Self::words(d.g, d.art, d.b, &when, x - 24., y, 14., p * 0.8, 0.); let t = d.art.fit(&text, 15., w - x - 60.); Self::words(d.g, d.art, d.b, &t, x - 24., y + 24., 15., p, 0.); }
        else { let ps = self.pad == "ps"; let mut x = w / 2. - 90.; for (i, t) in [(if ps { "btnCross" } else { "btnA" }, "Enter"), (if ps { "btnCircle" } else { "btnB" }, "Back")] { let ic = d.art.icon(d.g, i); d.b.add(ic, [x, 656., 20., 20.], Look::alpha(k)); x += 28. + Self::words(d.g, d.art, d.b, t, x + 27., 666., 15., k, 0.) + 34.; } }
    }
}
