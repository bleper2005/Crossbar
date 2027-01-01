//! "Load Games from USB": looks for games on USB drives and copies them to this PC as ISO files.
//! The real work, with all its checks, is done by x360iso.exe.
use crate::menu::Found;
use std::{io::{BufRead, BufReader}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::mpsc, time::Instant};

const NO_CONSOLE: u32 = 0x0800_0000;
fn tool(exe: &Path) -> Command { let mut c = Command::new(exe); c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(NO_CONSOLE); c }

pub fn find(exe: &Path, out: &Path, also: &[PathBuf]) -> Result<Vec<Found>, String> {
    let o = tool(exe).arg("find").arg(out).args(also).output().map_err(|e| format!("The USB drives could not be read: {e}"))?; let t = String::from_utf8_lossy(&o.stdout);
    let v = t.lines().filter_map(|l| { let c: Vec<&str> = l.strip_prefix("@game\t")?.split('\t').collect(); (c.len() == 5).then(|| Found { path: c[1].into(), name: c[2].into(), size: c[3].parse().unwrap_or(0), have: c[4] == "have", bad: c[4] == "unfinished" }) }).collect::<Vec<_>>();
    if v.is_empty() { if let Some(p) = t.lines().find_map(|l| l.strip_prefix("@problem ")) { return Err(format!("The USB drive could not be read: {p}")); } if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).trim().to_string()); } } Ok(v)
}

enum Line { Part(PathBuf), Write(u64, u64), Check(u64, u64), Text(String) }
/// Games being copied, one after another.
pub struct Job {
    exe: PathBuf, out: PathBuf, games: Vec<Found>, at: usize, child: Child, rx: mpsc::Receiver<Line>, pub part: Option<PathBuf>, last: String,
    done: u64, total: u64, checking: bool, begin: Instant, phase: Instant, started: Instant, speed: f64, check: f64, bar: f32, left: f32, bad: Vec<String>,
}
pub enum Step { Going, Finished(String), Failed(String) }

impl Job {
    /// speed and check: bytes per second of the last time, for the first estimate
    pub fn start(exe: &Path, out: &Path, games: Vec<Found>, speed: f64, check: f64) -> Result<Self, String> {
        let (child, rx) = Self::run(exe, out, &games[0])?; let n = Instant::now(); let total = games[0].size;
        Ok(Self { exe: exe.into(), out: out.into(), games, at: 0, child, rx, part: None, last: String::new(), done: 0, total, checking: false, begin: n, phase: n, started: n, speed, check, bar: 0., left: 0., bad: vec![] })
    }
    fn run(exe: &Path, out: &Path, g: &Found) -> Result<(Child, mpsc::Receiver<Line>), String> {
        let mut c = tool(exe).arg("load").arg(&g.path).arg(out).spawn().map_err(|e| format!("Loading could not start: {e}"))?; crate::tie(&c); let (tx, rx) = mpsc::channel();
        let (o, e, tx2) = (c.stdout.take().unwrap(), c.stderr.take().unwrap(), tx.clone());
        std::thread::spawn(move || for l in BufReader::new(o).lines().map_while(Result::ok) {
            let two = |s: &str| { let (a, b) = s.split_once(' ')?; Some((a.parse().ok()?, b.parse().ok()?)) };
            let l = if let Some((a, b)) = l.strip_prefix("@w ").and_then(two) { Line::Write(a, b) } else if let Some((a, b)) = l.strip_prefix("@v ").and_then(two) { Line::Check(a, b) } else if let Some(p) = l.strip_prefix("@part ") { Line::Part(p.into()) } else { Line::Text(l) };
            if tx.send(l).is_err() { return; } });
        std::thread::spawn(move || for l in BufReader::new(e).lines().map_while(Result::ok) { let _ = tx2.send(Line::Text(l)); });
        Ok((c, rx))
    }
    fn read(&mut self) {
        while let Ok(l) = self.rx.try_recv() { match l {
            Line::Part(p) => self.part = Some(p),
            Line::Write(d, t) => { self.checking = false; self.done = d; self.total = t; let s = self.phase.elapsed().as_secs_f64(); if s > 2.5 { self.speed = d as f64 / s; } }
            Line::Check(d, t) => { if !self.checking { self.checking = true; self.phase = Instant::now(); } self.done = d; self.total = t; let s = self.phase.elapsed().as_secs_f64(); if s > 1.5 { self.check = d as f64 / s; } }
            Line::Text(t) => if let Some(f) = t.trim().strip_prefix("FAILED: ").or(t.trim().strip_prefix("ERROR: ")) { if self.last.is_empty() || !f.contains(" failed:") { self.last = f.to_string(); } },
        } }
    }
    pub fn step(&mut self) -> Step {
        self.read();
        if let Ok(Some(code)) = self.child.try_wait() {
            std::thread::sleep(std::time::Duration::from_millis(30)); self.read(); let g = self.games[self.at].name.clone();
            if !code.success() { self.bad.push(if self.last.is_empty() { format!("{g} could not be loaded") } else { format!("{g}: {}", self.last) }); self.last.clear(); } // the other games still get their turn
            self.part = None; self.at += 1;
            if self.at == self.games.len() { let ok = self.at - self.bad.len(); if !self.bad.is_empty() { let t = self.bad.join(".  "); return Step::Failed(if ok > 0 { format!("{ok} of {} games are ready to play.  {t}", self.at) } else { t }); } return Step::Finished(if self.at == 1 { format!("{g} is ready to play") } else { format!("{} games are ready to play", self.at) }); }
            match Self::run(&self.exe, &self.out, &self.games[self.at]) { Ok((c, r)) => { self.child = c; self.rx = r; self.done = 0; self.total = self.games[self.at].size; self.checking = false; self.phase = Instant::now(); self.started = self.phase; } Err(e) => return Step::Failed(e) }
        }
        Step::Going
    }
    /// How far everything is (0 to 1), and the seconds left once they can be judged. Based on the measured speeds.
    pub fn estimate(&mut self) -> (f32, Option<f32>) {
        let rest: u64 = self.games[self.at + 1..].iter().map(|g| g.size).sum(); let (w, c) = (self.speed.max(1e5), self.check.max(1e5));
        let now = if self.checking { (self.total - self.done.min(self.total)) as f64 / c } else { (self.total - self.done.min(self.total)) as f64 / w + self.total as f64 / c };
        let left = (now + rest as f64 / w + rest as f64 / c) as f32; let gone = self.begin.elapsed().as_secs_f32();
        self.left = if self.left == 0. { left } else { self.left + (left - self.left) * 0.04 }; self.bar = self.bar.max((gone / (gone + self.left.max(0.1))).min(0.995));
        (self.bar, (self.started.elapsed().as_secs_f32() > 3. || self.at > 0).then_some(self.left))
    }
    pub fn name(&self) -> &str { &self.games[self.at].name }
    pub fn count(&self) -> (usize, usize) { (self.at + 1, self.games.len()) }
    pub fn checking(&self) -> bool { self.checking }
    pub fn speeds(&self) -> (f64, f64) { (self.speed, self.check) }
    /// Stops and removes the unfinished file.
    pub fn cancel(&mut self) { self.read(); let _ = self.child.kill(); let _ = self.child.wait(); if let Some(p) = self.part.take() { clean(&p); } }
}
/// Deletes an unfinished ISO of ours, and nothing else.
pub fn clean(p: &Path) { if p.to_string_lossy().to_lowercase().ends_with(".iso.part") { let _ = std::fs::remove_file(p); } }
