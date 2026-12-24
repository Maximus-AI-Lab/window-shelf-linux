use window_shelf::core::*;
use window_shelf::settings::*;

fn rule(app: &str, side: Side) -> Rule {
    Rule { id: app.into(), app: app.into(), side, ..Rule::default() }
}
fn window(id: u64, app: &str) -> Window {
    Window { id, app: format!("{app}.desktop"), title: format!("{app} title"), ..Window::default() }
}
const ONE: Monitor = Monitor { x: 0, y: 0, width: 1920, height: 1080 };
const TWO: Monitor = Monitor { x: 1920, y: 0, width: 1920, height: 1080 };

fn start(rules: Vec<Rule>, windows: Vec<Window>, change: impl FnOnce(&mut Settings)) -> Core {
    let mut settings = Settings { rules, ..Settings::default() };
    change(&mut settings);
    let mut core = Core::new(settings);
    core.handle(Event::Hello { monitors: vec![ONE], primary: 0, windows, focus: None }, 0);
    core
}
fn edge(side: Side) -> Event {
    Event::Edge { monitor: 0, side, fullscreen: false }
}
fn left(side: Side) -> Event {
    Event::EdgeLeft { monitor: 0, side }
}
fn focus(id: u64) -> Event {
    Event::Focus { id: Some(id) }
}
fn shows(actions: &[Action]) -> Vec<u64> {
    actions.iter().filter_map(|a| if let Action::Show { id, .. } = a { Some(*id) } else { None }).collect()
}
fn hides(actions: &[Action]) -> Vec<u64> {
    actions.iter().filter_map(|a| if let Action::Hide { id, .. } = a { Some(*id) } else { None }).collect()
}
fn hidden(id: u64, app: &str) -> Window {
    Window { minimized: true, ..window(id, app) }
}

#[test]
fn hides_after_the_time_without_focus_and_not_before() {
    let mut core = start(vec![rule("chat", Side::Left)], vec![window(1, "chat"), window(2, "other")], |_| {});
    core.handle(focus(1), 1_000);
    assert_eq!(core.next_deadline(), None, "a window in use never hides, and nothing wakes up");
    core.handle(focus(2), 50_000);
    assert_eq!(core.next_deadline(), Some(60_000));
    assert!(core.tick(59_999).is_empty());
    assert_eq!(hides(&core.tick(60_000)), [1]);
    assert_eq!(core.next_deadline(), None, "nothing runs once it is hidden");
}

#[test]
fn paused_rule_never_hides() {
    let mut core = start(vec![Rule { paused: true, ..rule("chat", Side::Left) }], vec![window(1, "chat")], |_| {});
    assert_eq!(core.next_deadline(), None);
    assert!(core.tick(u64::MAX).is_empty());
}

#[test]
fn edge_brings_it_after_the_hold() {
    let mut core = start(vec![rule("chat", Side::Left)], vec![hidden(1, "chat")], |_| {});
    assert_eq!(core.handle(edge(Side::Left), 100), [Action::Light { monitor: 0, side: Side::Left, ms: 300 }]);
    assert!(core.tick(399).is_empty());
    let out = core.tick(400);
    assert_eq!(out[0], Action::LightOff);
    assert!(matches!(out[1], Action::Show { id: 1, activate: true, .. }));
}

#[test]
fn leaving_early_cancels() {
    let mut core = start(vec![rule("chat", Side::Left)], vec![hidden(1, "chat")], |_| {});
    core.handle(edge(Side::Left), 100);
    assert_eq!(core.handle(left(Side::Left), 200), [Action::LightOff]);
    assert!(core.tick(10_000).is_empty());
    assert!(core.is_hidden(1));
}

#[test]
fn other_edges_do_nothing() {
    let mut core = start(vec![rule("chat", Side::Left)], vec![hidden(1, "chat")], |_| {});
    assert!(core.handle(edge(Side::Right), 0).is_empty());
    assert!(core.tick(10_000).is_empty());
}

#[test]
fn second_touch_raises_a_visible_window_without_hiding_it() {
    let mut core = start(vec![rule("chat", Side::Left)], vec![window(1, "chat"), window(2, "other")], |_| {});
    core.handle(focus(2), 0);
    core.handle(edge(Side::Left), 1_000);
    let out = core.tick(1_300);
    assert!(out.contains(&Action::Raise { id: 1 }));
    assert!(hides(&out).is_empty());
}

#[test]
fn one_touch_works_once_until_the_pointer_leaves() {
    let mut core = start(vec![rule("chat", Side::Left)], vec![hidden(1, "chat")], |_| {});
    core.handle(edge(Side::Left), 0);
    assert_eq!(shows(&core.tick(300)), [1]);
    core.handle(focus(2), 400);
    assert!(core.handle(edge(Side::Left), 500).is_empty(), "still the same touch");
    assert!(core.tick(5_000).is_empty());
    core.handle(left(Side::Left), 5_100);
    assert!(!core.handle(edge(Side::Left), 5_200).is_empty());
}

#[test]
fn window_does_not_hide_while_its_edge_is_held() {
    let mut core = start(vec![rule("chat", Side::Left)], vec![window(1, "chat")], |s| s.idle_seconds = 1);
    core.handle(edge(Side::Left), 900);
    assert!(hides(&core.tick(1_100)).is_empty());
    assert!(core.tick(1_200).contains(&Action::Raise { id: 1 }));
}

#[test]
fn fullscreen_blocks_the_edge() {
    let mut core = start(vec![rule("chat", Side::Left)], vec![hidden(1, "chat")], |_| {});
    assert!(core.handle(Event::Edge { monitor: 0, side: Side::Left, fullscreen: true }, 0).is_empty());
    assert!(core.tick(10_000).is_empty());
}

#[test]
fn click_and_off_do_not_answer_to_hover() {
    let mut core = start(
        vec![Rule { touch: Touch::Click, ..rule("a", Side::Left) }, Rule { touch: Touch::Off, ..rule("b", Side::Right) }],
        vec![hidden(1, "a"), hidden(2, "b")],
        |_| {},
    );
    for side in [Side::Left, Side::Right] {
        core.handle(edge(side), 0);
        assert!(core.tick(10_000).is_empty());
        core.handle(left(side), 10_000);
    }
    let click = |side| Event::EdgeClick { monitor: 0, side, fullscreen: false };
    assert_eq!(shows(&core.handle(click(Side::Left), 0)), [1]);
    assert!(core.handle(click(Side::Right), 0).is_empty());
}

#[test]
fn several_at_one_edge_offer_previews_and_a_pick_brings_one() {
    let rules = vec![rule("a", Side::Left), rule("b", Side::Left)];
    let mut core = start(rules, vec![hidden(1, "a"), hidden(2, "b")], |_| {});
    core.handle(edge(Side::Left), 0);
    assert!(core.tick(300).contains(&Action::Previews { monitor: 0, side: Side::Left, ids: vec![1, 2] }));
    assert_eq!(shows(&core.handle(Event::Pick { id: 2 }, 400)), [2]);
    assert!(core.handle(Event::Pick { id: 2 }, 400).is_empty(), "already out");
    assert!(core.handle(Event::Pick { id: 99 }, 400).is_empty());
}

#[test]
fn shortcut_hides_shows_and_raises() {
    let mut core = start(vec![Rule { shortcut: "<Alt>c".into(), ..rule("chat", Side::Left) }], vec![window(1, "chat"), window(2, "x")], |_| {});
    let key = || Event::Shortcut { name: "rule:chat".into() };
    core.handle(focus(1), 0);
    assert_eq!(hides(&core.handle(key(), 1)), [1]);
    assert_eq!(shows(&core.handle(key(), 2)), [1]);
    core.handle(focus(2), 3);
    assert_eq!(core.handle(key(), 4), [Action::Raise { id: 1 }]);
    assert!(core.handle(Event::Shortcut { name: "rule:nope".into() }, 5).is_empty());
}

#[test]
fn show_all_and_back() {
    let rules = vec![rule("a", Side::Left), rule("b", Side::Top)];
    let mut core = start(rules, vec![hidden(1, "a"), hidden(2, "b")], |_| {});
    let key = || Event::Shortcut { name: "all".into() };
    assert_eq!(shows(&core.handle(key(), 0)), [1, 2]);
    assert_eq!(hides(&core.handle(key(), 1)), [1, 2]);
}

#[test]
fn a_window_brought_by_the_desktop_counts_as_visible() {
    let mut core = start(vec![rule("chat", Side::Left)], vec![hidden(1, "chat")], |_| {});
    core.handle(Event::Restored { id: 1 }, 5_000);
    assert!(!core.is_hidden(1));
    assert_eq!(core.next_deadline(), Some(15_000));
}

#[test]
fn late_answers_from_the_desktop_settle() {
    let mut core = start(vec![rule("chat", Side::Left)], vec![window(1, "chat")], |s| s.idle_seconds = 1);
    core.tick(1_000);
    core.handle(edge(Side::Left), 1_050);
    core.tick(1_350);
    core.handle(Event::Minimized { id: 1 }, 1_360);
    core.handle(Event::Restored { id: 1 }, 1_370);
    assert!(!core.is_hidden(1));
}

#[test]
fn removing_a_rule_gives_the_window_back() {
    let mut core = start(vec![rule("chat", Side::Top)], vec![hidden(1, "chat")], |_| {});
    let out = core.apply_settings(Settings::default(), 0);
    assert!(out.iter().any(|a| matches!(a, Action::Show { id: 1, side: Side::Top, activate: false, .. })));
    assert_eq!(core.next_deadline(), None);
}

#[test]
fn hidden_window_with_a_new_title_can_still_come_back() {
    let by_title = Rule { app: String::new(), title: "chat".into(), id: "t".into(), ..Rule::default() };
    let mut core = start(vec![by_title], vec![hidden(1, "chat")], |_| {});
    core.handle(Event::Window { window: Window { id: 1, title: "renamed".into(), minimized: true, ..Window::default() } }, 0);
    core.handle(edge(Side::Left), 0);
    assert_eq!(shows(&core.tick(300)), [1]);
}

#[test]
fn shared_edge_uses_a_free_one_unless_allowed() {
    let both = [ONE, TWO];
    assert!(is_inner(&both, 0, Side::Right) && is_inner(&both, 1, Side::Left));
    assert!(!is_inner(&both, 0, Side::Left) && !is_inner(&both, 0, Side::Top));
    assert_eq!(side_for(&both, 0, &rule("a", Side::Right)), Side::Left);
    assert_eq!(side_for(&both, 1, &rule("a", Side::Right)), Side::Right);
    assert_eq!(side_for(&both, 0, &Rule { inner_edges: true, ..rule("a", Side::Right) }), Side::Right);
    let three = [ONE, TWO, Monitor { x: 3840, ..ONE }];
    assert_eq!(side_for(&three, 1, &rule("a", Side::Left)), Side::Bottom);
    let huge = [Monitor { x: i32::MAX, y: 0, width: i32::MAX, height: 1 }, ONE];
    is_inner(&huge, 0, Side::Right);
}

#[test]
fn starting_with_a_hidden_window_leaves_it_resting() {
    let mut core = Core::new(Settings { rules: vec![Rule { visible_pixels: 20, ..rule("a", Side::Right) }], ..Settings::default() });
    let out = core.handle(Event::Hello { monitors: vec![ONE], primary: 0, windows: vec![hidden(7, "a")], focus: None }, 0);
    assert!(out.contains(&Action::Rest { id: 7, side: Side::Right, visible_pixels: 20 }));
}

#[test]
fn matching() {
    let r = rule("Org.Gnome.Calculator", Side::Left);
    assert!(r.matches("org.gnome.Calculator.desktop", "", ""));
    assert!(r.matches("", "org.gnome.calculator", ""));
    assert!(!r.matches("org.gnome.Calculator2.desktop", "", ""));
    assert!(!Rule::default().matches("anything", "x", "y"), "an empty rule takes nothing");
}

/// Two hundred thousand random events: no panic, no window hidden without its Hide, no deadline left in the past.
#[test]
fn random_events_keep_the_promises() {
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let sides = [Side::Left, Side::Right, Side::Top, Side::Bottom];
    let touches = [Touch::Hover, Touch::Click, Touch::Off];
    let mut core = start(vec![], vec![], |_| {});
    let mut now = 0;
    for step in 0..200_000 {
        now += next(700);
        let id = next(8);
        let was: Vec<bool> = (0..8).map(|i| core.is_hidden(i)).collect();
        let side = sides[next(4) as usize];
        let monitor = next(3) as usize;
        let mut by_desktop = None;
        let out = match next(16) {
            0 if next(20) == 0 => {
                let rules = (0..next(5)).map(|i| Rule { touch: touches[next(3) as usize], inner_edges: next(2) == 0, idle_seconds: next(4) as u32, paused: next(6) == 0, ..rule(&format!("app{i}"), sides[next(4) as usize]) }).collect();
                core.apply_settings(Settings { rules, idle_seconds: 1 + next(5) as u32, hold_ms: next(500) as u32, previews: next(2) == 0, raise_on_edge: next(2) == 0, ..Settings::default() }, now)
            }
            1 => core.handle(Event::Monitors { monitors: [ONE, TWO][..next(3) as usize].to_vec(), primary: 0 }, now),
            2 | 3 => {
                by_desktop = Some(id);
                core.handle(Event::Window { window: Window { monitor, minimized: next(2) == 0, ..window(id, &format!("app{}", next(6))) } }, now)
            }
            4 => { by_desktop = Some(id); core.handle(Event::Closed { id }, now) }
            5 | 6 => core.handle(Event::Focus { id: (next(4) > 0).then_some(id) }, now),
            7 => { by_desktop = Some(id); core.handle(Event::Minimized { id }, now) }
            8 => { by_desktop = Some(id); core.handle(Event::Restored { id }, now) }
            9..=11 => core.handle(Event::Edge { monitor, side, fullscreen: next(9) == 0 }, now),
            12 => core.handle(Event::EdgeLeft { monitor, side }, now),
            13 => core.handle(Event::EdgeClick { monitor, side, fullscreen: false }, now),
            14 => core.handle(Event::Shortcut { name: if next(3) == 0 { "all".into() } else { format!("rule:app{}", next(6)) } }, now),
            _ => core.handle(Event::Pick { id }, now),
        };
        let mut all = out;
        all.extend(core.tick(now));
        for i in 0..8_u64 {
            if by_desktop != Some(i) && !was[i as usize] && core.is_hidden(i) {
                let rests = all.iter().any(|a| matches!(a, Action::Rest { id, .. } if *id == i));
                assert!(rests || hides(&all).contains(&i), "step {step}: window {i} hid without an action");
            }
            if by_desktop != Some(i) && was[i as usize] && !core.is_hidden(i) {
                assert!(shows(&all).contains(&i), "step {step}: window {i} was forgotten while hidden");
            }
        }
        assert!(core.next_deadline().is_none_or(|due| due > now), "step {step}: would wake up over and over");
    }
}
