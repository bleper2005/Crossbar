//! The page of Crossbar Live: friends, messages, achievements of friends, and the account. It looks the same in every style and over a game.
use super::{dash::{c, C, D, WHITE3}, *};
use crate::live::{self, Ask, Person};

#[derive(Clone, PartialEq, Debug)]
enum Scr { Home, Person(i64), Talk(i64), Games(i64), Got(i64, u32), Asking(i64), Blocked, Account, Code, /** what is stored */ Words, Sure(&'static str, &'static str, &'static str, Ask) }
/// What the keyboard is open for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Field { Join, Code, Rename, Add, Say(i64) }
#[derive(Clone, PartialEq, Debug)]
enum To { None, Go(Scr), Type(Field), /** ask the server, and go back so many pages */ Ask(Ask, usize), Look(Ask, Scr) }
struct Row { pic: u32, icon: &'static str, title: String, sub: String, tail: String, to: To, /** online */ on: Option<bool> }
fn row(icon: &'static str, title: impl Into<String>, sub: impl Into<String>, to: To) -> Row { Row { pic: 0, icon, title: title.into(), sub: sub.into(), tail: String::new(), to, on: None } }
#[derive(Default)]
pub(super) struct Page { pub open: bool, pub a: f32, at: Vec<(Scr, usize)>, pos: f32, in_: f32, up: usize }
const ROWS: usize = 7; const HIGH: f32 = 54.;
const STORED: &str = "Your gamertag, the number of your picture and your motto. Friends and blocked players. Messages with friends, the newest 500 for each. Your achievements, scores on leaderboards, the game you play right now and when you were last here. No email, no password, no real name. Only friends see what you play and your achievements. Everybody can find your gamertag and see it on leaderboards. Delete Account removes all of it at once.";

impl Menu {
    pub(super) fn live_words(&self) -> String {
        let Some(t) = self.live.state.as_ref().filter(|_| self.live.joined) else { return if self.live.joined { if self.live.rev > 0 && !self.live.ok { "No connection".into() } else { "Connecting".into() } } else { "Friends, messages and achievements".into() } };
        if !t.asking.is_empty() { return if t.asking.len() == 1 { "1 friend request".into() } else { format!("{} friend requests", t.asking.len()) }; } if t.me.unread > 0 { return if t.me.unread == 1 { "1 new message".into() } else { format!("{} new messages", t.me.unread) }; } let n = t.friends.iter().filter(|f| f.online).count(); if n == 1 { "1 friend online".into() } else { format!("{n} friends online") }
    }
    /// How many friends are online and how many messages are new.
    pub(super) fn live_counts(&self) -> Option<(usize, i64)> { let t = self.live.state.as_ref().filter(|_| self.live.joined)?; Some((t.friends.iter().filter(|f| f.online).count(), t.me.unread + t.asking.len() as i64)) }
    pub(super) fn open_live(&mut self) { self.page_live = Page { open: true, a: self.page_live.a, at: vec![(Scr::Home, 0)], ..Default::default() }; self.sounds.push(Snd::Page); if self.live.joined { self.asks.push(Ask::Now); } }
    pub fn live_open(&self) -> bool { self.page_live.open }
    /// News from the server.
    pub fn live_news(&mut self, mut s: live::Shared) {
        let say = std::mem::take(&mut s.say); let gone = self.live.joined && !s.joined; self.live = s; if gone { self.page_live.at.truncate(1); } if let Some((t, bad)) = say.last() { if !self.busy() { self.say(t); if self.page_live.open || !bad { self.sounds.push(if *bad { Snd::No } else { Snd::Enter }); } } }
        // a page about someone who is not there any more
        let Some(t) = &self.live.state else { self.keep(); return }; let has = |i: i64| t.friends.iter().any(|f| f.id == i); let ask = |i: i64| t.asking.iter().chain(&t.asked).any(|f| f.id == i); if let Some(n) = self.page_live.at.iter().position(|(s, _)| match s { Scr::Person(i) | Scr::Talk(i) | Scr::Games(i) | Scr::Got(i, _) => !has(*i), Scr::Asking(i) => !ask(*i), _ => false }) { self.page_live.at.truncate(n.max(1)); }
        if let (true, Some((Scr::Talk(i), _))) = (self.page_live.open, self.page_live.at.last()) { let i = *i; if self.person(i).is_some_and(|p| p.unread > 0) { self.asks.push(Ask::Talk(i)); } } self.keep(); self.build();
    }
    fn keep(&mut self) { if self.page_live.at.is_empty() { return; } let n = self.page_rows().len(); let l = self.page_live.at.last_mut().unwrap(); l.1 = l.1.min(n.saturating_sub(1)); }
    fn person(&self, i: i64) -> Option<&Person> { let t = self.live.state.as_ref()?; t.friends.iter().chain(&t.asking).chain(&t.asked).chain(&t.blocked).find(|f| f.id == i) }
    fn status(&self, p: &Person) -> String {
        if let (true, Some(g)) = (p.online, &p.playing) { return format!("Playing {}", g.name); } if p.online { return "Online".into(); } if p.seen <= 0 { return "Offline".into(); } let t = (crate::library::unix(std::time::SystemTime::now()) as i64 - p.seen).max(60); let n = |v: i64, w: &str| if v == 1 { format!("Last online 1 {w} ago") } else { format!("Last online {v} {w}s ago") };
        if t < 3600 { n(t / 60, "minute") } else if t < 86400 { n(t / 3600, "hour") } else { n(t / 86400, "day") }
    }
    fn page_rows(&self) -> Vec<Row> {
        let Some((s, _)) = self.page_live.at.last() else { return vec![] }; let none = live::State::default(); let t = self.live.state.as_ref().unwrap_or(&none); let face = |p: &Person, to| Row { pic: p.pic, icon: "user", title: p.tag.clone(), sub: self.status(p), tail: String::new(), to, on: Some(p.online) }; let of = |n: u32, all: u32| format!("{n} of {all}");
        match s {
            Scr::Home if !self.live.joined => vec![row("user", "Join", "Choose a gamertag. No email and no password", To::Type(Field::Join)), row("screen", "Use My Account on This PC", "With a code from your other PC", To::Type(Field::Code)), row("info", "What Is Stored", "And who can see it", To::Go(Scr::Words))],
            Scr::Home => { let mut v: Vec<Row> = t.asking.iter().map(|p| Row { sub: "Wants to be your friend".into(), on: None, ..face(p, To::Go(Scr::Asking(p.id))) }).collect();
                v.extend(t.friends.iter().map(|p| Row { tail: if p.unread > 0 { format!("{} new", p.unread) } else { String::new() }, ..face(p, To::Go(Scr::Person(p.id))) })); v.extend(t.asked.iter().map(|p| Row { sub: "Request sent".into(), on: None, ..face(p, To::Go(Scr::Asking(p.id))) }));
                v.push(row("pad", "Add a Friend", "With their gamertag", To::Type(Field::Add))); v.push(row("settings", "Account", t.me.tag.clone(), To::Go(Scr::Account))); v }
            Scr::Person(i) => { let Some(p) = self.person(*i) else { return vec![] }; vec![row("words", "Messages", if p.unread == 1 { "1 new message".into() } else if p.unread > 0 { format!("{} new messages", p.unread) } else { "Read and write".into() }, To::Look(Ask::Talk(*i), Scr::Talk(*i))), row("trophies", "Achievements", format!("{} earned   {} G", p.done, p.score), To::Look(Ask::Games(*i), Scr::Games(*i))),
                row("user", "Remove Friend", "", To::Go(Scr::Sure("Remove This Friend?", "You will not see each other online any more.", "Remove", Ask::Part(*i)))), row("no", "Block", "", To::Go(Scr::Sure("Block This Player?", "They can't find you online, write to you or ask to be your friend.", "Block", Ask::Block(*i)))), row("info", "Report", "", To::Go(Scr::Sure("Report This Player?", "The last 10 messages from them are sent to the people who run Crossbar Live.", "Report", Ask::Report(*i))))] }
            Scr::Asking(i) => if t.asking.iter().any(|p| p.id == *i) { vec![row("user", "Accept", "You see each other online and can write", To::Ask(Ask::Accept(*i), 1)), row("no", "Decline", "", To::Ask(Ask::Part(*i), 1)), row("no", "Block", "They can't ask again", To::Ask(Ask::Block(*i), 1))] } else { vec![row("no", "Take Back the Request", "", To::Ask(Ask::Part(*i), 1))] },
            Scr::Games(i) => { let Some(g) = self.live.games.get(i) else { return vec![row("clock", "One moment…", "", To::None)] }; let v: Vec<Row> = g.iter().filter(|g| g.total > 0).map(|g| { let mine = self.lib.games.iter().find(|x| x.id == g.id).map(|x| x.points()).or_else(|| self.lib.xbox.games.iter().find(|x| u32::from_str_radix(&x.id, 16).ok() == Some(g.id)).map(|x| (x.score, x.max, x.unlocked, x.all)));
                    Row { tail: mine.map_or(String::new(), |m| format!("You: {} G", m.0)), ..row("gold", g.name.clone(), format!("{} achievements   {} G", of(g.done, g.total), g.score), if self.lib.games.iter().any(|x| x.id == g.id && !x.achievements.is_empty()) { To::Look(Ask::Got(*i, g.id), Scr::Got(*i, g.id)) } else { To::None }) } }).collect(); if v.is_empty() { vec![row("locked", "No achievements yet", "", To::None)] } else { v } }
            Scr::Got(i, g) => { let (Some(x), Some(l)) = (self.lib.games.iter().find(|x| x.id == *g), self.live.got.get(&(*i, *g))) else { return vec![row("clock", "One moment…", "", To::None)] }; let mut v: Vec<(bool, &crate::library::Achievement)> = x.achievements.iter().map(|a| (l.iter().any(|e| e.0 == a.id), a)).collect(); v.sort_by_key(|(h, a)| (!h, a.done));
                v.into_iter().map(|(h, a)| Row { tail: match (h, a.done) { (true, true) => "Both", (true, false) => "Only them", (false, true) => "Only you", _ => "" }.into(), ..row(if h { "gold" } else { "locked" }, a.name.clone(), format!("{} G", a.score), To::None) }).collect() }
            Scr::Blocked => if t.blocked.is_empty() { vec![row("user", "Nobody is blocked", "", To::None)] } else { t.blocked.iter().map(|p| Row { sub: "Press to unblock".into(), on: None, ..face(p, To::Ask(Ask::Unblock(p.id), 0)) }).collect() },
            Scr::Account => vec![row("pen", "Gamertag", t.me.tag.clone(), To::Type(Field::Rename)), row("user", "Appear Offline", if self.live.hidden { "On. Friends can't see that you are here" } else { "Off" }, To::Ask(Ask::Hidden(!self.live.hidden), 0)), row("screen", "Add Another PC", "Get a code for it", To::Look(Ask::NewCode, Scr::Code)), row("no", "Blocked Players", t.blocked.len().to_string(), To::Go(Scr::Blocked)), row("info", "What Is Stored", "And who can see it", To::Go(Scr::Words)),
                row("window", "Sign Out on This PC", "", To::Go(Scr::Sure("Sign Out?", "The account stays. To use it here again you need a code from another PC that is signed in. If this is your only PC, you can't get back into it.", "Sign Out", Ask::SignOut))), row("power", "Delete Account", "", To::Go(Scr::Sure("Delete Your Account?", "Your gamertag, friends, messages, achievements and scores are deleted from the server. This can't be undone. Your games and saves on this PC stay.", "Delete", Ask::Leave)))],
            Scr::Sure(_, _, yes, a) => vec![row("none", *yes, "", To::Ask(a.clone(), 1)), row("none", "Cancel", "", To::None)], Scr::Talk(_) | Scr::Code | Scr::Words => vec![],
        }
    }
    fn field(&mut self, f: Field) {
        let (title, text, max, name) = match f { Field::Join => ("Your Gamertag", if crate::profile::good_name(&self.lib.gamertag).is_ok() && self.lib.gamertag != "Player" { self.lib.gamertag.clone() } else { String::new() }, 15, true), Field::Code => ("Code From Your Other PC", String::new(), 9, true), Field::Rename => ("Your Gamertag", self.live.state.as_ref().map_or(String::new(), |t| t.me.tag.clone()), 15, true), Field::Add => ("Gamertag of Your Friend", String::new(), 15, true), Field::Say(_) => ("Message", String::new(), 200, false) };
        self.edit(title, text, max, name); self.typing.live = Some(f);
    }
    /// The keyboard is done. An answer keeps it open with this error.
    pub(super) fn typed(&mut self, f: Field, t: &str) -> Option<&'static str> {
        let t = t.trim().to_string(); let a = match f { Field::Code => { if t.len() < 8 { return Some("The code has 8 letters and numbers"); } Ask::UseCode(t) } Field::Say(i) => { if t.is_empty() { return None; } Ask::Say(i, t) } _ => { let n = match crate::profile::good_name(&t) { Ok(n) => n, Err(e) => return Some(e) }; match f { Field::Join => Ask::Join(n), Field::Rename => Ask::Rename(n), _ => Ask::Add(n) } } }; self.page_live.up = 0; self.asks.push(a); None
    }
    fn back(&mut self, n: usize) { let p = &mut self.page_live; for _ in 0..n { if p.at.len() > 1 { p.at.pop(); } } p.pos = p.at.last().map_or(0., |l| l.1 as f32); p.in_ = 0.; }
    fn go_to(&mut self, s: Scr) { let sel = matches!(s, Scr::Sure(..)) as usize; self.page_live.at.push((s, sel)); self.page_live.pos = sel as f32; self.page_live.in_ = 0.; self.page_live.up = 0; self.sounds.push(Snd::Page); }
    pub(super) fn press_live(&mut self, k: Key, held: bool) -> Option<Do> {
        if self.typing.open { return self.type_key(k, held); } let Some((s, sel)) = self.page_live.at.last().cloned() else { self.page_live.open = false; return None }; let v = self.page_rows(); let sel = sel.min(v.len().saturating_sub(1));
        match k {
            Key::Back | Key::Left if !held => { self.sounds.push(Snd::Back); if self.page_live.at.len() > 1 { self.back(1); } else if k == Key::Back { self.page_live.open = false; } else { self.sounds.pop(); } }
            Key::Up | Key::Down if matches!(s, Scr::Talk(_)) => { let n = if let Scr::Talk(i) = s { self.live.talk.get(&i).map_or(0, |m| m.len()) } else { 0 }; let old = self.page_live.up; self.page_live.up = if k == Key::Up { (old + 1).min(n.saturating_sub(1)) } else { old.saturating_sub(1) }; if old != self.page_live.up { self.sounds.push(Snd::Move); } }
            Key::Up | Key::Down => { let to = if k == Key::Up { sel.saturating_sub(1) } else { (sel + 1).min(v.len().saturating_sub(1)) }; if to != sel { self.page_live.at.last_mut().unwrap().1 = to; self.sounds.push(Snd::Move); } }
            Key::Enter | Key::Done if !held => { if let Scr::Talk(i) = s { self.field(Field::Say(i)); return None; } let Some(r) = v.get(sel) else { self.sounds.push(Snd::No); return None };
                match r.to.clone() { To::None if matches!(s, Scr::Sure(..)) => { self.sounds.push(Snd::Back); self.back(1); } To::None => self.sounds.push(Snd::No), To::Go(s) => self.go_to(s), To::Type(f) => self.field(f), To::Look(a, s) => { if s == Scr::Code { self.live.code.clear(); } self.asks.push(a); self.go_to(s); } To::Ask(a, n) => { self.sounds.push(Snd::Enter); self.asks.push(a); self.back(n); } } }
            _ => {}
        }
        None
    }
    pub(super) fn tick_live(&mut self, dt: f32) { let to = self.page_live.at.last().map_or(0., |l| l.1 as f32); let p = &mut self.page_live; go(&mut p.a, p.open as u8 as f32, dt); go(&mut p.pos, to, dt); go(&mut p.in_, 1., dt * 0.8); }

    fn small(&self, d: &mut D, r: &Row, x: f32, y: f32, z: f32, a: f32) {
        let own = crate::profile::OWN.get((r.pic as usize).wrapping_sub(1)).and_then(|o| self.tiles.iter().find(|t| t.0 == o.0)); match own { Some(t) => d.crop(t.1, [x - z / 2., y - z / 2., z, z], 3., 1., a), None => if r.icon != "none" { d.ic(r.icon, 0, x, y, z, WHITE3, a) } }
    }
    pub(super) fn draw_live(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32) {
        let p = &self.page_live; let k = ease(p.a); let Some((s, sel)) = p.at.last().filter(|_| k > 0.004) else { return }; let d = &mut D { g, art, b }; d.r([0., 0., w, 720.], [0.; 3], 0.62 * k); let (pw, ph) = (700., 568.); let (x, y) = ((w - pw) / 2., 70. + (1. - p.a) * 30.); d.soft([x, y + 8., pw, ph], 40., [0.; 3], 0.5 * k); d.v([x, y, pw, ph], c(0x3b3c43), c(0x17181c), 0.97 * k, 8.);
        let who = match s { Scr::Person(i) | Scr::Talk(i) | Scr::Games(i) | Scr::Asking(i) => self.person(*i), _ => None }; let title = match s { Scr::Home => "Crossbar Live".into(), Scr::Got(_, g) => self.lib.games.iter().find(|x| x.id == *g).map_or(String::new(), |x| x.name.clone()), Scr::Blocked => "Blocked Players".into(), Scr::Account => "Account".into(), Scr::Code => "Add Another PC".into(), Scr::Words => "What Is Stored".into(), Scr::Sure(t, ..) => t.to_string(), _ => who.map_or(String::new(), |p| p.tag.clone()) };
        let t = d.fit(0, &title, 23., pw - 300.); d.t(0, &t, x + 30., y + 36., 23., WHITE3, k, 0.); let right = match s { Scr::Home if self.live.joined => if self.live.ok || self.live.state.is_some() && self.live.rev == 0 { self.live.state.as_ref().map_or(String::new(), |t| format!("{}   {} G", t.me.tag, t.me.score)) } else { "No connection".into() }, Scr::Asking(_) => String::new(), _ => who.map_or(String::new(), |p| self.status(p)) }; let right = d.fit(0, &right, 15., 290.); d.tr(0, &right, x + pw - 30., y + 37., 15., WHITE3, k * 0.75, 0.); d.r([x + 30., y + 66., pw - 60., 1.], WHITE3, 0.16 * k);
        let a = k * ease(p.in_); let top = y + 82.; let v = self.page_rows(); let mut hints = vec![];
        match s {
            Scr::Talk(i) => { let m = self.live.talk.get(i); let (lo, hi) = (top, y + ph - 62.); let mut yy = hi; if m.is_none_or(|m| m.is_empty()) { let t = if m.is_none() { "One moment…" } else { "No messages yet" }; d.tc(0, t, x + pw / 2., y + ph / 2., 16., WHITE3, a * 0.7, 0.); }
                let skip = p.up; for m in m.iter().flat_map(|m| m.iter().rev()).skip(skip) { d.art.font = 0; let mut l = d.art.wrap(&m.text, 16., 400.); for t in &mut l { *t = d.art.fit(t, 16., 400.); } let bw = l.iter().map(|t| d.art.width(t, 16.)).fold(0., f32::max) + 28.; let bh = l.len() as f32 * 22. + 14.; if yy - bh - 20. < lo { break; } let bx = if m.mine { x + pw - 30. - bw } else { x + 30. };
                    let when = date(m.at.max(0) as u64, self.cfg.clock24); if m.mine { d.tr(0, &when, bx + bw, yy - 8., 11.5, WHITE3, a * 0.5, 0.); } else { d.t(0, &when, bx, yy - 8., 11.5, WHITE3, a * 0.5, 0.); } yy -= 18.; let col: C = if m.mine { c(0x3f6ea8) } else { c(0x54565f) }; d.v([bx, yy - bh, bw, bh], col, col, a, 7.); for (n, t) in l.iter().enumerate() { d.t(0, t, bx + 14., yy - bh + 18. + n as f32 * 22., 16., WHITE3, a, 0.); } yy -= bh + 10.; }
                hints.push(('A', "Write")); }
            Scr::Code => { let t = if self.live.code.len() == 8 { format!("{} {}", &self.live.code[..4], &self.live.code[4..]) } else { "…".into() }; d.tc(0, &t, x + pw / 2., y + 220., 52., WHITE3, a, 0.); d.lines(0, "On your other PC, open Crossbar Live, choose Use My Account on This PC and type this code. It works once, for 10 minutes. Show it to nobody else: whoever types it gets into your account.", x + 90., y + 320., 16., pw - 180., 26., WHITE3, a * 0.85, 0.); }
            Scr::Words => { d.lines(0, STORED, x + 40., top + 20., 16., pw - 80., 27., WHITE3, a * 0.9, 0.); }
            _ => { let mut yy = top; if let Scr::Sure(_, t, ..) = s { yy += 14. + d.lines(0, t, x + 40., top + 14., 16., pw - 80., 26., WHITE3, a * 0.9, 0.); } else if *s == Scr::Home && !self.live.joined { yy += 14. + d.lines(0, "See what your friends play, write to them, and compare achievements. It runs on the server of Crossbar, not on Xbox Live, and has no online multiplayer. Nothing is sent before you join.", x + 40., top + 14., 16., pw - 80., 26., WHITE3, a * 0.9, 0.); }
                let fit = (((y + ph - 56. - yy) / HIGH) as usize).clamp(1, ROWS + 1); let first = (p.pos - (fit as f32 - 1.) / 2.).clamp(0., (v.len() as f32 - fit as f32).max(0.)); for (i, r) in v.iter().enumerate() { let q = i as f32 - first; if q < -0.6 || q > fit as f32 - 0.4 { continue; } let a = a * (q + 1.).min(fit as f32 - q).clamp(0., 1.); let ry = yy + q * HIGH; let on = (1. - (i as f32 - p.pos).abs()).max(0.);
                    if on > 0.02 && i == *sel || on > 0.5 { d.v([x + 20., ry + 1., pw - 40., HIGH - 2.], [0.42, 0.46, 0.55], [0.30, 0.33, 0.41], a * on * 0.85, 5.); } let m = ry + HIGH / 2.; let plain = r.icon == "none" && r.pic == 0; if !plain { self.small(d, r, x + 54., m, 34., a); } let tx = if plain { x + 40. } else { x + 86. };
                    if let Some(o) = r.on { d.v([x + 64., m + 8., 11., 11.], if o { c(0x6cc24a) } else { c(0x6b6d75) }, if o { c(0x4f9a33) } else { c(0x55575e) }, a, 5.5); } let tail = d.wide(0, &r.tail, 15.); if !r.tail.is_empty() { d.tr(0, &r.tail, x + pw - 40., m, 15., WHITE3, a * 0.9, 0.); } let most = pw - (tx - x) - 60. - tail;
                    if r.sub.is_empty() { let t = d.fit(0, &r.title, 18., most); d.t(0, &t, tx, m, 18., WHITE3, a, 0.); } else { let t = d.fit(0, &r.title, 18., most); d.t(0, &t, tx, m - 10., 18., WHITE3, a, 0.); let t = d.fit(0, &r.sub, 13.5, most); d.t(0, &t, tx, m + 13., 13.5, WHITE3, a * 0.72, 0.); } }
                if v.get(*sel).is_some_and(|r| r.to != To::None) || matches!(s, Scr::Sure(..)) { hints.push(('A', "Select")); } }
        }
        hints.push(('B', if p.at.len() > 1 { "Back" } else { "Close" })); let z = 14.; let hy = y + ph - 26.; let all: f32 = hints.iter().map(|h| z * 1.42 / 2. + 8. + d.wide(0, h.1, z) + z * 1.45).sum::<f32>() - z * 1.45; let mut hx = x + pw - 30. - all; for (b, t) in hints { hx = d.hint(self.button(b), 0, t, hx, hy, z, WHITE3, k); }
        if self.note_a > 0.004 && self.note_t > -1. { let t = d.fit(0, &self.note, 14., pw - all - 90.); d.t(0, &t, x + 30., hy, 14., c(0xffe9a8), k * self.note_a, 0.); } d.art.font = 0;
    }
}
