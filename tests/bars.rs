use window_shelf::core::*;
use window_shelf::settings::*;

const ONE: Monitor = Monitor { x: 0, y: 0, width: 1920, height: 1080 };
const TWO: Monitor = Monitor { x: 1920, y: 0, width: 1920, height: 1080 };

fn bar(id: &str, side: Side) -> Bar {
    Bar { id: id.into(), name: format!("Bar {id}"), side, items: vec![Item { target: "a.desktop".into(), ..Item::default() }], ..Bar::default() }
}
fn start(bars: Vec<Bar>) -> (Core, Vec<Action>) {
    let mut core = Core::new(Settings { bars, ..Settings::default() });
    let out = core.handle(Event::Hello { monitors: vec![ONE, TWO], primary: 1, windows: vec![], focus: None }, 0);
    (core, out)
}
fn edge(monitor: usize, side: Side) -> Event {
    Event::Edge { monitor, side, fullscreen: false }
}
fn out(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::ShowBar { id, keyboard, .. } => Some(format!("{}{id}", if *keyboard { "keys " } else { "+" })),
            Action::HideBar { id, .. } => Some(format!("-{id}")),
            _ => None,
        })
        .collect()
}
fn over(id: &str) -> Event {
    Event::BarEnter { id: id.into() }
}
fn off(id: &str) -> Event {
    Event::BarLeave { id: id.into() }
}

#[test]
fn comes_with_the_edge_and_leaves_after_its_time() {
    let (mut core, first) = start(vec![bar("a", Side::Bottom)]);
    assert!(out(&first).is_empty());
    assert_eq!(core.next_deadline(), None);
    // The main monitor is the second one.
    assert!(core.handle(edge(0, Side::Bottom), 0).is_empty());
    core.handle(Event::EdgeLeft { monitor: 0, side: Side::Bottom }, 5);
    let lit = core.handle(edge(1, Side::Bottom), 10);
    assert!(matches!(lit[..], [Action::Light { ms: 300, .. }]));
    assert!(core.tick(309).is_empty());
    assert_eq!(out(&core.tick(310)), ["+a"]);
    core.handle(Event::EdgeLeft { monitor: 1, side: Side::Bottom }, 400);
    core.handle(over("a"), 500);
    assert_eq!(core.next_deadline(), None, "it stays while the pointer is over it");
    core.handle(off("a"), 9_000);
    assert!(out(&core.tick(10_199)).is_empty());
    assert_eq!(out(&core.tick(10_200)), ["-a"]);
    assert_eq!(core.next_deadline(), None);
}

#[test]
fn a_short_touch_does_nothing() {
    let (mut core, _) = start(vec![bar("a", Side::Bottom)]);
    core.handle(edge(1, Side::Bottom), 0);
    assert_eq!(core.handle(Event::EdgeLeft { monitor: 1, side: Side::Bottom }, 100), [Action::LightOff]);
    assert_eq!(core.next_deadline(), None);
}

#[test]
fn back_to_the_edge_before_it_leaves_keeps_it() {
    let (mut core, _) = start(vec![bar("a", Side::Bottom)]);
    core.handle(edge(1, Side::Bottom), 0);
    core.tick(300);
    core.handle(over("a"), 400);
    core.handle(off("a"), 500);
    core.handle(edge(1, Side::Bottom), 600);
    assert_eq!(core.next_deadline(), None);
}

#[test]
fn the_shortcut_gives_the_keyboard_and_sends_it_back() {
    let (mut core, _) = start(vec![bar("a", Side::Left)]);
    let key = || Event::Shortcut { name: "bar:a".into() };
    assert_eq!(out(&core.handle(key(), 0)), ["keys a"]);
    core.handle(off("a"), 10);
    assert_eq!(core.next_deadline(), None, "it waits for a choice");
    assert_eq!(out(&core.handle(key(), 20)), ["-a"]);
    assert_eq!(out(&core.handle(key(), 30)), ["keys a"]);
    assert_eq!(out(&core.handle(Event::BarDone { id: "a".into() }, 40)), ["-a"]);
    assert_eq!(out(&core.toggle("bar A", 50).unwrap()), ["keys a"]);
}

#[test]
fn one_that_stays_never_leaves() {
    let (mut core, first) = start(vec![Bar { auto_hide: false, reserve: true, ..bar("a", Side::Left) }]);
    assert_eq!(out(&first), ["+a"]);
    assert!(matches!(&first[0], Action::Configure { edges, bars, .. } if edges.is_empty() && bars[0].on == 1 && bars[0].bar.reserve));
    for event in [over("a"), off("a"), Event::BarDone { id: "a".into() }] {
        assert!(out(&core.handle(event, 10)).is_empty());
    }
    assert_eq!(core.next_deadline(), None);
}

#[test]
fn a_click_bar_answers_to_clicks_only() {
    let (mut core, _) = start(vec![Bar { touch: Touch::Click, monitor: 1, ..bar("a", Side::Top) }]);
    core.handle(edge(0, Side::Top), 0);
    assert_eq!(core.next_deadline(), None);
    let click = || Event::EdgeClick { monitor: 0, side: Side::Top, fullscreen: false };
    assert_eq!(out(&core.handle(click(), 10)), ["+a"]);
    assert!(core.next_deadline().is_some(), "it does not stay for ever if the pointer never gets there");
    assert_eq!(out(&core.handle(click(), 20)), ["-a"]);
}

#[test]
fn a_change_is_shown_for_a_moment_and_the_others_stay_put() {
    let (mut core, _) = start(vec![bar("a", Side::Left), bar("b", Side::Right)]);
    let settings = Settings { bars: vec![bar("a", Side::Left), Bar { icon_size: 64, ..bar("b", Side::Right) }], ..Settings::default() };
    assert_eq!(out(&core.apply_settings(settings.clone(), 1_000)), ["+b"]);
    assert_eq!(out(&core.tick(3_500)), ["-b"]);
    // Changed again with the pointer over it: the old one is gone, and so is what was known of the pointer.
    core.handle(Event::Shortcut { name: "bar:b".into() }, 3_600);
    core.handle(over("b"), 3_700);
    let other = Settings { bars: vec![bar("a", Side::Left), Bar { icon_size: 65, ..bar("b", Side::Right) }], ..Settings::default() };
    core.apply_settings(other, 3_800);
    assert_eq!(out(&core.tick(6_300)), ["-b"]);
    core.apply_settings(settings.clone(), 6_400);
    core.tick(8_900);
    assert!(out(&core.apply_settings(settings, 9_000)).is_empty());
    assert!(out(&core.apply_settings(Settings::default(), 9_100)).is_empty());
    assert!(core.toggle("b", 9_200).is_none());
}

#[test]
fn only_windows_where_the_desktop_has_no_bars() {
    let mut core = Core::new(Settings { bars: vec![bar("a", Side::Left)], ..Settings::default() }).windows_only();
    let first = core.handle(Event::Hello { monitors: vec![ONE], primary: 0, windows: vec![], focus: None }, 0);
    assert!(matches!(&first[0], Action::Configure { edges, bars, .. } if edges.is_empty() && bars.is_empty()));
    assert!(core.handle(edge(0, Side::Left), 0).is_empty());
}

#[test]
fn what_an_item_may_be() {
    let item = |kind, target: &str| Item { kind, target: target.into(), ..Item::default() };
    let given = vec![
        item(ItemKind::App, "org.gnome.Calculator.desktop"),
        item(ItemKind::App, "/bin/sh"),
        item(ItemKind::App, ""),
        item(ItemKind::File, "/home/a/My file.txt"),
        item(ItemKind::File, "https://example.org"),
        item(ItemKind::File, "relative/path"),
        item(ItemKind::File, "javascript:alert(1)"),
        item(ItemKind::Separator, "ignored"),
    ];
    let bars = vec![Bar { items: given, icon_size: 9_999, tracks: 0, background: "aurora".into(), reserve: true, ..Bar::default() }, Bar::default()];
    let clean = Settings { bars, ..Settings::default() }.cleaned();
    let targets: Vec<&str> = clean.bars[0].items.iter().map(|i| i.target.as_str()).collect();
    assert_eq!(targets, ["org.gnome.Calculator.desktop", "/home/a/My file.txt", "https://example.org", ""]);
    assert_eq!((clean.bars[0].icon_size, clean.bars[0].tracks, clean.bars[0].background.as_str(), clean.bars[0].reserve), (96, 1, "Aurora", false));
    assert_ne!(clean.bars[0].id, clean.bars[1].id);
    assert_eq!(clean.clone().cleaned(), clean);
}

/// Random use: a bar is never hidden twice, never leaves under the pointer, and always leaves in the end.
#[test]
fn random_use_keeps_the_promises() {
    let mut seed = 0x1234_5678_9ABC_DEF1_u64;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let sides = [Side::Left, Side::Right, Side::Top, Side::Bottom];
    let (mut core, _) = start(vec![bar("a", Side::Left), Bar { touch: Touch::Click, ..bar("b", Side::Left) }, bar("c", Side::Top)]);
    let (mut now, mut shown, mut inside) = (0, [false; 3], [false; 3]);
    for step in 0..100_000 {
        now += next(600);
        let (i, side, monitor) = (next(3) as usize, sides[next(4) as usize], next(3) as usize);
        let id = ["a", "b", "c"][i].to_string();
        let mut done = false;
        let mut actions = match next(9) {
            0 | 1 => core.handle(edge(monitor, side), now),
            2 | 3 => core.handle(Event::EdgeLeft { monitor, side }, now),
            4 => { done = true; core.handle(Event::EdgeClick { monitor, side, fullscreen: next(5) == 0 }, now) }
            5 => { inside[i] = shown[i]; core.handle(Event::BarEnter { id }, now) }
            6 => { inside[i] = false; core.handle(Event::BarLeave { id }, now) }
            7 => { done = true; core.handle(Event::BarDone { id }, now) }
            _ => { done = true; core.handle(Event::Shortcut { name: format!("bar:{id}") }, now) }
        };
        actions.extend(core.tick(now));
        for action in &actions {
            if let Action::HideBar { id, .. } = action {
                let i = (id.as_bytes()[0] - b'a') as usize;
                assert!(shown[i], "step {step}: {id} hidden twice");
                assert!(!inside[i] || done, "step {step}: {id} left under the pointer");
                shown[i] = false;
                inside[i] = false;
            } else if let Action::ShowBar { id, .. } = action {
                shown[(id.as_bytes()[0] - b'a') as usize] = true;
            }
        }
        assert!(core.next_deadline().is_none_or(|d| d > now), "step {step}");
    }
}

#[test]
fn a_desktop_that_has_no_monitor_yet() {
    // GNOME says -1 while it starts and while every screen is off.
    let mut core = Core::new(Settings { bars: vec![bar("b", Side::Left)], ..Settings::default() });
    let hello: Event = serde_json::from_str(r#"{"type":"hello","monitors":[],"primary":-1,"windows":[],"focus":null}"#).unwrap();
    core.handle(hello, 0);
    core.handle(Event::Shortcut { name: "bar:b".into() }, 10);
    let out = core.handle(Event::Monitors { monitors: vec![ONE], primary: 0 }, 20);
    assert!(out.iter().any(|a| matches!(a, Action::Configure { bars, .. } if bars.len() == 1)));
}
