//! Plays the menu sounds and the music.
use crate::menu::Snd;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex};

type Clip = Arc<(Vec<[f32; 2]>, f32)>;
struct Voice { clip: Clip, at: f64, gain: f32 }
#[derive(Default)]
struct Mix { voices: Vec<Voice>, music: Option<Clip>, music_at: f64, music_now: f32, music_to: f32, sfx: f32 }
pub struct Sound { mix: Arc<Mutex<Mix>>, clips: Vec<(usize, Snd, Clip)>, stream: Option<cpal::Stream>, broken: Arc<AtomicBool>, retry: std::time::Instant }

fn ogg(b: &'static [u8]) -> Clip {
    let mut r = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(b)).unwrap(); let rate = r.ident_hdr.audio_sample_rate as f32; let mut v = vec![];
    while let Ok(Some(p)) = r.read_dec_packet_itl() { v.extend(p.chunks_exact(2).map(|c| [c[0] as f32 / 32768., c[1] as f32 / 32768.])); }
    Arc::new((v, rate))
}
fn at(c: &Clip, p: f64, looped: bool) -> [f32; 2] {
    let n = c.0.len(); let i = p as usize; let f = (p - i as f64) as f32; let a = c.0[i]; let b = if i + 1 < n { c.0[i + 1] } else if looped { c.0[0] } else { [0.; 2] }; [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
}
impl Mix {
    fn fill(&mut self, out: &mut [f32], ch: usize, rate: f32) {
        let k = 1. - (-1. / (rate * 0.45)).exp();
        for fr in out.chunks_mut(ch) {
            let mut s = [0f32; 2]; self.music_now += (self.music_to - self.music_now) * k;
            if let Some(m) = &self.music { if self.music_now > 0.0005 { let v = at(m, self.music_at, true); s = [v[0] * self.music_now, v[1] * self.music_now]; self.music_at += (m.1 / rate) as f64; if self.music_at >= m.0.len() as f64 { self.music_at -= m.0.len() as f64; } } }
            for v in &mut self.voices { let x = at(&v.clip, v.at, false); s[0] += x[0] * v.gain; s[1] += x[1] * v.gain; v.at += (v.clip.1 / rate) as f64; }
            self.voices.retain(|v| v.at < v.clip.0.len() as f64 - 1.);
            for (i, o) in fr.iter_mut().enumerate() { *o = if ch == 1 { (s[0] + s[1]) * 0.5 } else if i < 2 { s[i].clamp(-1., 1.) } else { 0. }; }
        }
    }
}
impl Sound {
    pub fn new(silent: bool) -> Self {
        macro_rules! clip { ($n:expr) => { ogg(include_bytes!(concat!("../assets/", $n, ".ogg"))) } }
        let mut clips = vec![(0, Snd::Move, clip!("move")), (0, Snd::Enter, clip!("enter")), (0, Snd::Back, clip!("back")), (0, Snd::Panel, clip!("panel")), (0, Snd::No, clip!("no")), (0, Snd::Start, clip!("start")), (0, Snd::Launch, clip!("launch"))];
        // 1 = blades, 2 = channels, 3 = tiles
        macro_rules! set { ($n:literal, $p:literal) => { clips.extend([(Snd::Move, clip!(concat!($p, "move"))), (Snd::Tab, clip!(concat!($p, "tab"))), (Snd::Page, clip!(concat!($p, "page"))), (Snd::Enter, clip!(concat!($p, "enter"))), (Snd::Back, clip!(concat!($p, "back"))), (Snd::Panel, clip!(concat!($p, "page"))), (Snd::Start, clip!(concat!($p, "start")))].map(|c| ($n, c.0, c.1))); } }
        set!(1, "blades_"); set!(2, "channels_"); set!(3, "tiles_");
        let mut s = Self { mix: Default::default(), clips, stream: None, broken: Default::default(), retry: std::time::Instant::now() };
        if !silent { s.open(); let m = s.mix.clone(); std::thread::spawn(move || { let c = clip!("music"); m.lock().unwrap().music = Some(c); }); } s
    }
    fn open(&mut self) {
        self.retry = std::time::Instant::now(); self.broken.store(false, Ordering::Relaxed);
        self.stream = (|| {
            let d = cpal::default_host().default_output_device()?; let c = d.default_output_config().ok()?; if c.sample_format() != cpal::SampleFormat::F32 { return None; }
            let (m, b, ch, rate) = (self.mix.clone(), self.broken.clone(), c.channels() as usize, c.sample_rate() as f32);
            let s = d.build_output_stream(c.config(), move |o: &mut [f32], _: &_| m.lock().unwrap().fill(o, ch, rate), move |_| b.store(true, Ordering::Relaxed), None).ok()?; s.play().ok()?; Some(s)
        })();
        if self.stream.is_none() { self.broken.store(true, Ordering::Relaxed); }
    }
    /// Called every frame. Opens the output again when headphones were unplugged or changed.
    pub fn update(&mut self, music: f32, sounds: f32, silent: bool) {
        { let mut m = self.mix.lock().unwrap(); m.music_to = music; m.sfx = sounds; }
        if !silent && self.broken.load(Ordering::Relaxed) && self.retry.elapsed().as_secs() >= 3 { self.open(); }
    }
    pub fn play(&mut self, s: Snd, dash: usize) {
        let set = [0, 1, 2, 2, 3, 3, 2, 3, 3][dash.min(8)]; let plain = match s { Snd::Tab => Snd::Move, Snd::Page => Snd::Enter, s => s };
        let Some((_, _, c)) = self.clips.iter().find(|c| c.0 == set && c.1 == s).or_else(|| self.clips.iter().find(|c| c.0 == 0 && c.1 == plain)) else { return }; let mut m = self.mix.lock().unwrap(); let gain = m.sfx; if gain > 0. && m.voices.len() < 16 { let clip = c.clone(); m.voices.push(Voice { clip, at: 0., gain }); } }
    /// For the self test: is the output open, and does the mixer make sound?
    pub fn state(&self) -> String {
        let mut m = Mix { music: self.mix.lock().unwrap().music.clone(), music_to: 0.3, music_now: 0.3, sfx: 1., ..Default::default() }; m.voices.push(Voice { clip: self.clips[1].2.clone(), at: 0., gain: 1. });
        let mut b = vec![0f32; 96000]; m.fill(&mut b, 2, 48000.); let top = b.iter().fold(0f32, |a, x| a.max(x.abs()));
        format!("{}, music loaded: {}, loudest sample of a trial mix {top:.2}, voices left {}", if self.stream.is_some() && !self.broken.load(Ordering::Relaxed) { "open" } else { "NOT open" }, m.music.is_some(), m.voices.len())
    }
    /// Gives the sound output back while a game runs.
    pub fn sleep(&mut self, on: bool) { if on { self.stream = None; } else if self.stream.is_none() { self.mix.lock().unwrap().voices.clear(); self.open(); } }
}
