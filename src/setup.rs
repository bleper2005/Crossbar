//! The controller setup, cheats and patches, and the questions at the very first start.
use super::*;
use crate::{patches, tune::{BUTTONS, NOTHING, PADS}};

/// The controller settings for all games instead of one.
pub const ALL: usize = usize::MAX;
/// What a controller does right now.
#[derive(Clone, Default, PartialEq)]
pub struct PadNow { pub name: String, /** in the order of tune::BUTTONS */ pub down: [bool; 16], /** left x, y, right x, y */ pub sticks: [f32; 4], pub triggers: [f32; 2] }
#[derive(Default)]
pub struct Setup { /** the message on the screen is a hint for a line */ hinted: bool, pub step: usize, pub sel: usize, pub open: bool, pub a: f32, /** counts while B is held in the controller test */ hold: u32, pub pad: Option<PadNow>, /** the controller test is shown */ pub test: bool, /** patches for this game are being fetched */ wait: Option<PathBuf> }
const STEPS: usize = 6;

/// Short enough for the two lines of a message.
fn short(s: &str) -> String { if s.chars().count() <= 72 { return s.into(); } let t: String = s.chars().take(70).collect(); format!("{}…", t.rsplit_once(' ').map_or(t.as_str(), |x| x.0)) }

impl Menu {
    pub fn button_name(&self, b: usize) -> &'static str { if self.pad == "ps" { BUTTONS[b].2 } else { BUTTONS[b].1 } }
    fn own(&self, t: usize) -> Option<&crate::tune::Set> { self.lib.games.get(t).and_then(|g| self.cfg.tuned.get(&g.file())) }
    fn change(&mut self, t: usize, f: impl FnOnce(&mut crate::tune::Set)) { if t == ALL { f(&mut self.cfg.pad); return; } let Some(g) = self.lib.games.get(t) else { return }; let k = g.file(); let s = self.cfg.tuned.entry(k.clone()).or_default(); f(s); if s.is_empty() { self.cfg.tuned.remove(&k); } }
    /// A side panel that knows where Back leads to.
    fn sheet(&mut self, title: impl Into<String>, rows: Vec<(String, Act)>, sel: usize, now: Option<usize>, up: Option<Act>) { let sel = sel.min(rows.len() - 1); self.panel = Panel { title: title.into(), pos: sel as f32, rows, sel, now, a: self.panel.a, open: true, before: now.unwrap_or(0), up }; self.sounds.push(Snd::Panel); self.hint(); }
    /// What the chosen line of a panel means.
    pub(super) fn hint(&mut self) { let s = match self.panel.rows.get(self.panel.sel).map(|r| &r.1) { Some(Act::PadOf(_, k) | Act::PadTo(_, k, _)) => PADS[*k].says.to_string(), Some(Act::Patch(i, n)) => { let v = self.lib.games.get(*i).and_then(|g| patches::of(&self.cfg.home, g.id)).unwrap_or_default(); match v.get(*n) { Some(p) if !p.says.is_empty() => short(&p.says), Some(p) if !p.author.is_empty() => format!("By {}", short(&p.author)), _ => String::new() } }
            Some(Act::TuneOf(_, k) | Act::TuneTo(_, k, _)) => OPTS[*k].says.into(), Some(Act::PatchGet(_)) => "From the Xenia community on GitHub".into(), Some(Act::CheatFor(_)) => if self.pad == "ps" { "In the game: Share and D-pad up" } else { "In the game: Back and D-pad up" }.into(), _ => String::new() }; if !s.is_empty() { self.say(&s); self.note_t = 8.; self.setup.hinted = true; } else if std::mem::take(&mut self.setup.hinted) { self.note_t = self.note_t.min(0.); } }

    fn pads(&mut self, t: usize, sel: usize) {
        let (own, all) = (self.own(t), &self.cfg.pad); let n = (0..BUTTONS.len()).filter(|b| tune::button_at(own, all, *b) != Some(*b)).count();
        let mut rows = vec![(format!("Buttons: {}", if n == 0 { "Normal".into() } else { format!("{n} Changed") }), Act::Buttons(t))]; rows.extend(PADS.iter().enumerate().map(|(k, p)| (format!("{}: {}", p.name, p.values[tune::pad_at(own, all, p)].1), Act::PadOf(t, k))));
        if t == ALL { rows.push(("Test the Controller".into(), Act::PadTest)); } if tune::pad_own(if t == ALL { Some(all) } else { own }) { rows.push((if t == ALL { "Everything Back to Normal" } else { "Like All Games Again" }.into(), Act::PadReset(t))); } rows.push(("Done".into(), Act::Stay));
        self.sheet(if t == ALL { "Controller Setup" } else { "Controller in This Game" }, rows, sel, None, None);
    }
    fn buttons(&mut self, t: usize, sel: usize) {
        let (own, all) = (self.own(t), &self.cfg.pad); let mut rows: Vec<(String, Act)> = (0..BUTTONS.len()).map(|b| { let n = self.button_name(b); (match tune::button_at(own, all, b) { Some(x) if x == b => n.to_string(), Some(x) => format!("{n} acts as {}", self.button_name(x)), None => format!("{n} does nothing") }, Act::ButtonOf(t, b)) }).collect(); rows.push(("Done".into(), Act::Pads(t)));
        let miss: Vec<&str> = tune::missing(own, all).into_iter().map(|b| self.button_name(b)).collect(); self.sheet("Buttons", rows, sel, None, Some(Act::Pads(t))); if !miss.is_empty() { self.say(&short(&format!("No button acts as {} now", miss.join(", ")))); self.note_t = 8.; }
    }
    /// Everything about the controller, cheats and patches. Gives back true if the settings changed.
    pub(super) fn run_setup(&mut self, a: Act) -> Option<Do> {
        match a {
            Act::Pads(t) => self.pads(t, 0),
            Act::PadOf(t, k) => { let p = &PADS[k]; let v = tune::pad_at(None, &self.cfg.pad, p); let game = t != ALL; let mut rows: Vec<(String, Act)> = vec![]; if game { rows.push((format!("Like All Games ({})", p.values[v].1), Act::PadTo(t, k, None))); } rows.extend(p.values.iter().enumerate().map(|(n, x)| (x.1.to_string(), Act::PadTo(t, k, Some(n)))));
                let now = if !game { v } else if tune::has_own(self.own(t), p.id) { tune::pad_at(self.own(t), &self.cfg.pad, p) + 1 } else { 0 }; self.sheet(p.name, rows, now, Some(now), Some(Act::Pads(t))); }
            Act::PadTo(t, k, v) => { let p = &PADS[k]; self.change(t, |s| tune::pad_put(s, p.id, v.map(|v| p.values[v].0), p.values[0].0, t != ALL)); self.build(); self.pads(t, k + 1); self.say("Used from the next start of a game"); return Some(Do::Saved); }
            Act::PadReset(t) => { self.change(t, tune::pad_clear); self.build(); self.pads(t, 0); self.say("Used from the next start of a game"); return Some(Do::Saved); }
            Act::Buttons(t) => self.buttons(t, 0),
            Act::ButtonOf(t, b) => { let game = t != ALL; let of = |m: &Self, x: Option<usize>| x.map_or("Nothing", |x| m.button_name(x)); let mut rows: Vec<(String, Act)> = vec![]; if game { rows.push((format!("Like All Games ({})", of(self, tune::button_at(None, &self.cfg.pad, b))), Act::ButtonTo(t, b, None))); } rows.extend((0..BUTTONS.len()).map(|x| (self.button_name(x).to_string(), Act::ButtonTo(t, b, Some(x))))); rows.push(("Nothing".into(), Act::ButtonTo(t, b, Some(BUTTONS.len()))));
                let at = tune::button_at(self.own(t), &self.cfg.pad, b).unwrap_or(BUTTONS.len()); let now = if !game { at } else if tune::has_own(self.own(t), &tune::button_id(b)) { at + 1 } else { 0 }; self.sheet(format!("{} Acts As", self.button_name(b)), rows, now, Some(now), Some(Act::Buttons(t))); }
            Act::ButtonTo(t, b, v) => {
                // The button that did this before takes over the old job, so nothing gets lost.
                let (old, other) = { let (own, all) = (self.own(t), &self.cfg.pad); (tune::button_at(own, all, b), (0..BUTTONS.len()).find(|o| *o != b && v.is_some() && tune::button_at(own, all, *o) == v)) }; let game = t != ALL; let word = |x: usize| BUTTONS.get(x).map_or(NOTHING, |x| x.0);
                self.change(t, |s| { tune::pad_put(s, &tune::button_id(b), v.map(word), BUTTONS[b].0, game); if let (Some(o), Some(old)) = (other, old) { tune::pad_put(s, &tune::button_id(o), Some(word(old)), BUTTONS[o].0, game); } });
                self.build(); self.buttons(t, b); if let (Some(o), Some(_)) = (other, old) { if tune::missing(self.own(t), &self.cfg.pad).is_empty() { let s = format!("{} and {} changed places", self.button_name(b), self.button_name(o)); self.say(&s); } } return Some(Do::Saved);
            }
            Act::PadTest => { self.setup.test = true; self.setup.hold = 0; self.note_t = self.note_t.min(0.); self.show(Pic::Icon("game"), vec![], String::new()); self.test_rows(); }
            Act::Patches(i) => self.patch_list(i, 0),
            Act::CheatFor(i) => { let on = self.cheats(i); self.change(i, |s| if on { s.insert("cheats".into(), "off".into()); } else { s.remove("cheats"); }); if !on { self.cfg.cheat_menu = true; } self.build(); self.patch_list(i, 0); return Some(Do::Saved); }
            Act::Patch(i, n) => { let g = &self.lib.games[i]; let Some(p) = patches::of(&self.cfg.home, g.id).and_then(|v| v.get(n).cloned()) else { return None }; let k = g.file(); let on = self.cfg.patched.entry(k.clone()).or_default(); if on.contains(&p.id) { on.retain(|x| *x != p.id); } else { on.push(p.id); } if on.is_empty() { self.cfg.patched.remove(&k); } let at = self.panel.sel; self.build(); self.patch_list(i, at); return Some(Do::Saved); }
            Act::PatchGet(i) => { if self.setup.wait.is_some() { self.sounds.push(Snd::No); return None; } self.setup.wait = Some(self.lib.games[i].iso.clone()); self.say("Looking for patches…"); self.note_t = 60.; self.sounds.push(Snd::Enter); return Some(Do::Patches(self.lib.games[i].id)); }
            Act::Welcome => { self.panel.open = false; self.setup.open = true; self.setup.step = 0; self.setup.sel = 0; self.sounds.push(Snd::Page); }
            _ => {}
        }
        None
    }
    /// Is the cheat menu on in this game?
    pub fn cheats(&self, i: usize) -> bool { self.cfg.cheat_menu && self.own(i).is_none_or(|s| s.get("cheats").is_none_or(|v| v != "off")) }
    fn patch_list(&mut self, i: usize, sel: usize) {
        let Some(g) = self.lib.games.get(i) else { return }; let (k, id) = (g.file(), g.id); let known = self.cfg.sums.get(&k); let on = self.cfg.patched.get(&k); let mut rows = vec![]; if guide::has_cheats(id) { rows.push((format!("Cheat Menu: {}", if self.cheats(i) { "On" } else { "Off" }), Act::CheatFor(i))); }
        let all = patches::of(&self.cfg.home, id); let mut say = ""; match &all { None => rows.push(("Look for Patches Online".into(), Act::PatchGet(i))), Some(v) => {
            for (n, p) in v.iter().enumerate() { if patches::fits(p, known) != Some(false) { rows.push((format!("{}: {}", p.name, if on.is_some_and(|o| o.contains(&p.id)) { "On" } else { "Off" }), Act::Patch(i, n))); } }
            say = if v.is_empty() { "There are no patches for this game" } else if !rows.iter().any(|r| matches!(r.1, Act::Patch(..))) { "The patches are for another version of this game" } else if known.is_none() { "Some may not fit. Crossbar knows after the first start." } else { "" }; rows.push(("Look Online Again".into(), Act::PatchGet(i))); } }
        rows.push(("Done".into(), Act::Stay)); self.sheet("Cheats and Patches", rows, sel, None, None); if sel == 0 && !say.is_empty() { self.say(say); self.note_t = 8.; }
    }
    /// Patches were fetched, or not.
    pub fn patches_over(&mut self, r: Result<usize, String>) {
        let was = self.setup.wait.take(); self.note_t = 0.; if let Err(e) = r { println!("patches: {e}"); self.say("The patches could not be loaded. Is the internet on?"); if !self.busy() { self.sounds.push(Snd::No); } return; } self.build();
        let Some(i) = was.and_then(|p| self.lib.games.iter().position(|g| g.iso == p)) else { return }; if self.busy() || self.panel.open || self.info.open || self.typing.open || self.view.open || self.page || self.setup.open || self.guide.seen() { self.say("The patches are in the game's page now"); } else { self.patch_list(i, 0); }
    }
    /// One line about patches and cheats, for the page of a game.
    pub(super) fn patch_words(&self, i: usize) -> String { let g = &self.lib.games[i]; let n = self.cfg.patched.get(&g.file()).map_or(0, |v| v.len()); let mut v = vec![]; if guide::has_cheats(g.id) && self.cheats(i) { v.push("Cheat Menu".to_string()); } if n > 0 { v.push(if n == 1 { "1 patch".into() } else { format!("{n} patches") }); } if v.is_empty() { "None on".into() } else { format!("{} on", v.join(" and ")) } }

    pub(super) fn test_rows(&mut self) {
        let p = self.setup.pad.clone(); let pc = |v: f32| format!("{:.0}%", v.abs().min(1.) * 100.); let side = |x: f32, y: f32| { let d = x.hypot(y); if d < 0.005 { "In the middle".into() } else { let mut t = pc(d); let mut w = vec![]; if y.abs() > d * 0.38 { w.push(if y > 0. { "up" } else { "down" }); } if x.abs() > d * 0.38 { w.push(if x > 0. { "right" } else { "left" }); } t += " "; t + &w.join(" and ") } };
        self.info.rows = match p { None => vec![("Controller".into(), "None found".into())], Some(p) => { let down: Vec<&str> = (0..16).filter(|b| p.down[*b]).map(|b| self.button_name(b)).collect(); vec![("Controller".into(), p.name.clone()), ("Pressed".into(), if down.is_empty() { "Nothing".into() } else { down.join(", ") }), ("Left Stick".into(), side(p.sticks[0], p.sticks[1])), ("Right Stick".into(), side(p.sticks[2], p.sticks[3])), (format!("{} and {}", self.button_name(6), self.button_name(7)), format!("{} and {}", pc(p.triggers[0]), pc(p.triggers[1])))] } };
        self.info.text = format!("Let go of the sticks. If one does not rest in the middle, its dead zone should be higher than what you see here. Hold {} to go back.", self.button_name(1));
    }
    /// The controller test takes all buttons. Only holding Back leaves it.
    pub(super) fn press_test(&mut self, k: Key, held: bool) { if k != Key::Back || !held { self.setup.hold = 0; return; } self.setup.hold += 1; if self.setup.hold > 3 { self.setup.test = false; self.info.open = false; self.sounds.push(Snd::Back); } }
    /// Does anybody want to see what the controller does?
    pub fn wants_pad(&self) -> bool { self.setup.test || self.setup.open }

    // ---- the first start
    fn setup_rows(&self) -> Vec<String> { match self.setup.step { 0 => vec!["Begin".into(), "Skip".into()], 1 => SHOWN.iter().map(|d| DASHES[*d].0.to_string()).collect(), 2 => vec!["Next".into(), "Open the Games Folder".into(), "My Games Are Still on Discs".into()], 3 => vec!["Next".into()], 4 => vec!["Next".into()], _ => vec!["Done".into()] } }
    fn setup_words(&self) -> (&'static str, Vec<String>) {
        let n = self.lib.games.len(); match self.setup.step {
            0 => ("Welcome to Crossbar", vec!["Crossbar plays your own Xbox games on this PC. First a few questions.".into(), "Crossbar is not for piracy. Only use copies of discs you own.".into(), "You can open this again in the settings.".into()]),
            1 => ("Choose a Menu", vec![DASHES[SHOWN[self.setup.sel.min(SHOWN.len() - 1)]].1.into(), "All of them have the same games and settings. You can change it at any time.".into()]),
            2 => ("Your Games", vec!["Crossbar plays copies of discs you own, as .iso files. Put them into the folder Games, or drop them onto this window.".into(), match n { 0 => "No games found yet.".into(), 1 => "1 game found.".into(), n => format!("{n} games found.") }]),
            3 => ("From a Disc to This PC", vec!["1. Plug a USB drive with 16 GB or more into your Xbox 360. Format it there under Settings, System, Storage.".into(), "2. Put the disc in. Press Y on the game in the 360's menu, choose Install, then the USB drive.".into(), "3. Plug the drive into this PC. In Crossbar, open USB Drive and choose Load Games from USB.".into(), "A 360 can only install its own discs. Games of the original Xbox need another way to an .iso file.".into()]),
            4 => ("Controller", vec![match &self.setup.pad { Some(p) => format!("Found: {}", p.name), None => "No controller found. Plug one in or connect it in Windows. It shows up here by itself.".into() }, "The keyboard works too: arrow keys, Enter and Esc.".into(), "Buttons, dead zones and vibration can be changed under Controller Setup in the settings.".into()]),
            _ => ("Ready", vec![if self.pad == "ps" { "Press Triangle on a game for its page and settings." } else { "Press Y on a game for its page and settings." }.into(), if self.pad == "ps" { "In a game, the PS button opens the Guide." } else { "In a game, the Xbox button opens the Guide." }.into()]) }
    }
    fn setup_to(&mut self, s: usize) { self.setup.step = s; self.setup.sel = if s == 1 { SHOWN.iter().position(|d| *d == self.dash_no()).unwrap_or(0) } else { 0 }; self.sounds.push(Snd::Page); }
    fn setup_end(&mut self) -> Option<Do> { self.setup.open = false; self.cfg.greeted = true; self.sounds.push(Snd::Enter); Some(Do::Saved) }
    pub(super) fn press_setup(&mut self, k: Key, held: bool) -> Option<Do> {
        let n = self.setup_rows().len(); let s = &mut self.setup; let old = s.sel;
        match k {
            Key::Up => s.sel = s.sel.saturating_sub(1), Key::Down => s.sel = (s.sel + 1).min(n - 1),
            Key::Back if !held => if s.step > 0 { let to = if s.step == 4 { 2 } else { s.step - 1 }; self.setup_to(to); self.sounds.pop(); self.sounds.push(Snd::Back); return None; },
            Key::Enter if !held => match (s.step, s.sel) { (0, 1) | (5, _) => return self.setup_end(), (1, v) => { self.setup_to(2); let v = SHOWN[v.min(SHOWN.len() - 1)]; if v != self.dash_no() { self.cfg.dash = v; self.sw = Some(0.); return Some(Do::Saved); } } (2, 1) => { self.sounds.push(Snd::Enter); return Some(Do::OpenFolder); } (2, 2) => self.setup_to(3), (2, _) => self.setup_to(4), (x, _) => self.setup_to((x + 1).min(STEPS - 1)) },
            _ => {}
        }
        if self.setup.sel != old { self.sounds.push(Snd::Move); } None
    }
    pub(super) fn draw_setup(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32) {
        let a = ease(self.setup.a) * if matches!(self.phase, Phase::Menu) { ease((self.clock - 0.1) / 0.4) } else { 0. }; if a < 0.004 { return; } let (title, text) = self.setup_words(); let rows = self.setup_rows(); let x = w / 2. - 380.;
        b.add(WHITE, [0., 0., w, 720.], Look::color([0.035, 0.04, 0.05, a])); Self::words(g, art, b, title, x, 112., 34., a, 0.); let at = format!("{} of {STEPS}", self.setup.step + 1); Self::words_right(g, art, b, &at, x + 760., 114., 15., a * 0.6);
        b.add(WHITE, [x, 146., 760., 1.2], Look::color([1., 1., 1., 0.28 * a])); let mut y = 182.; for t in &text { for l in art.wrap(t, 19., 760.) { Self::words(g, art, b, &l, x, y, 19., a * 0.88, 0.); y += 28.; } y += 10.; } y = y.max(if rows.len() > 4 { 280. } else { 330. });
        let h = if rows.len() > 4 { 38. } else { 46. }; for (i, r) in rows.iter().enumerate() { let on = i == self.setup.sel; if on { b.add(WHITE, [x, y, 760., h - 4.], Look::color([0.93, 0.94, 0.96, a])); } let col = if on { [0.05, 0.06, 0.08, a] } else { [1., 1., 1., 0.85 * a] }; let l = art.label(g, r, 19.); b.add(l.tex, [x + 16. - PAD, y + (h - 4.) / 2. - l.h / 2., l.w, l.h], Look::color(col)); y += h; }
        let ps = self.pad == "ps"; let mut x = x; for (i, t) in [(if ps { "btnCross" } else { "btnA" }, "Select"), (if ps { "btnCircle" } else { "btnB" }, "Back")] { if t == "Back" && self.setup.step == 0 { continue; } let ic = art.icon(g, i); b.add(ic, [x, 648., 20., 20.], Look::alpha(a)); x += 27. + Self::words(g, art, b, t, x + 27., 658., 16., a, 0.) + 26.; }
    }
}
