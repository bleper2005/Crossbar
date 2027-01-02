//! Crossbar Live: talks to the server in a thread of its own. Without an account nothing is ever sent.
//! The key of the account is in live.json next to the settings. Whoever has it is this person, so it is in no report and no backup.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, hash::{DefaultHasher, Hash, Hasher}, path::{Path, PathBuf}, sync::{Arc, Mutex, mpsc}, time::{Duration, Instant}};

pub const SERVER: &str = "https://live.bleepis.com";
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Playing { pub id: u32, pub name: String }
#[derive(Serialize, Clone, Default, PartialEq)]
pub struct Here { pub playing: Option<Playing>, pub pic: u32, pub motto: String, pub hidden: bool }
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Person { pub id: i64, pub tag: String, pub pic: u32, pub motto: String, pub online: bool, pub playing: Option<Playing>, pub seen: i64, pub score: i64, pub done: i64, pub unread: i64 }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct State { pub me: Person, pub friends: Vec<Person>, pub asking: Vec<Person>, pub asked: Vec<Person>, pub blocked: Vec<Person> }
#[derive(Deserialize, Clone, Debug)]
pub struct Message { pub id: i64, pub mine: bool, pub text: String, pub at: i64 }
/// got = number of the achievement, points, time
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Hash)]
#[serde(default)]
pub struct Game { pub id: u32, pub name: String, pub total: u32, pub max: u32, pub played: i64, pub got: Vec<(u32, u32, i64)>, pub done: u32, pub score: u32 }

#[derive(Clone, PartialEq, Debug)]
pub enum Ask { Join(String), UseCode(String), NewCode, Rename(String), Add(String), Accept(i64), Part(i64), Block(i64), Unblock(i64), Report(i64), Say(i64, String), Talk(i64), Forget(i64), Games(i64), Got(i64, u32), Hidden(bool), Earned(Vec<Game>), /** a game wants to see a leaderboard; the answer goes into a file */ Board { n: u32, game: u32, view: u32, from: i64, count: i64, who: Vec<i64> }, Score { game: u32, view: u32, rating: i64, columns: Vec<(u32, i64)> }, /** delete the account */ Leave, /** only this PC forgets it */ SignOut, Now, Bye }
/// What the menu shows. rev changes with every news.
#[derive(Clone, Default)]
pub struct Shared { pub rev: u64, pub joined: bool, pub hidden: bool, /** the last try reached the server */ pub ok: bool, pub state: Option<State>, pub talk: HashMap<i64, Vec<Message>>, pub games: HashMap<i64, Vec<Game>>, pub got: HashMap<(i64, u32), Vec<(u32, u32, i64)>>, pub code: String, /** to tell the person, true = something went wrong */ pub say: Vec<(String, bool)>, /** questions that are not answered yet */ pub busy: usize, here: Here, quick: bool }
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct File { id: i64, key: String, hidden: bool, /** of the achievements that were sent last */ sent: u64 }

pub struct Live { s: Arc<Mutex<Shared>>, tx: mpsc::Sender<Ask>, thread: Option<std::thread::JoinHandle<()>> }
impl Live {
    pub fn new(home: &Path, server: &str) -> Self {
        let p = home.join("live.json"); let f: File = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); let s = Arc::new(Mutex::new(Shared { joined: !f.key.is_empty(), hidden: f.hidden, ..Default::default() })); let (tx, rx) = mpsc::channel();
        let (a, server) = (s.clone(), server.to_string()); let thread = std::thread::spawn(move || Worker { f, p, s: a, server, agent: None, known: None }.run(rx)); Self { s, tx, thread: Some(thread) }
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> { self.s.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn ask(&self, a: Ask) { self.lock().busy += 1; let _ = self.tx.send(a); }
    /// The news since this number. What has to be said is said once.
    pub fn news(&self, rev: u64) -> Option<Shared> { let mut s = self.lock(); if s.rev == rev { return None; } let c = s.clone(); s.say.clear(); Some(c) }
    /// quick = the page is open, so look more often
    pub fn here(&self, mut h: Here, quick: bool) { let mut s = self.lock(); h.hidden = s.hidden; let new = s.here != h || (quick && !s.quick); s.here = h; s.quick = quick; if new && s.joined { s.busy += 1; drop(s); let _ = self.tx.send(Ask::Now); } }
    pub fn idle(&self) -> bool { self.lock().busy == 0 }
    /// Says goodbye, but never keeps the program open for long.
    pub fn close(&mut self) { let Some(t) = self.thread.take() else { return }; if !self.lock().joined { return; } self.ask(Ask::Bye); let s = Instant::now(); while !t.is_finished() && s.elapsed().as_millis() < 1500 { std::thread::sleep(Duration::from_millis(15)); } }
}

struct Worker { f: File, p: PathBuf, s: Arc<Mutex<Shared>>, server: String, agent: Option<ureq::Agent>, /** unread per friend, who asks and who is there, to notice what is new */ known: Option<(HashMap<i64, i64>, Vec<i64>, Vec<i64>)> }
enum Bad { /** no connection */ Away, /** the server knows nobody with this key */ Who, Say(String) }
impl Worker {
    fn with<T>(&self, f: impl FnOnce(&mut Shared) -> T) -> T { let mut s = self.s.lock().unwrap_or_else(|e| e.into_inner()); let r = f(&mut s); s.rev += 1; r }
    fn say(&self, t: impl Into<String>, bad: bool) { let t = t.into(); self.with(|s| s.say.push((t, bad))); }
    fn save(&self) { let t = self.p.with_extension("tmp"); if std::fs::write(&t, serde_json::to_vec(&self.f).unwrap()).is_ok() { let _ = std::fs::rename(&t, &self.p); } }
    fn run(mut self, rx: mpsc::Receiver<Ask>) {
        let mut wait = Duration::from_millis(if self.f.key.is_empty() { 3_600_000 } else { 400 }); let mut fails = 0u32;
        loop {
            let a = match rx.recv_timeout(wait) { Ok(a) => Some(a), Err(mpsc::RecvTimeoutError::Timeout) => None, Err(_) => return };
            let bye = a == Some(Ask::Bye); let asked = a.is_some(); let quiet = matches!(a, None | Some(Ask::Now | Ask::Earned(_) | Ask::Bye | Ask::Board { .. } | Ask::Score { .. })); let r = self.one(a.unwrap_or(Ask::Now)); if asked { self.with(|s| s.busy = s.busy.saturating_sub(1)); } if bye { return; }
            match r {
                Ok(()) => { fails = 0; self.with(|s| s.ok = true); } Err(Bad::Who) => { self.forget(); self.say("Crossbar Live does not know this PC any more. Please join again", true); }
                Err(Bad::Away) => { fails += 1; self.with(|s| s.ok = false); if !quiet { self.say("Crossbar Live can't be reached right now", true); } } Err(Bad::Say(t)) => if !quiet { self.say(t, true); },
            }
            let quick = self.s.lock().unwrap_or_else(|e| e.into_inner()).quick; wait = Duration::from_secs(if self.f.key.is_empty() { 3600 } else if fails > 0 { (10 << fails.min(5)).min(300) } else if quick { 5 } else { 20 });
        }
    }
    fn forget(&mut self) { self.f = File::default(); let _ = std::fs::remove_file(&self.p); self.known = None; self.with(|s| { let (say, busy, rev) = (std::mem::take(&mut s.say), s.busy, s.rev); *s = Shared { say, busy, rev, here: s.here.clone(), ok: true, ..Default::default() }; }); }
    fn call(&mut self, what: &str, b: Value) -> Result<Value, Bad> {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider}; let secure = self.server.starts_with("https:"); if !secure && !self.server.starts_with("http://127.0.0.1:") { return Err(Bad::Away); } // without encryption only for tests on this PC
        let a = self.agent.get_or_insert_with(|| { let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build(); ureq::Agent::config_builder().https_only(secure).tls_config(tls).http_status_as_error(false).max_redirects(0).timeout_connect(Some(Duration::from_secs(8))).timeout_global(Some(Duration::from_secs(20))).user_agent(concat!("Crossbar/", env!("CARGO_PKG_VERSION"))).build().into() });
        let mut r = a.post(format!("{}/v1/{what}", self.server)).header("Content-Type", "application/json").header("Authorization", format!("Bearer {}", self.f.key)).send(b.to_string()).map_err(|e| { println!("live: {e}"); Bad::Away })?; let s = r.status().as_u16(); let v: Option<Value> = r.body_mut().with_config().limit(4 << 20).read_to_string().ok().and_then(|t| serde_json::from_str(&t).ok());
        match (s, v) { (200, Some(v)) => Ok(v), (401, Some(_)) => Err(Bad::Who), (_, Some(v)) if v["error"].is_string() => Err(Bad::Say(v["error"].as_str().unwrap().chars().take(120).collect())), _ => { println!("live: {what} gave {s}"); Err(Bad::Away) } }
    }
    fn take<T: serde::de::DeserializeOwned>(v: &mut Value, k: &str) -> T where T: Default { serde_json::from_value(v[k].take()).unwrap_or_default() }
    fn signed(&mut self, mut v: Value) -> Result<(), Bad> { let key: String = Self::take(&mut v, "key"); if key.len() != 64 { return Err(Bad::Away); } self.f = File { id: Self::take(&mut v, "id"), key, ..Default::default() }; self.save(); self.known = None; self.with(|s| { s.joined = true; s.hidden = false; }); self.sync() }
    fn one(&mut self, a: Ask) -> Result<(), Bad> {
        match a { Ask::Join(t) => { let v = self.call("join", json!({ "tag": t }))?; self.signed(v)?; self.say("Welcome to Crossbar Live", false); return Ok(()); } Ask::UseCode(c) => { let v = self.call("use-code", json!({ "code": c }))?; self.signed(v)?; self.say("This PC uses your account now", false); return Ok(()); } _ => {} }
        if self.f.key.is_empty() { return Ok(()); }
        match a {
            Ask::Now => return self.sync(), Ask::Join(_) | Ask::UseCode(_) => {}
            Ask::NewCode => { let mut v = self.call("code", json!({}))?; let c: String = Self::take(&mut v, "code"); self.with(|s| s.code = c); return Ok(()); }
            Ask::Rename(t) => { let mut v = self.call("rename", json!({ "tag": t }))?; let t: String = Self::take(&mut v, "tag"); self.say(format!("You are {t} now"), false); }
            Ask::Add(t) => { let mut v = self.call("ask", json!({ "tag": t }))?; let t: String = Self::take(&mut v, "say"); self.say(t, false); }
            Ask::Accept(i) => { self.call("accept", json!({ "id": i }))?; self.say("You are friends now", false); } Ask::Part(i) => { self.call("part", json!({ "id": i }))?; } Ask::Block(i) => { self.call("block", json!({ "id": i }))?; self.say("Blocked", false); } Ask::Unblock(i) => { self.call("unblock", json!({ "id": i }))?; self.say("Not blocked any more", false); }
            Ask::Report(i) => { self.call("report", json!({ "id": i }))?; self.say("Reported. Thank you", false); return Ok(()); } Ask::Forget(i) => { self.call("forget", json!({ "id": i }))?; self.with(|s| s.talk.insert(i, vec![])); return Ok(()); }
            Ask::Say(i, t) => { self.call("say", json!({ "id": i, "text": t }))?; return self.talk(i); } Ask::Talk(i) => { self.talk(i)?; }
            Ask::Games(i) => { let mut v = self.call("games", json!({ "id": i }))?; let g = Self::take(&mut v, "games"); self.with(|s| s.games.insert(i, g)); return Ok(()); } Ask::Got(i, g) => { let mut v = self.call("got", json!({ "id": i, "game": g }))?; let l = Self::take(&mut v, "got"); self.with(|s| s.got.insert((i, g), l)); return Ok(()); }
            Ask::Hidden(h) => { self.f.hidden = h; self.save(); self.with(|s| { s.hidden = h; s.here.hidden = h; }); }
            Ask::Earned(g) => { let mut h = DefaultHasher::new(); g.hash(&mut h); self.f.id.hash(&mut h); let n = h.finish(); if n == self.f.sent { return Ok(()); } for part in g.chunks(50) { self.call("earned", json!({ "games": part }))?; } self.f.sent = n; self.save(); }
            Ask::Score { game, view, rating, columns } => { self.call("score", json!({ "game": game, "view": view, "rating": rating, "columns": columns }))?; return Ok(()); }
            Ask::Board { n, game, view, from, count, who } => {
                let r = self.call("board", json!({ "game": game, "view": view, "from": from, "count": count, "who": who })); let home = self.p.parent().unwrap_or(Path::new("")).to_path_buf();
                let t = match &r { Ok(v) => { let mut o = format!("ok\t{}\n", v["all"]); for x in v["rows"].as_array().into_iter().flatten() { o += &format!("{}\t{}\t{}\t{}", x["who"], x["rank"], x["rating"], x["tag"].as_str().unwrap_or("").replace(['\t', '\n', '\r'], " ")); for c in x["columns"].as_array().into_iter().flatten() { o += &format!("\t{}:{}", c[0], c[1]); } o.push('\n'); } o } Err(_) => "no\n".into() };
                crate::bridge::answer(&home, n, &t); r?; return Ok(());
            }
            Ask::Leave => { self.call("leave", json!({}))?; self.forget(); self.say("Your account and everything about it was deleted", false); return Ok(()); } Ask::SignOut => { self.call("sign-out", json!({}))?; self.forget(); self.say("This PC is signed out", false); return Ok(()); } Ask::Bye => { self.call("bye", json!({}))?; return Ok(()); }
        }
        self.sync()
    }
    fn talk(&mut self, i: i64) -> Result<(), Bad> { let mut v = self.call("talk", json!({ "id": i }))?; let m = Self::take(&mut v, "messages"); self.with(|s| { s.talk.insert(i, m); if let Some(t) = &mut s.state { for f in &mut t.friends { if f.id == i { f.unread = 0; } } t.me.unread = t.friends.iter().map(|f| f.unread).sum(); } }); if let Some(k) = &mut self.known { k.0.insert(i, 0); } Ok(()) }
    fn sync(&mut self) -> Result<(), Bad> {
        let h = { let s = self.s.lock().unwrap_or_else(|e| e.into_inner()); Here { hidden: s.hidden, ..s.here.clone() } }; let v = self.call("sync", serde_json::to_value(&h).unwrap())?; let t: State = serde_json::from_value(v).map_err(|e| { println!("live: {e}"); Bad::Away })?;
        let now = (t.friends.iter().map(|f| (f.id, f.unread)).collect::<HashMap<_, _>>(), t.asking.iter().map(|f| f.id).collect::<Vec<_>>(), t.friends.iter().filter(|f| f.online).map(|f| f.id).collect::<Vec<_>>()); let mut say = vec![];
        if let Some(old) = &self.known { for f in &t.friends { if f.unread > old.0.get(&f.id).copied().unwrap_or(0) { say.push(format!("New message from {}", f.tag)); } else if f.online && !old.2.contains(&f.id) { say.push(format!("{} is online", f.tag)); } } for f in t.asking.iter().filter(|f| !old.1.contains(&f.id)) { say.push(format!("{} wants to be your friend", f.tag)); } }
        else if t.me.unread > 0 { say.push(if t.me.unread == 1 { "You have a new message".into() } else { format!("You have {} new messages", t.me.unread) }); } else if !t.asking.is_empty() { say.push("Someone wants to be your friend".into()); }
        self.known = Some(now); self.with(|s| { s.state = Some(t); s.say.extend(say.into_iter().map(|t| (t, false))); }); Ok(())
    }
}
