//! Settings for a single game: what can be chosen, and the words the emulator gets for it.
//! The first choice never sends anything, so a game without settings starts exactly as before.
use std::collections::BTreeMap;

pub struct Opt { pub id: &'static str, pub name: &'static str, /** what it does, in one line */ pub says: &'static str, /** saved as, shown as, sent to the emulator */ pub values: &'static [(&'static str, &'static str, &'static [&'static str])] }
pub type Set = BTreeMap<String, String>;

pub const OPTS: [Opt; 6] = [
    Opt { id: "resolution", name: "Resolution", says: "A sharper picture. Needs a fast graphics card.", values: &[("", "Original", &[]), ("2", "2x", &["--draw_resolution_scale_x=2", "--draw_resolution_scale_y=2"]), ("3", "3x", &["--draw_resolution_scale_x=3", "--draw_resolution_scale_y=3"])] },
    Opt { id: "edges", name: "Smooth Edges", says: "Makes jagged lines softer.", values: &[("", "Off", &[]), ("fxaa", "On", &["--postprocess_antialiasing=fxaa"]), ("extreme", "Strong", &["--postprocess_antialiasing=fxaa_extreme"])] },
    Opt { id: "sharp", name: "Sharpening", says: "How the picture is made bigger for your screen.", values: &[("", "Off", &[]), ("cas", "On", &["--postprocess_scaling_and_sharpening=cas"]), ("fsr", "Strong (FSR)", &["--postprocess_scaling_and_sharpening=fsr"])] },
    Opt { id: "textures", name: "Distant Ground", says: "Keeps roads and floors sharp far away.", values: &[("", "Original", &[]), ("4", "Sharper", &["--anisotropic_override=3"]), ("16", "Sharpest", &["--anisotropic_override=5"])] },
    Opt { id: "shape", name: "Picture", says: "What happens if your screen has another shape than the game.", values: &[("", "Keep Its Shape", &[]), ("fill", "Fill the Screen", &["--present_letterbox=false"])] },
    Opt { id: "rumble", name: "Vibration", says: "The motors in the controller.", values: &[("", "On", &[]), ("off", "Off", &["--vibration=false"])] },
];

/// Which choice is set. Something unknown, for example from a newer version, counts as the first one.
pub fn at(set: Option<&Set>, o: &Opt) -> usize { set.and_then(|s| s.get(o.id)).and_then(|v| o.values.iter().position(|x| x.0 == v)).unwrap_or(0) }
pub fn put(set: &mut Set, o: &Opt, v: usize) { match o.values.get(v) { Some(x) if v > 0 => { set.insert(o.id.into(), x.0.into()); } _ => { set.remove(o.id); } } }
pub fn arguments(set: Option<&Set>) -> Vec<String> { OPTS.iter().flat_map(|o| o.values[at(set, o)].2).map(|s| s.to_string()).collect() }
/// "Resolution 2x, Smooth Edges On", or nothing if all is as it was.
pub fn words(set: Option<&Set>) -> String { OPTS.iter().filter(|o| at(set, o) > 0).map(|o| format!("{} {}", o.name, o.values[at(set, o)].1)).collect::<Vec<_>>().join(", ") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn settings() {
        let mut s = Set::new(); assert!(arguments(None).is_empty() && arguments(Some(&s)).is_empty() && words(None).is_empty());
        put(&mut s, &OPTS[0], 1); put(&mut s, &OPTS[5], 1); assert_eq!(arguments(Some(&s)), ["--draw_resolution_scale_x=2", "--draw_resolution_scale_y=2", "--vibration=false"]); assert_eq!(words(Some(&s)), "Resolution 2x, Vibration Off");
        put(&mut s, &OPTS[0], 0); put(&mut s, &OPTS[5], 0); assert!(s.is_empty()); s.insert("resolution".into(), "9; rm".into()); assert!(arguments(Some(&s)).is_empty());
        for o in &OPTS { assert!(o.values[0].0.is_empty() && o.values[0].2.is_empty() && o.values.len() > 1); }
    }
}
