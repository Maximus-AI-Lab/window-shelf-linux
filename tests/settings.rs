use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use window_shelf::settings::*;
use window_shelf::store::Store;

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("window-shelf-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    path
}
fn sample() -> Settings {
    Settings { idle_seconds: 42, rules: vec![Rule { id: "a".into(), app: "chat".into(), name: "Chat".into(), ..Rule::default() }], ..Settings::default() }
}

#[test]
fn values_stay_inside_their_limits() {
    let s = Settings::parse(r#"{"idle_seconds":0,"hold_ms":4294967295,"animation_ms":99999,"accent":"gold","rules":[{"app":"a","visible_pixels":99999},{"app":"  "},{"title":"x"}]}"#).unwrap();
    assert_eq!((s.idle_seconds, s.hold_ms, s.animation_ms, s.accent.as_str()), (1, 10_000, 2_000, "Gold"));
    assert_eq!(s.rules.len(), 2, "a rule that names nothing is dropped");
    assert_eq!(s.rules[0].visible_pixels, 400);
    assert_eq!(s.clone().cleaned(), s, "cleaning twice changes nothing");
}

#[test]
fn hostile_json_is_refused_or_cut() {
    for bad in ["", "[]", "null", "{\"idle_seconds\":-1}", "{\"rules\":[{\"side\":\"middle\"}]}", "{\"rules\":{}}"] {
        assert!(Settings::parse(bad).is_err(), "{bad}");
    }
    assert!(Settings::parse(&"[".repeat(200_000)).is_err());
    assert!(Settings::parse(&format!("{{\"accent\":\"{}\"}}", "a".repeat(MAX_JSON))).is_err());
    let many: Vec<String> = (0..300).map(|i| format!("{{\"app\":\"{}{i}\",\"id\":\"../../x\"}}", "é".repeat(300))).collect();
    let s = Settings::parse(&format!("{{\"rules\":[{}]}}", many.join(","))).unwrap();
    assert_eq!(s.rules.len(), MAX_RULES);
    assert!(s.rules.iter().all(|r| r.app.chars().count() <= MAX_TEXT && !r.id.contains(['.', '/'])));
    let mut ids: Vec<_> = s.rules.iter().map(|r| &r.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), MAX_RULES);
}

#[test]
fn shortcuts() {
    assert_eq!(shortcut("<ctrl><Alt>w").as_deref(), Some("<Alt><Control>w"));
    assert_eq!(shortcut("F9").as_deref(), Some("F9"));
    assert_eq!(shortcut("<Super>Left").as_deref(), Some("<Super>Left"));
    for bad in ["a", "<Shift>a", "Return", "", "<Control>", "<Control", "<Hyper>a", "<Control>a b", "<Control>;", "F99"] {
        assert_eq!(shortcut(bad), None, "{bad}");
    }
    let s = Settings::parse(r#"{"show_all_shortcut":"<Alt>a","rules":[{"app":"x","shortcut":"<Alt>A"},{"app":"y","shortcut":"<Alt>b"}]}"#).unwrap();
    assert_eq!((s.rules[0].shortcut.as_str(), s.rules[1].shortcut.as_str()), ("", "<Alt>b"));
}

#[test]
fn saves_and_loads() {
    let dir = folder("save");
    let store = Store::new(&dir);
    assert_eq!(store.load(), (Settings::default(), None));
    store.save(&sample()).unwrap();
    assert_eq!(store.load(), (sample(), None));
    let left: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["settings.json"], "no temporary file stays behind");
    // On the server's shared disk every file is open to all, so this is only checked where modes exist.
    if fs::metadata(&dir).unwrap().permissions().mode() & 0o777 == 0o700 {
        assert_eq!(fs::metadata(dir.join("settings.json")).unwrap().permissions().mode() & 0o777, 0o600);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn damaged_file_falls_back_to_the_backup() {
    let dir = folder("damaged");
    let store = Store::new(&dir);
    store.save(&sample()).unwrap();
    store.save(&Settings { idle_seconds: 7, ..sample() }).unwrap();
    fs::write(dir.join("settings.json"), b"\xff\xfe{ cut").unwrap();
    let (settings, notice) = store.load();
    assert_eq!(settings, sample());
    assert!(notice.unwrap().contains("backup"));
    assert!(fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains("damaged")), "the damaged file is kept");
    // Saving over a damaged file must not replace the good backup with it.
    fs::write(dir.join("settings.json"), "{").unwrap();
    store.save(&Settings { idle_seconds: 8, ..sample() }).unwrap();
    fs::write(dir.join("settings.json"), "{").unwrap();
    assert_eq!(store.load().0, sample());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_link_in_the_way_is_not_written_through() {
    let dir = folder("link");
    fs::create_dir_all(&dir).unwrap();
    let target = dir.join("precious");
    fs::write(&target, "keep").unwrap();
    symlink(&target, dir.join(format!("settings.{}.tmp", std::process::id()))).unwrap();
    symlink(&target, dir.join("settings.json")).unwrap();
    Store::new(&dir).save(&sample()).unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unknown_looks_and_lights_become_the_usual_ones() {
    let s = Settings::parse(r#"{"look":"carbon RED","look_background":"Aurora","glow_style":"neon"}"#).unwrap();
    assert_eq!((s.look.as_str(), s.look_background.as_str(), s.glow_style.as_str()), ("Carbon red", "Aurora", "Neon"));
    let s = Settings::parse(r#"{"look":"url(x)","look_background":"}","glow_style":""}"#).unwrap();
    assert_eq!((s.look.as_str(), s.look_background.as_str(), s.glow_style.as_str()), ("System", "Auto", "Around"));
}
