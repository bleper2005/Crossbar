//! Crossbar Live: friends, who plays what, messages, achievements and leaderboards for Crossbar. No multiplayer.
//! It listens on this PC only. Bleepshare has the certificate and passes the requests for live.bleepis.com on.
//! crossbar-live <folder> [port]   |   as the Windows service "CrossbarLive": crossbar-live service <folder> [port]
mod store;
use axum::{Json, Router, extract::{DefaultBodyLimit, State}, http::{HeaderMap, StatusCode}, response::{Html, IntoResponse, Response}, routing::{get, post}};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::{Arc, Mutex}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use store::{Game, Here, No, Store, Yes};

pub struct App { store: Mutex<Store>, counts: Mutex<HashMap<(String, &'static str), (Instant, u32)>>, /** seconds since 1970, or a fixed time in tests */ now: Box<dyn Fn() -> i64 + Send + Sync> }
type Ctx = State<Arc<App>>;
struct Fail(StatusCode, &'static str);
impl IntoResponse for Fail { fn into_response(self) -> Response { (self.0, Json(json!({ "error": self.1 }))).into_response() } }
impl From<No> for Fail { fn from(n: No) -> Self { match n { No::Say(t) => Fail(StatusCode::BAD_REQUEST, t), No::Who => Fail(StatusCode::UNAUTHORIZED, "This Crossbar is not signed in"), No::Fault(e) => { eprintln!("database: {e}"); Fail(StatusCode::INTERNAL_SERVER_ERROR, "Crossbar Live has a problem, please try again later") } } } }
type Out = Result<Json<Value>, Fail>;

impl App {
    pub fn new(store: Store, now: Box<dyn Fn() -> i64 + Send + Sync>) -> Arc<Self> { Arc::new(Self { store: Mutex::new(store), counts: Mutex::new(HashMap::new()), now }) }
    /// At most this many in so many seconds, for one person or one address.
    fn limit(&self, who: String, what: &'static str, most: u32, secs: u64) -> Result<(), Fail> {
        let mut c = self.counts.lock().unwrap_or_else(|e| e.into_inner()); if c.len() > 50_000 { c.retain(|_, v| v.0.elapsed().as_secs() < 3600); } let e = c.entry((who, what)).or_insert((Instant::now(), 0)); if e.0.elapsed().as_secs() >= secs { *e = (Instant::now(), 0); } e.1 += 1; if e.1 > most { Err(Fail(StatusCode::TOO_MANY_REQUESTS, "That was too often. Please wait a moment")) } else { Ok(()) }
    }
    fn with<T>(&self, f: impl FnOnce(&mut Store, i64) -> Yes<T>) -> Result<T, Fail> { let now = (self.now)(); let mut s = self.store.lock().unwrap_or_else(|e| e.into_inner()); Ok(f(&mut s, now)?) }
    fn me(&self, h: &HeaderMap) -> Result<i64, Fail> { self.limit(address(h), "all", 600, 60)?; let k = h.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or(""); let r = self.with(|s, _| s.who(k)); match r { Ok(id) => { self.limit(format!("#{id}"), "all", 180, 60)?; Ok(id) } Err(e) => { self.limit(address(h), "wrong", 60, 600)?; Err(e) } } }
}
/// The address that Bleepshare saw. Nobody else can reach this port.
fn address(h: &HeaderMap) -> String { h.get("x-forwarded-for").and_then(|v| v.to_str().ok()).and_then(|v| v.rsplit(',').next()).unwrap_or("").trim().into() }

#[derive(Deserialize)] struct Tag { tag: String }
#[derive(Deserialize)] struct Code { code: String }
#[derive(Deserialize)] struct Id { id: i64 }
#[derive(Deserialize)] struct Say { id: i64, text: String }
#[derive(Deserialize)] struct Games { games: Vec<Game> }
#[derive(Deserialize)] struct Got { id: i64, game: u32 }
#[derive(Deserialize)] struct Score { game: u32, view: u32, rating: i64, #[serde(default)] columns: Vec<(u32, i64)> }
#[derive(Deserialize)] struct Board { game: u32, view: u32, #[serde(default)] from: i64, count: i64, #[serde(default)] friends: bool, #[serde(default)] who: Vec<i64> }

async fn join(State(a): Ctx, h: HeaderMap, Json(b): Json<Tag>) -> Out { a.limit(address(&h), "all", 600, 60)?; a.limit(address(&h), "try", 40, 3600)?; store::good_tag(&b.tag)?; a.limit(address(&h), "join", 8, 86400)?; let (id, key) = a.with(|s, n| s.join(&b.tag, n))?; Ok(Json(json!({ "id": id, "key": key }))) }
async fn use_code(State(a): Ctx, h: HeaderMap, Json(b): Json<Code>) -> Out { a.limit(address(&h), "code", 10, 600)?; a.limit("everyone".into(), "code", 300, 600)?; let (id, key) = a.with(|s, n| s.use_code(&b.code, n))?; Ok(Json(json!({ "id": id, "key": key }))) }
async fn code(State(a): Ctx, h: HeaderMap) -> Out { let me = a.me(&h)?; a.limit(format!("#{me}"), "code", 10, 3600)?; let c = a.with(|s, n| s.code(me, n))?; Ok(Json(json!({ "code": c }))) }
async fn rename(State(a): Ctx, h: HeaderMap, Json(b): Json<Tag>) -> Out { let me = a.me(&h)?; a.limit(format!("#{me}"), "rename", 20, 86400)?; let t = a.with(|s, _| s.rename(me, &b.tag))?; Ok(Json(json!({ "tag": t }))) }
async fn sync(State(a): Ctx, h: HeaderMap, Json(b): Json<Here>) -> Out { let me = a.me(&h)?; let s = a.with(|s, n| s.sync(me, &b, n))?; Ok(Json(serde_json::to_value(s).unwrap())) }
async fn bye(State(a): Ctx, h: HeaderMap) -> Out { let me = a.me(&h)?; a.with(|s, n| s.bye(me, n))?; Ok(Json(json!({}))) }
async fn sign_out(State(a): Ctx, h: HeaderMap) -> Out { a.me(&h)?; let k = h.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or(""); a.with(|s, n| s.sign_out(k, n))?; Ok(Json(json!({}))) }
async fn leave(State(a): Ctx, h: HeaderMap) -> Out { let me = a.me(&h)?; a.with(|s, _| s.leave(me))?; Ok(Json(json!({}))) }
async fn ask(State(a): Ctx, h: HeaderMap, Json(b): Json<Tag>) -> Out { let me = a.me(&h)?; a.limit(format!("#{me}"), "ask", 40, 86400)?; let t = a.with(|s, n| s.ask(me, &b.tag, n))?; Ok(Json(json!({ "say": t }))) }
async fn accept(State(a): Ctx, h: HeaderMap, Json(b): Json<Id>) -> Out { let me = a.me(&h)?; a.with(|s, n| s.accept(me, b.id, n))?; Ok(Json(json!({}))) }
async fn part(State(a): Ctx, h: HeaderMap, Json(b): Json<Id>) -> Out { let me = a.me(&h)?; a.with(|s, _| s.part(me, b.id))?; Ok(Json(json!({}))) }
async fn block(State(a): Ctx, h: HeaderMap, Json(b): Json<Id>) -> Out { let me = a.me(&h)?; a.with(|s, _| s.block(me, b.id, true))?; Ok(Json(json!({}))) }
async fn unblock(State(a): Ctx, h: HeaderMap, Json(b): Json<Id>) -> Out { let me = a.me(&h)?; a.with(|s, _| s.block(me, b.id, false))?; Ok(Json(json!({}))) }
async fn report(State(a): Ctx, h: HeaderMap, Json(b): Json<Id>) -> Out { let me = a.me(&h)?; a.limit(format!("#{me}"), "report", 20, 86400)?; a.with(|s, n| s.report(me, b.id, n))?; Ok(Json(json!({}))) }
async fn say(State(a): Ctx, h: HeaderMap, Json(b): Json<Say>) -> Out { let me = a.me(&h)?; a.limit(format!("#{me}"), "say", 20, 60)?; let id = a.with(|s, n| s.say(me, b.id, &b.text, n))?; Ok(Json(json!({ "id": id }))) }
async fn talk(State(a): Ctx, h: HeaderMap, Json(b): Json<Id>) -> Out { let me = a.me(&h)?; let v = a.with(|s, _| s.talk(me, b.id))?; Ok(Json(json!({ "messages": v }))) }
async fn forget(State(a): Ctx, h: HeaderMap, Json(b): Json<Id>) -> Out { let me = a.me(&h)?; a.with(|s, _| s.forget(me, b.id))?; Ok(Json(json!({}))) }
async fn earned(State(a): Ctx, h: HeaderMap, Json(b): Json<Games>) -> Out { let me = a.me(&h)?; a.limit(format!("#{me}"), "earned", 60, 3600)?; a.with(|s, _| s.earned(me, &b.games))?; Ok(Json(json!({}))) }
async fn games(State(a): Ctx, h: HeaderMap, Json(b): Json<Id>) -> Out { let me = a.me(&h)?; let v = a.with(|s, _| s.games(me, b.id))?; Ok(Json(json!({ "games": v }))) }
async fn got(State(a): Ctx, h: HeaderMap, Json(b): Json<Got>) -> Out { let me = a.me(&h)?; let v = a.with(|s, _| s.got(me, b.id, b.game))?; Ok(Json(json!({ "got": v }))) }
async fn score(State(a): Ctx, h: HeaderMap, Json(b): Json<Score>) -> Out { let me = a.me(&h)?; a.with(|s, n| s.score(me, b.game, b.view, b.rating, &b.columns, n))?; Ok(Json(json!({}))) }
async fn board(State(a): Ctx, h: HeaderMap, Json(b): Json<Board>) -> Out { let me = a.me(&h)?; let (all, v) = a.with(|s, _| s.board(me, b.game, b.view, b.from, b.count, b.friends, &b.who))?; Ok(Json(json!({ "all": all, "rows": v }))) }

pub fn router(a: Arc<App>) -> Router {
    Router::new().route("/", get(|| async { Html(include_str!("page.html")) })).route("/v1/hello", get(|| async { Json(json!({ "live": 1 })) })).route("/v1/join", post(join)).route("/v1/use-code", post(use_code)).route("/v1/code", post(code)).route("/v1/rename", post(rename)).route("/v1/sync", post(sync)).route("/v1/bye", post(bye)).route("/v1/leave", post(leave)).route("/v1/sign-out", post(sign_out))
        .route("/v1/ask", post(ask)).route("/v1/accept", post(accept)).route("/v1/part", post(part)).route("/v1/block", post(block)).route("/v1/unblock", post(unblock)).route("/v1/report", post(report)).route("/v1/say", post(say)).route("/v1/talk", post(talk)).route("/v1/forget", post(forget))
        .route("/v1/earned", post(earned)).route("/v1/games", post(games)).route("/v1/got", post(got)).route("/v1/score", post(score)).route("/v1/board", post(board)).layer(DefaultBodyLimit::max(1 << 20)).with_state(a)
}

fn time() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
async fn run(folder: String, port: u16, stop: impl Future<Output = ()> + Send + 'static) -> Result<(), String> {
    std::fs::create_dir_all(format!("{folder}/backups")).map_err(|e| e.to_string())?; let app = App::new(Store::open(&format!("{folder}/live.db")).map_err(|e| e.to_string())?, Box::new(time)); let l = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.map_err(|e| e.to_string())?;
    // a copy every day, seven of them stay
    let a = app.clone(); tokio::spawn(async move { loop { let day = time() / 86400 % 7; let p = format!("{folder}/backups/live-{day}.db"); let old = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|e| e > Duration::from_secs(86400)); if old { let n = format!("{p}.new"); let _ = std::fs::remove_file(&n); let ok = a.store.lock().unwrap_or_else(|e| e.into_inner()).copy_to(&n).is_ok(); if ok { let _ = std::fs::rename(&n, &p); } } tokio::time::sleep(Duration::from_secs(3600)).await; } });
    axum::serve(l, router(app)).with_graceful_shutdown(stop).await.map_err(|e| e.to_string())
}

mod service {
    use std::{ffi::OsString, sync::{Mutex, mpsc}, time::Duration};
    use windows_service::{define_windows_service, service::*, service_control_handler::{self, ServiceControlHandlerResult}, service_dispatcher};
    pub const NAME: &str = "CrossbarLive"; pub static WHERE: Mutex<(String, u16)> = Mutex::new((String::new(), 0));
    define_windows_service!(entry, main);
    pub fn start() -> Result<(), String> { service_dispatcher::start(NAME, entry).map_err(|e| e.to_string()) }
    fn main(_: Vec<OsString>) {
        let (tx, rx) = mpsc::channel(); let Ok(h) = service_control_handler::register(NAME, move |c| match c { ServiceControl::Stop | ServiceControl::Shutdown => { let _ = tx.send(()); ServiceControlHandlerResult::NoError } ServiceControl::Interrogate => ServiceControlHandlerResult::NoError, _ => ServiceControlHandlerResult::NotImplemented }) else { return };
        let set = |s, c, code| { let _ = h.set_service_status(ServiceStatus { service_type: ServiceType::OWN_PROCESS, current_state: s, controls_accepted: c, exit_code: ServiceExitCode::Win32(code), checkpoint: 0, wait_hint: Duration::from_secs(10), process_id: None }); };
        set(ServiceState::Running, ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN, 0); let (f, p) = WHERE.lock().unwrap().clone(); let log = format!("{f}/error.txt");
        let r = tokio::runtime::Runtime::new().map_err(|e| e.to_string()).and_then(|t| t.block_on(super::run(f, p, async move { let _ = tokio::task::spawn_blocking(move || rx.recv()).await; }))); if let Err(e) = &r { let _ = std::fs::write(log, e); } set(ServiceState::Stopped, ServiceControlAccept::empty(), r.is_err() as u32);
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let svc = a.first().is_some_and(|x| x == "service"); let a = &a[svc as usize..]; let Some(folder) = a.first().cloned() else { eprintln!("crossbar-live [service] <folder> [port]"); std::process::exit(2) }; let port = a.get(1).and_then(|p| p.parse().ok()).unwrap_or(7790);
    let r = if svc { *service::WHERE.lock().unwrap() = (folder, port); service::start() } else { tokio::runtime::Runtime::new().unwrap().block_on(run(folder, port, std::future::pending())) }; if let Err(e) = r { eprintln!("{e}"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*; use axum::{body::{Body, to_bytes}, http::Request}; use std::sync::atomic::{AtomicI64, Ordering}; use tower::ServiceExt;
    struct T { r: Router, t: Arc<AtomicI64>, a: Arc<App> }
    fn new() -> T { let t = Arc::new(AtomicI64::new(1_800_000_000)); let u = t.clone(); let a = App::new(Store::open(":memory:").unwrap(), Box::new(move || u.load(Ordering::Relaxed))); T { r: router(a.clone()), t, a } }
    impl T {
        async fn call(&self, p: &str, key: &str, b: Value, ip: &str) -> (u16, Value) { let r = self.r.clone().oneshot(Request::post(format!("/v1/{p}")).header("content-type", "application/json").header("authorization", format!("Bearer {key}")).header("x-forwarded-for", ip).body(Body::from(b.to_string())).unwrap()).await.unwrap(); let s = r.status().as_u16(); let b = to_bytes(r.into_body(), 1 << 20).await.unwrap(); (s, serde_json::from_slice(&b).unwrap_or(Value::Null)) }
        async fn ok(&self, p: &str, key: &str, b: Value) -> Value { let (s, v) = self.call(p, key, b, "1.1.1.1").await; assert_eq!(s, 200, "{p}: {v}"); v }
        async fn no(&self, p: &str, key: &str, b: Value) -> String { let (s, v) = self.call(p, key, b, "1.1.1.1").await; assert!(s >= 400, "{p} should fail: {v}"); v["error"].as_str().unwrap_or("").into() }
        async fn join(&self, t: &str) -> (i64, String) { let v = self.ok("join", "", json!({ "tag": t })).await; (v["id"].as_i64().unwrap(), v["key"].as_str().unwrap().into()) }
    }
    #[tokio::test] async fn friends_and_messages() {
        let t = new(); let (a, ka) = t.join("Anna One").await; let (b, kb) = t.join("Ben").await; let (c, kc) = t.join("Carl").await; assert!(t.no("join", "", json!({ "tag": "annaone" })).await.contains("Someone else")); for x in ["ab", "1abc", "toolongforatagxyz", "a<b>c", "Admin", "Xbox Live"] { assert!(!t.no("join", "", json!({ "tag": x })).await.is_empty()); }
        // strangers can't see or write anything
        assert!(t.no("say", &ka, json!({ "id": b, "text": "hi" })).await.contains("friends")); assert!(!t.no("games", &ka, json!({ "id": b })).await.is_empty() && !t.no("talk", &ka, json!({ "id": b })).await.is_empty());
        t.ok("sync", &kb, json!({ "playing": { "id": 5, "name": "Halo 2" }, "motto": "secret", "pic": 3 })).await; t.ok("ask", &ka, json!({ "tag": "BEN" })).await; let s = t.ok("sync", &ka, json!({})).await; assert_eq!(s["asked"][0]["tag"], "Ben"); assert_eq!((s["asked"][0]["motto"].as_str(), s["asked"][0]["online"].as_bool(), s["friends"].as_array().unwrap().len()), (Some(""), Some(false), 0));
        // only the asked one can accept
        assert!(!t.no("accept", &ka, json!({ "id": b })).await.is_empty() && !t.no("accept", &kc, json!({ "id": a })).await.is_empty()); let s = t.ok("sync", &kb, json!({ "playing": { "id": 5, "name": "Halo 2" } })).await; assert_eq!(s["asking"][0]["id"], a); t.ok("accept", &kb, json!({ "id": a })).await;
        let s = t.ok("sync", &ka, json!({})).await; assert_eq!((s["friends"][0]["playing"]["name"].as_str(), s["friends"][0]["online"].as_bool()), (Some("Halo 2"), Some(true)));
        t.ok("say", &ka, json!({ "id": b, "text": " hello\u{7}\n you " })).await; let s = t.ok("sync", &kb, json!({})).await; assert_eq!((s["me"]["unread"].as_i64(), s["friends"][0]["unread"].as_i64()), (Some(1), Some(1))); let v = t.ok("talk", &kb, json!({ "id": a })).await; assert_eq!((v["messages"][0]["text"].as_str(), v["messages"][0]["mine"].as_bool()), (Some("hello   you"), Some(false))); assert_eq!(t.ok("sync", &kb, json!({})).await["me"]["unread"], 0);
        assert!(!t.no("talk", &kc, json!({ "id": a })).await.is_empty() && !t.no("say", &ka, json!({ "id": b, "text": " \n " })).await.is_empty());
        // gone after a while, or at once
        t.t.fetch_add(200, Ordering::Relaxed); let s = t.ok("sync", &ka, json!({})).await; assert_eq!((s["friends"][0]["online"].as_bool(), s["friends"][0]["playing"].is_null()), (Some(false), true)); t.ok("sync", &kb, json!({})).await; t.ok("bye", &kb, json!({})).await; assert_eq!(t.ok("sync", &ka, json!({})).await["friends"][0]["online"], false);
        t.ok("sync", &kb, json!({ "hidden": true, "playing": { "id": 1, "name": "X" } })).await; let s = t.ok("sync", &ka, json!({})).await; assert_eq!((s["friends"][0]["online"].as_bool(), s["friends"][0]["seen"].as_i64(), s["friends"][0]["playing"].is_null()), (Some(false), Some(0), true));
        // who asks somebody that asked them is a friend at once; a blocked one does not learn about it
        t.ok("ask", &kc, json!({ "tag": "Anna One" })).await; assert!(t.ok("ask", &ka, json!({ "tag": "Carl" })).await["say"].as_str().unwrap().contains("friends now")); t.ok("block", &ka, json!({ "id": c })).await; assert_eq!(t.ok("ask", &kc, json!({ "tag": "Anna One" })).await["say"], "Request sent"); let s = t.ok("sync", &ka, json!({})).await; assert_eq!((s["friends"].as_array().unwrap().len(), s["asking"].as_array().unwrap().len(), s["blocked"][0]["id"].as_i64()), (1, 0, Some(c))); assert!(!t.no("say", &kc, json!({ "id": a, "text": "x" })).await.is_empty()); t.ok("unblock", &ka, json!({ "id": c })).await; t.ok("ask", &kc, json!({ "tag": "Anna One" })).await; assert_eq!(t.ok("sync", &ka, json!({})).await["asking"][0]["id"], c);
        // leaving takes everything along
        t.ok("say", &kb, json!({ "id": a, "text": "bye" })).await; t.ok("report", &ka, json!({ "id": b })).await; t.ok("leave", &kb, json!({})).await; assert_eq!(t.call("sync", &kb, json!({}), "1.1.1.1").await.0, 401); assert_eq!(t.ok("sync", &ka, json!({})).await["friends"].as_array().unwrap().len(), 0); let s = t.a.store.lock().unwrap(); for q in ["messages", "keys WHERE who=2", "friends WHERE b=2 OR a=2", "reports"] { assert_eq!(s.db.query_row(&format!("SELECT COUNT(*) FROM {q}"), [], |r| r.get::<_, i64>(0)).unwrap(), 0, "{q}"); }
    }
    #[tokio::test] async fn achievements_and_boards() {
        let t = new(); let (a, ka) = t.join("Anna").await; let (b, kb) = t.join("Ben").await; let (_, kc) = t.join("Carl").await; t.ok("ask", &ka, json!({ "tag": "Ben" })).await; t.ok("accept", &kb, json!({ "id": a })).await;
        t.ok("earned", &ka, json!({ "games": [{ "id": 9, "name": "Game", "total": 50, "max": 1000, "played": 7, "got": [[1, 10, 100], [2, 20, 0]] }] })).await; t.ok("earned", &ka, json!({ "games": [{ "id": 9, "name": "Game", "total": 50, "max": 1000, "got": [[2, 20, 300], [3, 5, 1]] }] })).await;
        let v = t.ok("games", &kb, json!({ "id": a })).await; assert_eq!((v["games"][0]["done"].as_i64(), v["games"][0]["score"].as_i64(), v["games"][0]["played"].as_i64()), (Some(3), Some(35), Some(7))); assert_eq!(t.ok("got", &kb, json!({ "id": a, "game": 9 })).await["got"], json!([[1, 10, 100], [2, 20, 300], [3, 5, 1]])); assert!(!t.no("got", &kc, json!({ "id": a, "game": 9 })).await.is_empty() && !t.no("earned", &ka, json!({ "games": [{ "id": 1, "name": "x", "total": 1, "max": 99999 }] })).await.is_empty()); assert_eq!(t.ok("sync", &kb, json!({})).await["friends"][0]["score"], 35);
        for (k, r) in [(&ka, 50), (&kb, 70), (&kc, 70), (&ka, 40)] { t.ok("score", k, json!({ "game": 9, "view": 1, "rating": r, "columns": [[7, r * 2]] })).await; } let v = t.ok("board", &ka, json!({ "game": 9, "view": 1, "from": 1, "count": 10 })).await; assert_eq!(v["all"], 3); let r: Vec<(i64, i64)> = v["rows"].as_array().unwrap().iter().map(|r| (r["rank"].as_i64().unwrap(), r["rating"].as_i64().unwrap())).collect(); assert_eq!(r, [(1, 70), (1, 70), (3, 50)]); assert_eq!(v["rows"][2]["columns"], json!([[7, 100]]));
        let v = t.ok("board", &ka, json!({ "game": 9, "view": 1, "count": 10, "friends": true })).await; assert_eq!(v["rows"].as_array().unwrap().len(), 2); let v = t.ok("board", &ka, json!({ "game": 9, "view": 1, "count": 10, "who": [b] })).await; assert_eq!(v["rows"][0]["tag"], "Ben");
    }
    #[tokio::test] async fn keys_codes_and_limits() {
        let t = new(); let (a, ka) = t.join("Anna").await; let c = t.ok("code", &ka, json!({})).await["code"].as_str().unwrap().to_string(); let v = t.ok("use-code", "", json!({ "code": format!("{}-{}", c[..4].to_lowercase(), &c[4..]) })).await; assert_eq!(v["id"], a); let k2 = v["key"].as_str().unwrap().to_string(); assert_ne!(k2, ka); t.ok("sync", &k2, json!({})).await; t.ok("sync", &ka, json!({})).await; assert!(!t.no("use-code", "", json!({ "code": c })).await.is_empty()); t.ok("sign-out", &k2, json!({})).await; assert_eq!(t.call("sync", &k2, json!({}), "1.1.1.1").await.0, 401); t.ok("sync", &ka, json!({})).await;
        let c = t.ok("code", &ka, json!({})).await["code"].as_str().unwrap().to_string(); t.t.fetch_add(601, Ordering::Relaxed); assert!(t.no("use-code", "", json!({ "code": c })).await.contains("too old")); assert_eq!(t.ok("rename", &ka, json!({ "tag": "ANNA" })).await["tag"], "ANNA");
        for bad in ["", "x", &"0".repeat(64)] { assert_eq!(t.call("sync", bad, json!({}), "2.2.2.2").await.0, 401); } let mut last = 0; for i in 0..12 { last = t.call("join", "", json!({ "tag": format!("Many {i}") }), "3.3.3.3").await.0; } assert_eq!(last, 429); let (b, kb) = t.join("Ben").await; t.ok("ask", &ka, json!({ "tag": "Ben" })).await; t.ok("accept", &kb, json!({ "id": a })).await; let mut last = 0; for _ in 0..25 { last = t.call("say", &ka, json!({ "id": b, "text": "spam" }), "1.1.1.1").await.0; } assert_eq!(last, 429);
        assert!(t.call("sync", &ka, json!({ "motto": "x".repeat(2 << 20) }), "1.1.1.1").await.0 >= 400); let s = t.a.store.lock().unwrap(); assert!(s.db.query_row("SELECT hash FROM keys LIMIT 1", [], |r| r.get::<_, Vec<u8>>(0)).unwrap().len() == 32, "only the hash of a key is kept");
    }
}
