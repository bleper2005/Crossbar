//! What Crossbar Live remembers, and the rules for it. One file, `live.db`.
//! A person is a gamertag and a key that only their own Crossbar has. There is no email, no password and no real name.
use rusqlite::{Connection, OptionalExtension, Result as Sql, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub struct Store { pub db: Connection }
/// Something the person should read. Everything else is a fault of the server.
#[derive(Debug)]
pub enum No { Say(&'static str), /** the key is not known */ Who, Fault(rusqlite::Error) }
impl From<rusqlite::Error> for No { fn from(e: rusqlite::Error) -> Self { No::Fault(e) } }
pub type Yes<T> = Result<T, No>;

pub const ONLINE: i64 = 100; const FRIENDS: i64 = 200; const KEPT: i64 = 500;
fn hash(s: &str) -> Vec<u8> { Sha256::digest(s.as_bytes()).to_vec() }
fn random(n: usize) -> Vec<u8> { let mut b = vec![0u8; n]; getrandom::fill(&mut b).expect("random numbers"); b }
fn key() -> String { random(32).iter().map(|b| format!("{b:02x}")).collect() }
/// Without letters and numbers that look alike.
fn code() -> String { const L: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789"; let mut s = String::new(); while s.len() < 8 { let b = random(1)[0] as usize; if b < L.len() * 8 { s.push(L[b % L.len()] as char); } } s }

/// Like on the 360: up to 15 letters, numbers and spaces, starting with a letter.
pub fn good_tag(s: &str) -> Yes<String> {
    let s = s.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    if s.len() < 3 { return Err(No::Say("A gamertag needs 3 characters or more")); } if s.len() > 15 { return Err(No::Say("A gamertag can have 15 characters at most")); } if !s.starts_with(|c: char| c.is_ascii_alphabetic()) { return Err(No::Say("A gamertag must start with a letter")); }
    if !s.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') { return Err(No::Say("Only letters, numbers and spaces work")); }
    let low = bare(&s); if ["admin", "administrator", "moderator", "crossbar", "crossbarlive", "bleepware", "microsoft", "xbox", "xboxlive", "support", "system", "player"].contains(&low.as_str()) { return Err(No::Say("This gamertag can't be used")); } Ok(s)
}
/// Two tags that only differ in spaces or capitals are the same.
fn bare(s: &str) -> String { s.to_lowercase().replace(' ', "") }
pub fn clean(s: &str, most: usize) -> String { s.chars().map(|c| if c.is_control() || ('\u{202A}'..='\u{202E}').contains(&c) || ('\u{2066}'..='\u{2069}').contains(&c) { ' ' } else { c }).collect::<String>().trim().chars().take(most).collect() }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Playing { pub id: u32, pub name: String }
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Here { #[serde(default)] pub playing: Option<Playing>, #[serde(default)] pub pic: u32, #[serde(default)] pub motto: String, /** looks offline for everyone else */ #[serde(default)] pub hidden: bool }
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct Person { pub id: i64, pub tag: String, pub pic: u32, pub motto: String, pub online: bool, pub playing: Option<Playing>, /** last time here, 0 = not told */ pub seen: i64, pub score: i64, pub done: i64, pub unread: i64 }
#[derive(Serialize, Deserialize, Debug)]
pub struct State { pub me: Person, pub friends: Vec<Person>, /** they want to be friends */ pub asking: Vec<Person>, /** not answered yet */ pub asked: Vec<Person>, pub blocked: Vec<Person>, pub now: i64 }
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Message { pub id: i64, pub mine: bool, pub text: String, pub at: i64 }
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Game { pub id: u32, pub name: String, pub total: u32, pub max: u32, #[serde(default)] pub played: i64, /** number, points, time */ #[serde(default)] pub got: Vec<(u32, u32, i64)>, #[serde(default)] pub done: u32, #[serde(default)] pub score: u32 }
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Row { pub who: i64, pub tag: String, pub rank: i64, pub rating: i64, /** number of the column and its value */ pub columns: Vec<(u32, i64)>, pub at: i64 }

impl Store {
    pub fn open(path: &str) -> Sql<Self> {
        let db = Connection::open(path)?; db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;
            CREATE TABLE IF NOT EXISTS people(id INTEGER PRIMARY KEY AUTOINCREMENT, tag TEXT NOT NULL, bare TEXT NOT NULL UNIQUE, pic INTEGER NOT NULL DEFAULT 0, motto TEXT NOT NULL DEFAULT '', hidden INTEGER NOT NULL DEFAULT 0, made INTEGER NOT NULL, seen INTEGER NOT NULL, play_id INTEGER, play_name TEXT, banned INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS keys(hash BLOB PRIMARY KEY, who INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, made INTEGER NOT NULL) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS codes(hash BLOB PRIMARY KEY, who INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, until INTEGER NOT NULL) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS friends(a INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, b INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, yes INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL, PRIMARY KEY(a, b)) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS friends_b ON friends(b);
            CREATE TABLE IF NOT EXISTS blocks(a INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, b INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, PRIMARY KEY(a, b)) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS messages(id INTEGER PRIMARY KEY AUTOINCREMENT, a INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, b INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, text TEXT NOT NULL, at INTEGER NOT NULL, read INTEGER NOT NULL DEFAULT 0);
            CREATE INDEX IF NOT EXISTS messages_ab ON messages(a, b, id); CREATE INDEX IF NOT EXISTS messages_b ON messages(b, read);
            CREATE TABLE IF NOT EXISTS games(who INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, game INTEGER NOT NULL, name TEXT NOT NULL, total INTEGER NOT NULL, max INTEGER NOT NULL, played INTEGER NOT NULL, done INTEGER NOT NULL, score INTEGER NOT NULL, PRIMARY KEY(who, game)) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS got(who INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, game INTEGER NOT NULL, number INTEGER NOT NULL, points INTEGER NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(who, game, number)) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS boards(game INTEGER NOT NULL, view INTEGER NOT NULL, who INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, rating INTEGER NOT NULL, columns TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(game, view, who)) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS boards_r ON boards(game, view, rating DESC, at);
            CREATE TABLE IF NOT EXISTS reports(id INTEGER PRIMARY KEY AUTOINCREMENT, who INTEGER NOT NULL, whom INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE, tag TEXT NOT NULL, text TEXT NOT NULL, at INTEGER NOT NULL);")?;
        Ok(Self { db })
    }
    pub fn who(&self, key: &str) -> Yes<i64> { if key.len() != 64 { return Err(No::Who); } self.db.query_row("SELECT who FROM keys JOIN people ON people.id=who WHERE hash=? AND banned=0", [hash(key)], |r| r.get(0)).optional()?.ok_or(No::Who) }
    fn new_key(&self, who: i64, now: i64) -> Yes<String> { let k = key(); self.db.execute("INSERT INTO keys VALUES(?,?,?)", params![hash(&k), who, now])?; Ok(k) }
    pub fn join(&mut self, tag: &str, now: i64) -> Yes<(i64, String)> {
        let t = good_tag(tag)?; if self.db.query_row("SELECT 1 FROM people WHERE bare=?", [bare(&t)], |_| Ok(())).optional()?.is_some() { return Err(No::Say("Someone else has this gamertag already")); }
        self.db.execute("INSERT INTO people(tag, bare, made, seen) VALUES(?,?,?,?)", params![t, bare(&t), now, now])?; let id = self.db.last_insert_rowid(); Ok((id, self.new_key(id, now)?))
    }
    pub fn rename(&self, me: i64, tag: &str) -> Yes<String> { let t = good_tag(tag)?; if self.db.query_row("SELECT 1 FROM people WHERE bare=? AND id<>?", params![bare(&t), me], |_| Ok(())).optional()?.is_some() { return Err(No::Say("Someone else has this gamertag already")); } self.db.execute("UPDATE people SET tag=?, bare=? WHERE id=?", params![t, bare(&t), me])?; Ok(t) }
    /// A short code for one more PC. It works once and for ten minutes.
    pub fn code(&self, me: i64, now: i64) -> Yes<String> { let c = code(); self.db.execute("DELETE FROM codes WHERE who=? OR until<?", params![me, now])?; self.db.execute("INSERT INTO codes VALUES(?,?,?)", params![hash(&c), me, now + 600])?; Ok(c) }
    pub fn use_code(&mut self, c: &str, now: i64) -> Yes<(i64, String)> {
        let h = hash(&c.trim().to_uppercase().replace(['-', ' '], "")); let who: i64 = self.db.query_row("SELECT who FROM codes WHERE hash=? AND until>=?", params![h, now], |r| r.get(0)).optional()?.ok_or(No::Say("This code is wrong or too old"))?; self.db.execute("DELETE FROM codes WHERE hash=?", [h])?; Ok((who, self.new_key(who, now)?))
    }
    /// This PC does not belong to the account any more.
    pub fn sign_out(&self, key: &str, now: i64) -> Yes<()> { let me = self.who(key)?; self.bye(me, now)?; self.db.execute("DELETE FROM keys WHERE hash=?", [hash(key)])?; Ok(()) }
    /// Everything about this person goes, also what they wrote to others.
    pub fn leave(&self, me: i64) -> Yes<()> { self.db.execute("DELETE FROM people WHERE id=?", [me])?; self.db.execute("UPDATE reports SET who=0 WHERE who=?", [me])?; Ok(()) }

    fn blocked(&self, a: i64, b: i64) -> Yes<bool> { Ok(self.db.query_row("SELECT 1 FROM blocks WHERE (a=?1 AND b=?2) OR (a=?2 AND b=?1)", [a, b], |_| Ok(())).optional()?.is_some()) }
    pub fn friends(&self, a: i64, b: i64) -> Yes<bool> { Ok(self.db.query_row("SELECT 1 FROM friends WHERE yes=1 AND ((a=?1 AND b=?2) OR (a=?2 AND b=?1))", [a, b], |_| Ok(())).optional()?.is_some()) }
    fn named(&self, tag: &str) -> Yes<Option<i64>> { Ok(self.db.query_row("SELECT id FROM people WHERE bare=? AND banned=0", [bare(tag)], |r| r.get(0)).optional()?) }
    pub fn ask(&self, me: i64, tag: &str, now: i64) -> Yes<&'static str> {
        let Some(you) = self.named(tag)? else { return Err(No::Say("There is nobody with this gamertag")) }; if you == me { return Err(No::Say("That is your own gamertag")); }
        // who was blocked does not learn about it
        if self.db.query_row("SELECT 1 FROM blocks WHERE a=? AND b=?", [me, you], |_| Ok(())).optional()?.is_some() { return Err(No::Say("You blocked this player. Unblock them first")); } if self.blocked(me, you)? { return Ok("Request sent"); }
        if self.friends(me, you)? { return Err(No::Say("You are friends already")); } for w in [me, you] { if self.db.query_row("SELECT COUNT(*) FROM friends WHERE a=?1 OR b=?1", [w], |r| r.get::<_, i64>(0))? >= FRIENDS { return Err(No::Say("The friends list is full")); } }
        if self.db.execute("UPDATE friends SET yes=1, at=? WHERE a=? AND b=?", params![now, you, me])? > 0 { return Ok("You are friends now"); } self.db.execute("INSERT OR IGNORE INTO friends VALUES(?,?,0,?)", params![me, you, now])?; Ok("Request sent")
    }
    pub fn accept(&self, me: i64, you: i64, now: i64) -> Yes<()> { if self.db.execute("UPDATE friends SET yes=1, at=? WHERE a=? AND b=?", params![now, you, me])? == 0 { return Err(No::Say("This request is not there any more")); } Ok(()) }
    pub fn part(&self, me: i64, you: i64) -> Yes<()> { self.db.execute("DELETE FROM friends WHERE (a=?1 AND b=?2) OR (a=?2 AND b=?1)", [me, you])?; Ok(()) }
    pub fn block(&self, me: i64, you: i64, on: bool) -> Yes<()> { if me == you { return Err(No::Say("That is your own gamertag")); } if on { if self.db.query_row("SELECT 1 FROM people WHERE id=?", [you], |_| Ok(())).optional()?.is_none() { return Err(No::Say("This player is not there any more")); } self.part(me, you)?; self.db.execute("INSERT OR IGNORE INTO blocks VALUES(?,?)", [me, you])?; } else { self.db.execute("DELETE FROM blocks WHERE a=? AND b=?", [me, you])?; } Ok(()) }

    fn person(&self, id: i64, for_: i64, now: i64, close: bool) -> Yes<Person> {
        let mut p = self.db.query_row("SELECT tag, pic, motto, hidden, seen, play_id, play_name, (SELECT COALESCE(SUM(score),0) FROM games WHERE who=people.id), (SELECT COALESCE(SUM(done),0) FROM games WHERE who=people.id), (SELECT COUNT(*) FROM messages WHERE a=people.id AND b=?2 AND read=0) FROM people WHERE id=?1", [id, for_], |r| { let (hidden, seen): (bool, i64) = (r.get(3)?, r.get(4)?); let on = now - seen < ONLINE && !hidden;
            let play: Option<Playing> = match (r.get::<_, Option<u32>>(5)?, r.get::<_, Option<String>>(6)?) { (Some(id), Some(name)) if on => Some(Playing { id, name }), _ => None }; Ok(Person { id, tag: r.get(0)?, pic: r.get(1)?, motto: r.get(2)?, online: on, playing: play, seen: if hidden { 0 } else { seen }, score: r.get(7)?, done: r.get(8)?, unread: r.get(9)? }) })?;
        // people who are not friends see the name and the picture only
        if !close { p = Person { motto: String::new(), online: false, playing: None, seen: 0, score: 0, done: 0, unread: 0, ..p }; } Ok(p)
    }
    fn ids(&self, q: &str, me: i64) -> Yes<Vec<i64>> { let mut s = self.db.prepare_cached(q)?; let v = s.query_map([me], |r| r.get(0))?.collect::<Sql<Vec<i64>>>()?; Ok(v) }
    /// Says that this person is here, and gives back everything the menu shows.
    pub fn sync(&self, me: i64, h: &Here, now: i64) -> Yes<State> {
        let (id, name) = h.playing.as_ref().map_or((None, None), |p| (Some(p.id), Some(clean(&p.name, 60)))); self.db.execute("UPDATE people SET seen=?, play_id=?, play_name=?, pic=?, motto=?, hidden=? WHERE id=?", params![now, id, name, h.pic.min(9999), clean(&h.motto, 21), h.hidden, me])?;
        let list = |q: &str, close: bool| -> Yes<Vec<Person>> { self.ids(q, me)?.into_iter().map(|i| self.person(i, me, now, close)).collect() };
        let mut friends = list("SELECT CASE WHEN a=?1 THEN b ELSE a END FROM friends WHERE yes=1 AND (a=?1 OR b=?1)", true)?; friends.sort_by_key(|p| (!p.online, p.playing.is_none(), p.tag.to_lowercase())); let mut mine = self.person(me, me, now, true)?; mine.online = true; mine.unread = friends.iter().map(|f| f.unread).sum();
        Ok(State { me: mine, friends, asking: list("SELECT a FROM friends WHERE yes=0 AND b=? ORDER BY at", false)?, asked: list("SELECT b FROM friends WHERE yes=0 AND a=? ORDER BY at", false)?, blocked: list("SELECT b FROM blocks WHERE a=?", false)?, now })
    }
    /// Crossbar was closed.
    pub fn bye(&self, me: i64, now: i64) -> Yes<()> { self.db.execute("UPDATE people SET seen=?, play_id=NULL, play_name=NULL WHERE id=?", [now - ONLINE, me])?; Ok(()) }

    pub fn say(&self, me: i64, you: i64, text: &str, now: i64) -> Yes<i64> {
        let t = clean(text, 400); if t.is_empty() { return Err(No::Say("The message is empty")); } if !self.friends(me, you)? || self.blocked(me, you)? { return Err(No::Say("You can only write to friends")); }
        self.db.execute("INSERT INTO messages(a, b, text, at) VALUES(?,?,?,?)", params![me, you, t, now])?; let id = self.db.last_insert_rowid();
        self.db.execute("DELETE FROM messages WHERE id <= (SELECT id FROM messages WHERE (a=?1 AND b=?2) OR (a=?2 AND b=?1) ORDER BY id DESC LIMIT 1 OFFSET ?3) AND ((a=?1 AND b=?2) OR (a=?2 AND b=?1))", [me, you, KEPT])?; Ok(id)
    }
    /// The newest 50 with one friend, oldest first. They count as read then.
    pub fn talk(&self, me: i64, you: i64) -> Yes<Vec<Message>> {
        if !self.friends(me, you)? { return Err(No::Say("You are not friends any more")); } let mut s = self.db.prepare_cached("SELECT id, a=?1, text, at FROM messages WHERE (a=?1 AND b=?2) OR (a=?2 AND b=?1) ORDER BY id DESC LIMIT 50")?; let mut v = s.query_map([me, you], |r| Ok(Message { id: r.get(0)?, mine: r.get(1)?, text: r.get(2)?, at: r.get(3)? }))?.collect::<Sql<Vec<_>>>()?; v.reverse();
        self.db.execute("UPDATE messages SET read=1 WHERE a=? AND b=? AND read=0", [you, me])?; Ok(v)
    }
    pub fn forget(&self, me: i64, you: i64) -> Yes<()> { self.db.execute("DELETE FROM messages WHERE (a=?1 AND b=?2) OR (a=?2 AND b=?1)", [me, you])?; Ok(()) }
    pub fn report(&self, me: i64, you: i64, now: i64) -> Yes<()> {
        let tag: String = self.db.query_row("SELECT tag FROM people WHERE id=?", [you], |r| r.get(0)).optional()?.ok_or(No::Say("This player is not there any more"))?; let mut s = self.db.prepare_cached("SELECT text FROM messages WHERE a=? AND b=? ORDER BY id DESC LIMIT 10")?; let t = s.query_map([you, me], |r| r.get::<_, String>(0))?.collect::<Sql<Vec<_>>>()?.join("\n"); self.db.execute("INSERT INTO reports(who, whom, tag, text, at) VALUES(?,?,?,?,?)", params![me, you, tag, t, now])?; Ok(())
    }

    /// Achievements only ever get more here. A profile that was set back keeps what it had.
    pub fn earned(&mut self, me: i64, games: &[Game]) -> Yes<()> {
        let t = self.db.transaction()?; for g in games.iter().take(400) {
            if g.total > 500 || g.max > 10_000 || g.got.len() > 500 { return Err(No::Say("These achievements can't be right")); }
            for (n, p, at) in &g.got { if *p <= 1000 { t.execute("INSERT INTO got VALUES(?,?,?,?,?) ON CONFLICT DO UPDATE SET points=excluded.points, at=CASE WHEN at=0 THEN excluded.at ELSE at END", params![me, g.id, n, p, at])?; } }
            t.execute("INSERT INTO games VALUES(?1,?2,?3,?4,?5,?6,MAX(?7,(SELECT COUNT(*) FROM got WHERE who=?1 AND game=?2)),MAX(?8,(SELECT COALESCE(SUM(points),0) FROM got WHERE who=?1 AND game=?2))) ON CONFLICT DO UPDATE SET name=excluded.name, total=MAX(total, excluded.total), max=MAX(max, excluded.max), played=MAX(played, excluded.played), done=MAX(done, excluded.done), score=MAX(score, excluded.score)", params![me, g.id, clean(&g.name, 60), g.total, g.max, g.played, g.done.min(g.total), g.score.min(g.max)])?; }
        t.commit()?; Ok(())
    }
    pub fn games(&self, me: i64, you: i64) -> Yes<Vec<Game>> {
        if me != you && !self.friends(me, you)? { return Err(No::Say("Only friends can see this")); } let mut s = self.db.prepare_cached("SELECT game, name, total, max, played, done, score FROM games WHERE who=? ORDER BY played DESC, name")?; let v = s.query_map([you], |r| Ok(Game { id: r.get(0)?, name: r.get(1)?, total: r.get(2)?, max: r.get(3)?, played: r.get(4)?, got: vec![], done: r.get(5)?, score: r.get(6)? }))?.collect::<Sql<Vec<_>>>()?; Ok(v)
    }
    pub fn got(&self, me: i64, you: i64, game: u32) -> Yes<Vec<(u32, u32, i64)>> { if me != you && !self.friends(me, you)? { return Err(No::Say("Only friends can see this")); } let mut s = self.db.prepare_cached("SELECT number, points, at FROM got WHERE who=? AND game=? ORDER BY number")?; let v = s.query_map(params![you, game], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Sql<Vec<_>>>()?; Ok(v) }

    /// A leaderboard of a game. The better rating stays, like the games expect it.
    pub fn score(&self, me: i64, game: u32, view: u32, rating: i64, columns: &[(u32, i64)], now: i64) -> Yes<()> {
        if columns.len() > 64 { return Err(No::Say("This score can't be right")); } self.db.execute("INSERT INTO boards VALUES(?,?,?,?,?,?) ON CONFLICT DO UPDATE SET rating=excluded.rating, columns=excluded.columns, at=excluded.at WHERE excluded.rating >= rating", params![game, view, me, rating, serde_json::to_string(columns).unwrap(), now])?; Ok(())
    }
    /// From this rank on, or the friends, or certain people.
    pub fn board(&self, me: i64, game: u32, view: u32, from: i64, count: i64, friends: bool, who: &[i64]) -> Yes<(i64, Vec<Row>)> {
        let all: i64 = self.db.query_row("SELECT COUNT(*) FROM boards WHERE game=? AND view=?", [game, view], |r| r.get(0))?; let count = count.clamp(1, 100);
        let pick = if friends { format!("WHERE who IN (SELECT CASE WHEN a={me} THEN b ELSE a END FROM friends WHERE yes=1 AND (a={me} OR b={me}) UNION SELECT {me})") } else if !who.is_empty() { format!("WHERE who IN ({})", who.iter().take(100).map(i64::to_string).collect::<Vec<_>>().join(",")) } else { String::new() };
        let mut s = self.db.prepare_cached(&format!("SELECT who, tag, rank, rating, columns, at FROM (SELECT who, rating, columns, at, RANK() OVER (ORDER BY rating DESC) AS rank FROM boards WHERE game=?1 AND view=?2) JOIN people ON people.id=who {pick} ORDER BY rank, at LIMIT ?3 OFFSET ?4"))?;
        let v = s.query_map(params![game, view, count, (from - 1).max(0)], |r| Ok(Row { who: r.get(0)?, tag: r.get(1)?, rank: r.get(2)?, rating: r.get(3)?, columns: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(), at: r.get(5)? }))?.collect::<Sql<Vec<_>>>()?; Ok((all, v))
    }
    /// A copy of everything while the server runs.
    pub fn copy_to(&self, p: &str) -> Sql<()> { self.db.execute("VACUUM INTO ?", [p])?; Ok(()) }
}
