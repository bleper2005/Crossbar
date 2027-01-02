//! Settings for a single game and for the controller: what can be chosen, and the words the emulator gets for it.
//! The first choice never sends anything, so a game without settings starts exactly as before.
use std::collections::BTreeMap;

pub struct Opt { pub id: &'static str, pub name: &'static str, /** what it does, in one line */ pub says: &'static str, /** saved as, shown as, sent to the emulator */ pub values: &'static [(&'static str, &'static str, &'static [&'static str])] }
pub type Set = BTreeMap<String, String>;

pub const OPTS: [Opt; 11] = [
    Opt { id: "resolution", name: "Resolution", says: "A sharper picture. Needs a fast graphics card.", values: &[("", "Original", &[]), ("2", "2x", &["--draw_resolution_scale_x=2", "--draw_resolution_scale_y=2"]), ("3", "3x", &["--draw_resolution_scale_x=3", "--draw_resolution_scale_y=3"])] },
    Opt { id: "edges", name: "Smooth Edges", says: "Makes jagged lines softer.", values: &[("", "Off", &[]), ("fxaa", "On", &["--postprocess_antialiasing=fxaa"]), ("extreme", "Strong", &["--postprocess_antialiasing=fxaa_extreme"])] },
    Opt { id: "sharp", name: "Sharpening", says: "How the picture is made bigger for your screen.", values: &[("", "Off", &[]), ("cas", "On", &["--postprocess_scaling_and_sharpening=cas"]), ("fsr", "Strong (FSR)", &["--postprocess_scaling_and_sharpening=fsr"])] },
    Opt { id: "textures", name: "Distant Ground", says: "Keeps roads and floors sharp far away.", values: &[("", "Original", &[]), ("4", "Sharper", &["--anisotropic_override=3"]), ("16", "Sharpest", &["--anisotropic_override=5"])] },
    Opt { id: "shape", name: "Picture", says: "What happens if your screen has another shape than the game.", values: &[("", "Keep Its Shape", &[]), ("fill", "Fill the Screen", &["--present_letterbox=false"])] },
    Opt { id: "light", name: "Light Fix", says: "Try it if places are far too bright or too dark.", values: &[("", "Off", &[]), ("fast", "On", &["--readback_resolve=fast"]), ("full", "Exact (Slower)", &["--readback_resolve=full"])] },
    Opt { id: "exact", name: "Graphics", says: "Exact can fix missing or dark things, but is much slower.", values: &[("", "Fast", &[]), ("rov", "Exact", &["--render_target_path_d3d12=rov"])] },
    Opt { id: "online", name: "Crossbar Live in the Game", says: "Friends and leaderboards in the game itself. Not every game likes it.", values: &[("", "Off", &[]), ("on", "On", &[])] }, // see start_game
    // the next ones are only for original Xbox games, see xbox.rs
    Opt { id: "old_engine", name: "Engine", says: "xemu needs the system files of your Xbox. Each engine has its own saves.", values: &[("", "Automatic", &[]), ("xemu", "xemu", &[]), ("built_in", "Built-in", &[])] },
    Opt { id: "old_resolution", name: "Resolution", says: "How sharp the picture is. It normally fits your screen.", values: &[("", "Fits Your Screen", &[]), ("1", "Original", &[]), ("2", "2x", &[]), ("3", "3x", &[]), ("4", "4x", &[])] },
    Opt { id: "old_wide", name: "Widescreen", says: "Games that can do it fill a wide screen. Others stay as they are.", values: &[("", "On", &[]), ("off", "Off", &[])] },
];
/// True if a game of this kind has this setting.
pub fn fits(o: &Opt, old: bool) -> bool { o.id == "shape" || o.id.starts_with("old_") == old }

/// Which choice is set. Something unknown, for example from a newer version, counts as the first one.
pub fn at(set: Option<&Set>, o: &Opt) -> usize { set.and_then(|s| s.get(o.id)).and_then(|v| o.values.iter().position(|x| x.0 == v)).unwrap_or(0) }
pub fn put(set: &mut Set, o: &Opt, v: usize) { match o.values.get(v) { Some(x) if v > 0 => { set.insert(o.id.into(), x.0.into()); } _ => { set.remove(o.id); } } }
pub fn arguments(set: Option<&Set>) -> Vec<String> { OPTS.iter().flat_map(|o| o.values[at(set, o)].2).map(|s| s.to_string()).collect() }
/// "Resolution 2x, Smooth Edges On", or nothing if all is as it was.
pub fn words(set: Option<&Set>) -> String { OPTS.iter().filter(|o| at(set, o) > 0).map(|o| format!("{} {}", o.name, o.values[at(set, o)].1)).collect::<Vec<_>>().join(", ") }

// ---- the controller. Every choice exists once for all games, and a game can have its own.

/// (saved as, shown as); the first one is the normal one.
pub struct Pad { pub id: &'static str, pub name: &'static str, pub says: &'static str, pub values: &'static [(&'static str, &'static str)] }
const ZONE: &[(&str, &str)] = &[("0", "Off"), ("5", "5%"), ("10", "10%"), ("15", "15%"), ("20", "20%"), ("25", "25%"), ("30", "30%"), ("40", "40%")];
pub const PADS: [Pad; 5] = [
    Pad { id: "dead_left", name: "Left Stick Dead Zone", says: "Raise it if you walk without touching the stick.", values: ZONE },
    Pad { id: "dead_right", name: "Right Stick Dead Zone", says: "Raise it if the camera moves by itself.", values: ZONE },
    Pad { id: "swap_sticks", name: "Swap Sticks", says: "The left stick does what the right one did.", values: &[("off", "Off"), ("on", "On")] },
    Pad { id: "invert_look", name: "Right Stick Up and Down", says: "Turned around, pushing up looks down.", values: &[("off", "Normal"), ("on", "Turned Around")] },
    Pad { id: "rumble", name: "Vibration", says: "How strong the controller vibrates.", values: &[("100", "Normal"), ("50", "Weak"), ("25", "Very Weak"), ("0", "Off")] },
];
/// The buttons: word for the emulator, name on an Xbox controller, name on a PlayStation controller.
pub const BUTTONS: [(&str, &str, &str); 16] = [("a", "A", "Cross"), ("b", "B", "Circle"), ("x", "X", "Square"), ("y", "Y", "Triangle"), ("lb", "LB", "L1"), ("rb", "RB", "R1"), ("lt", "LT", "L2"), ("rt", "RT", "R2"), ("ls", "Left Stick Press", "L3"), ("rs", "Right Stick Press", "R3"), ("back", "Back", "Share"), ("start", "Start", "Options"), ("up", "D-pad Up", "D-pad Up"), ("down", "D-pad Down", "D-pad Down"), ("left", "D-pad Left", "D-pad Left"), ("right", "D-pad Right", "D-pad Right")];
pub const NOTHING: &str = "none";

/// What a game uses: its own choice, or else the one for all games, or else the normal one.
fn pad_value<'a>(game: Option<&'a Set>, all: &'a Set, p: &Pad) -> usize { [game, Some(all)].into_iter().flatten().filter_map(|s| s.get(p.id)).filter_map(|v| { let v = if v == "off" && p.id == "rumble" { "0" } else { v }; p.values.iter().position(|x| x.0 == v) }).next().unwrap_or(0) }
pub fn pad_at(game: Option<&Set>, all: &Set, p: &Pad) -> usize { pad_value(game, all, p) }
pub fn has_own(game: Option<&Set>, id: &str) -> bool { game.is_some_and(|s| s.contains_key(id)) }
pub fn button_id(b: usize) -> String { format!("button_{}", BUTTONS[b].0) }
/// Which button this one acts as; none = it does nothing.
pub fn button_at(game: Option<&Set>, all: &Set, b: usize) -> Option<usize> { let id = button_id(b); let v = game.and_then(|s| s.get(&id)).or_else(|| all.get(&id)); match v.map(|s| s.as_str()) { Some(NOTHING) => None, Some(v) => Some(BUTTONS.iter().position(|x| x.0 == v).unwrap_or(b)), None => Some(b) } }
/// Saves a choice. For all games the normal one is not written down; in a game it is, because it can differ from the one for all games.
pub fn pad_put(set: &mut Set, id: &str, value: Option<&str>, normal: &str, game: bool) { match value { Some(v) if game || v != normal => { set.insert(id.into(), v.into()); } _ => { set.remove(id); } } }
pub fn pad_clear(set: &mut Set) { set.retain(|k, _| !k.starts_with("button_") && !PADS.iter().any(|p| p.id == k)); }
pub fn pad_own(set: Option<&Set>) -> bool { set.is_some_and(|s| s.keys().any(|k| k.starts_with("button_") || PADS.iter().any(|p| p.id == k))) }
/// Two buttons can act as the same one, but a game may then miss one. These are missing.
pub fn missing(game: Option<&Set>, all: &Set) -> Vec<usize> { let v: Vec<usize> = (0..BUTTONS.len()).filter_map(|b| button_at(game, all, b)).collect(); (0..BUTTONS.len()).filter(|b| !v.contains(b)).collect() }
pub fn pad_words(game: Option<&Set>, all: &Set) -> String {
    let mut v: Vec<String> = PADS.iter().filter(|p| pad_value(game, all, p) > 0).map(|p| format!("{}: {}", p.name, p.values[pad_value(game, all, p)].1)).collect();
    let n = (0..BUTTONS.len()).filter(|b| button_at(game, all, *b) != Some(*b)).count(); if n > 0 { v.insert(0, format!("{n} {} changed", if n == 1 { "button" } else { "buttons" })); } v.join(", ")
}
/// One line for the emulator, or nothing if everything is normal.
pub fn pad_argument(game: Option<&Set>, all: &Set) -> Option<String> {
    let mut v: Vec<String> = (0..BUTTONS.len()).filter_map(|b| match button_at(game, all, b) { Some(t) if t == b => None, Some(t) => Some(format!("{}={}", BUTTONS[b].0, BUTTONS[t].0)), None => Some(format!("{}={NOTHING}", BUTTONS[b].0)) }).collect();
    for p in &PADS { let k = pad_value(game, all, p); if k > 0 { let x = p.values[k].0; v.push(if x == "on" { p.id.into() } else { format!("{}={x}", p.id) }); } }
    (!v.is_empty()).then(|| format!("--pad_setup={}", v.join(",")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn settings() {
        let mut s = Set::new(); assert!(arguments(None).is_empty() && arguments(Some(&s)).is_empty() && words(None).is_empty());
        put(&mut s, &OPTS[0], 1); put(&mut s, &OPTS[4], 1); assert_eq!(arguments(Some(&s)), ["--draw_resolution_scale_x=2", "--draw_resolution_scale_y=2", "--present_letterbox=false"]); assert_eq!(words(Some(&s)), "Resolution 2x, Picture Fill the Screen");
        put(&mut s, &OPTS[0], 0); put(&mut s, &OPTS[4], 0); assert!(s.is_empty()); s.insert("resolution".into(), "9; rm".into()); assert!(arguments(Some(&s)).is_empty());
        for o in &OPTS { assert!(o.values[0].0.is_empty() && o.values[0].2.is_empty() && o.values.len() > 1); } let n = |old| OPTS.iter().filter(|o| fits(o, old)).map(|o| o.name).collect::<Vec<_>>(); assert_eq!(n(true), ["Picture", "Engine", "Resolution", "Widescreen"]); assert_eq!(n(false).len(), 8);
    }
    #[test] fn controller() {
        let (mut all, mut own) = (Set::new(), Set::new()); assert_eq!(pad_argument(None, &all), None); assert_eq!(pad_argument(Some(&own), &all), None);
        pad_put(&mut all, "dead_left", Some("15"), "0", false); pad_put(&mut all, "swap_sticks", Some("on"), "off", false); pad_put(&mut all, "button_a", Some("b"), "a", false); pad_put(&mut all, "button_b", Some("a"), "b", false);
        assert_eq!(pad_argument(None, &all).unwrap(), "--pad_setup=a=b,b=a,dead_left=15,swap_sticks"); assert!(missing(None, &all).is_empty());
        pad_put(&mut own, "dead_left", Some("0"), "0", true); pad_put(&mut own, "button_a", Some("a"), "a", true); pad_put(&mut own, "button_rt", Some(NOTHING), "rt", true); assert!(pad_own(Some(&own)) && has_own(Some(&own), "dead_left"));
        assert_eq!(pad_argument(Some(&own), &all).unwrap(), "--pad_setup=b=a,rt=none,swap_sticks"); assert_eq!(missing(Some(&own), &all), [1, 7]); assert_eq!(pad_words(Some(&own), &all), "2 buttons changed, Swap Sticks: On");
        pad_put(&mut own, "button_a", None, "a", true); own.insert("edges".into(), "fxaa".into()); pad_clear(&mut own); assert_eq!(own.len(), 1); pad_put(&mut all, "dead_left", Some("0"), "0", false); assert!(!all.contains_key("dead_left"));
        own.insert("rumble".into(), "off".into()); assert_eq!(pad_argument(Some(&own), &Set::new()).unwrap(), "--pad_setup=rumble=0"); // saved by 1.x
        own.insert("button_a".into(), "x y".into()); own.insert("rumble".into(), "--x".into()); assert_eq!(pad_argument(Some(&own), &Set::new()), None);
    }
}
