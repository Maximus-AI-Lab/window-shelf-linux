//! Which window hides, when, and what brings it back. No clock and no desktop here: time comes in as
//! milliseconds and everything that has to happen goes out as actions, so every case can be tested.
use crate::settings::{Bar, Motion, Rule, Settings, Side, Touch};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_WINDOWS: usize = 2_000;
/// A light shorter than this would only be a flicker.
const LIGHT_MIN_MS: u64 = 80;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Window {
    pub id: u64,
    pub app: String,
    pub class: String,
    pub title: String,
    pub monitor: usize,
    pub minimized: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// The desktop starts, or starts over: everything known before is forgotten.
    Hello {
        monitors: Vec<Monitor>,
        #[serde(default)]
        primary: i32,
        windows: Vec<Window>,
        focus: Option<u64>,
    },
    Monitors {
        monitors: Vec<Monitor>,
        #[serde(default)]
        primary: i32,
    },
    /// New, or with a new title, app or monitor.
    Window { window: Window },
    Closed { id: u64 },
    Focus { id: Option<u64> },
    Minimized { id: u64 },
    Restored { id: u64 },
    Edge { monitor: usize, side: Side, fullscreen: bool },
    EdgeLeft { monitor: usize, side: Side },
    EdgeClick { monitor: usize, side: Side, fullscreen: bool },
    /// The peeking strip of a hidden window, or its preview, was clicked.
    Pick { id: u64 },
    Shortcut { name: String },
    /// The pointer is over a Shelf Bar, or left it.
    BarEnter { id: String },
    BarLeave { id: String },
    /// Something of it was opened, or Esc.
    BarDone { id: String },
    /// Shortcuts the desktop refused because something else uses them.
    Taken { keys: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Configure { edges: Vec<EdgeWatch>, shortcuts: Vec<ShortcutKey>, motion: Motion, animation_ms: u32, accent: String, glow: bool, glow_style: String, slide_minimize: bool, bars: Vec<PlacedBar> },
    Hide { id: u64, side: Side, animation_ms: u32, visible_pixels: u32 },
    Show { id: u64, side: Side, animation_ms: u32, activate: bool, above: bool },
    /// Already hidden when the desktop started, or its rule changed: put the strip in place, without motion.
    Rest { id: u64, side: Side, visible_pixels: u32 },
    Raise { id: u64 },
    Light { monitor: usize, side: Side, ms: u64 },
    LightOff,
    Previews { monitor: usize, side: Side, ids: Vec<u64> },
    ShowBar { id: String, animation_ms: u32, keyboard: bool },
    HideBar { id: String, animation_ms: u32 },
}

/// A bar and the monitor it really is on.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlacedBar {
    pub on: usize,
    #[serde(flatten)]
    pub bar: Bar,
}

#[derive(Default)]
struct BarState {
    shown: bool,
    over: bool,
    /// Opened with the keyboard: it waits for a choice, not for the pointer.
    keyboard: bool,
    hide_at: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EdgeWatch {
    pub monitor: usize,
    pub side: Side,
    pub click: bool,
    /// Between two monitors, where the pointer must be able to go through.
    pub inner: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShortcutKey {
    pub name: String,
    pub keys: String,
}

struct Managed {
    rule: usize,
    hidden: bool,
    last_active: u64,
}

struct Touching {
    monitor: usize,
    side: Side,
    /// None once used: the pointer has to leave the edge and come back.
    due: Option<u64>,
    /// The same, for the Shelf Bars of this edge.
    bars_due: Option<u64>,
}

#[derive(Default)]
pub struct Core {
    settings: Settings,
    monitors: Vec<Monitor>,
    primary: i32,
    bars: BTreeMap<String, BarState>,
    windows: BTreeMap<u64, Window>,
    managed: BTreeMap<u64, Managed>,
    focus: Option<u64>,
    touching: Option<Touching>,
    /// Brought out by "show all", to send back with the same shortcut.
    shown_together: Vec<u64>,
    taken: Vec<String>,
    /// Where the desktop has no way to show previews or bars: each touch brings the latest window instead.
    windows_only: bool,
}

/// Whether another monitor continues past this side.
pub fn is_inner(monitors: &[Monitor], index: usize, side: Side) -> bool {
    let Some(m) = monitors.get(index) else { return false };
    let overlap = |a: i32, al: i32, b: i32, bl: i32| {
        i64::from(a) < i64::from(b) + i64::from(bl) && i64::from(b) < i64::from(a) + i64::from(al)
    };
    let end = |start: i32, length: i32| i64::from(start) + i64::from(length);
    monitors.iter().enumerate().any(|(i, o)| {
        i != index
            && match side {
                Side::Left => end(o.x, o.width) == i64::from(m.x) && overlap(m.y, m.height, o.y, o.height),
                Side::Right => end(m.x, m.width) == i64::from(o.x) && overlap(m.y, m.height, o.y, o.height),
                Side::Top => end(o.y, o.height) == i64::from(m.y) && overlap(m.x, m.width, o.x, o.width),
                Side::Bottom => end(m.y, m.height) == i64::from(o.y) && overlap(m.x, m.width, o.x, o.width),
            }
    })
}

/// The side a window really uses: an edge shared with another monitor is swapped for a free one.
pub fn side_for(monitors: &[Monitor], index: usize, rule: &Rule) -> Side {
    let wanted = rule.side;
    if rule.inner_edges || !is_inner(monitors, index, wanted) {
        return wanted;
    }
    let order = match wanted {
        Side::Left => [Side::Right, Side::Bottom, Side::Top],
        Side::Right => [Side::Left, Side::Bottom, Side::Top],
        Side::Top => [Side::Bottom, Side::Left, Side::Right],
        Side::Bottom => [Side::Top, Side::Left, Side::Right],
    };
    order.into_iter().find(|s| !is_inner(monitors, index, *s)).unwrap_or(wanted)
}

impl Core {
    pub fn new(settings: Settings) -> Self {
        Self { settings: settings.cleaned(), ..Self::default() }
    }

    pub fn windows_only(mut self) -> Self {
        self.windows_only = true;
        self
    }

    /// What a person calls a rule: its name, its app or its id.
    pub fn toggle(&mut self, wanted: &str, now: u64) -> Option<Vec<Action>> {
        let wanted = wanted.trim().to_lowercase();
        if wanted == "all" {
            return Some(self.shortcut("all", now));
        }
        let same = |s: &str| s.to_lowercase() == wanted;
        let id = self.settings.rules.iter().find(|r| same(&r.name) || same(&r.id) || same(r.app.trim_end_matches(".desktop")));
        let name = match id {
            Some(rule) => format!("rule:{}", rule.id),
            None => format!("bar:{}", self.bars_here().find(|b| same(&b.name) || same(&b.id))?.id),
        };
        Some(self.shortcut(&name, now))
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn windows(&self) -> impl Iterator<Item = &Window> {
        self.windows.values()
    }

    pub fn taken(&self) -> &[String] {
        &self.taken
    }

    pub fn is_hidden(&self, id: u64) -> bool {
        self.managed.get(&id).is_some_and(|m| m.hidden)
    }

    fn rule_for(&self, window: &Window) -> Option<usize> {
        self.settings.rules.iter().position(|r| r.matches(&window.app, &window.class, &window.title))
    }

    fn side(&self, id: u64) -> Option<Side> {
        let (window, managed) = (self.windows.get(&id)?, self.managed.get(&id)?);
        Some(side_for(&self.monitors, window.monitor, &self.settings.rules[managed.rule]))
    }

    fn animation(&self, rule: &Rule) -> u32 {
        if rule.animation_ms > 0 { rule.animation_ms } else { self.settings.animation_ms }
    }

    fn idle_ms(&self, rule: &Rule) -> u64 {
        u64::from(if rule.idle_seconds > 0 { rule.idle_seconds } else { self.settings.idle_seconds }) * 1000
    }

    fn bars_here(&self) -> impl Iterator<Item = &Bar> {
        self.settings.bars.iter().filter(|_| !self.windows_only && !self.monitors.is_empty())
    }

    fn bar(&self, id: &str) -> Option<&Bar> {
        self.bars_here().find(|b| b.id == id)
    }

    /// The monitor it asks for, or the main one while that is not connected.
    fn bar_monitor(&self, bar: &Bar) -> usize {
        (bar.monitor as usize).checked_sub(1).filter(|m| *m < self.monitors.len()).unwrap_or((self.primary.max(0) as usize).min(self.monitors.len().saturating_sub(1)))
    }

    fn bars_at(&self, monitor: usize, side: Side, touch: Touch) -> Vec<String> {
        self.bars_here().filter(|b| b.auto_hide && b.touch == touch && b.side == side && self.bar_monitor(b) == monitor).map(|b| b.id.clone()).collect()
    }

    fn show_bar(&mut self, id: &str, keyboard: bool) -> Option<Action> {
        let animation_ms = self.bar(id).map(|b| if b.animation_ms > 0 { b.animation_ms } else { self.settings.animation_ms })?;
        let state = self.bars.entry(id.into()).or_default();
        state.shown = true;
        state.keyboard = keyboard;
        state.hide_at = None;
        Some(Action::ShowBar { id: id.into(), animation_ms, keyboard })
    }

    fn hide_bar(&mut self, id: &str) -> Option<Action> {
        let (auto_hide, own) = self.bar(id).map(|b| (b.auto_hide, b.animation_ms))?;
        let state = self.bars.get_mut(id)?;
        state.keyboard = false;
        state.hide_at = None;
        if !auto_hide || !state.shown {
            return None;
        }
        state.shown = false;
        Some(Action::HideBar { id: id.into(), animation_ms: if own > 0 { own } else { self.settings.animation_ms } })
    }

    /// Unless something still holds it, it leaves after its time.
    fn let_go_of_bar(&mut self, id: &str, now: u64) {
        let Some(wait) = self.bar(id).filter(|b| b.auto_hide).map(|b| u64::from(b.hide_ms)) else { return };
        if let Some(state) = self.bars.get_mut(id).filter(|s| s.shown && !s.over && !s.keyboard) {
            state.hide_at = Some(now + wait);
        }
    }

    /// After a new desktop or new settings: the ones that stay, and the ones that were out.
    fn place_bars(&mut self) -> Vec<Action> {
        let known: Vec<(String, bool)> = self.bars_here().map(|b| (b.id.clone(), !b.auto_hide)).collect();
        self.bars.retain(|id, _| known.iter().any(|(k, _)| k == id));
        let out: Vec<String> = known.into_iter().filter(|(id, stays)| *stays || self.bars.get(id).is_some_and(|s| s.shown)).map(|(id, _)| id).collect();
        out.into_iter()
            .filter_map(|id| {
                let hide_at = self.bars.get(&id).and_then(|s| s.hide_at);
                let action = self.show_bar(&id, false);
                if let Some(state) = self.bars.get_mut(&id) {
                    state.hide_at = hide_at;
                }
                action
            })
            .collect()
    }

    fn configure(&self) -> Action {
        let mut edges: Vec<EdgeWatch> = Vec::new();
        for monitor in 0..self.monitors.len() {
            for rule in self.settings.rules.iter().filter(|r| r.touch != Touch::Off) {
                let side = side_for(&self.monitors, monitor, rule);
                let watch = EdgeWatch { monitor, side, click: rule.touch == Touch::Click, inner: is_inner(&self.monitors, monitor, side) };
                if !edges.contains(&watch) {
                    edges.push(watch);
                }
            }
        }
        for bar in self.bars_here().filter(|b| b.auto_hide && b.touch != Touch::Off) {
            let monitor = self.bar_monitor(bar);
            let watch = EdgeWatch { monitor, side: bar.side, click: bar.touch == Touch::Click, inner: is_inner(&self.monitors, monitor, bar.side) };
            if !edges.contains(&watch) {
                edges.push(watch);
            }
        }
        let mut shortcuts: Vec<ShortcutKey> = self
            .settings
            .rules
            .iter()
            .filter(|r| !r.shortcut.is_empty())
            .map(|r| ShortcutKey { name: format!("rule:{}", r.id), keys: r.shortcut.clone() })
            .collect();
        if !self.settings.show_all_shortcut.is_empty() {
            shortcuts.push(ShortcutKey { name: "all".into(), keys: self.settings.show_all_shortcut.clone() });
        }
        let with_keys = self.bars_here().filter(|b| !b.shortcut.is_empty());
        shortcuts.extend(with_keys.map(|b| ShortcutKey { name: format!("bar:{}", b.id), keys: b.shortcut.clone() }));
        Action::Configure {
            bars: self.bars_here().map(|b| PlacedBar { on: self.bar_monitor(b), bar: b.clone() }).collect(),
            edges,
            shortcuts,
            motion: self.settings.motion,
            animation_ms: self.settings.animation_ms,
            accent: self.settings.accent.clone(),
            glow_style: self.settings.glow_style.clone(),
            glow: self.settings.glow,
            slide_minimize: self.settings.slide_minimize,
        }
    }

    fn show(&mut self, id: u64, activate: bool, now: u64) -> Option<Action> {
        let side = self.side(id)?;
        let managed = self.managed.get_mut(&id)?;
        managed.hidden = false;
        managed.last_active = now;
        let rule = &self.settings.rules[managed.rule];
        let (above, animation_ms) = (rule.always_on_top, self.animation(rule));
        Some(Action::Show { id, side, animation_ms, activate, above })
    }

    fn hide(&mut self, id: u64) -> Option<Action> {
        let side = self.side(id)?;
        let managed = self.managed.get_mut(&id)?;
        managed.hidden = true;
        let rule = &self.settings.rules[managed.rule];
        let (visible_pixels, animation_ms) = (rule.visible_pixels, self.animation(rule));
        Some(Action::Hide { id, side, animation_ms, visible_pixels })
    }

    fn rest(&self, id: u64) -> Option<Action> {
        let managed = self.managed.get(&id).filter(|m| m.hidden)?;
        Some(Action::Rest { id, side: self.side(id)?, visible_pixels: self.settings.rules[managed.rule].visible_pixels })
    }

    pub fn apply_settings(&mut self, settings: Settings, now: u64) -> Vec<Action> {
        // Worked out with the old rules: a window that no longer has one must not stay hidden.
        let before: Vec<(u64, bool, Option<Side>, u32)> = self
            .managed
            .iter()
            .map(|(id, m)| (*id, m.hidden, self.side(*id), self.animation(&self.settings.rules[m.rule])))
            .collect();
        let old_bars = std::mem::replace(&mut self.settings, settings.cleaned()).bars;
        self.taken.clear();
        self.touching = None;
        let old = std::mem::take(&mut self.managed);
        let matched: Vec<(u64, usize, bool)> =
            self.windows.values().filter_map(|w| self.rule_for(w).map(|r| (w.id, r, w.minimized))).collect();
        for (id, rule, minimized) in matched {
            let (hidden, last_active) = old.get(&id).map_or((minimized, now), |m| (m.hidden, m.last_active));
            self.managed.insert(id, Managed { rule, hidden, last_active });
        }
        let mut actions = vec![self.configure(), Action::LightOff];
        for (id, hidden, side, animation_ms) in before {
            if hidden && !self.managed.contains_key(&id) && let Some(side) = side {
                actions.push(Action::Show { id, side, animation_ms, activate: false, above: false });
            }
        }
        actions.extend(self.managed.keys().filter_map(|id| self.rest(*id)));
        // A bar that was just changed comes out for a moment, to see the change.
        let changed: Vec<String> = self.bars_here().filter(|b| b.auto_hide && !old_bars.contains(b)).map(|b| b.id.clone()).collect();
        for id in changed {
            let state = self.bars.entry(id).or_default();
            state.shown = true;
            // The desktop makes it again, and says so if the pointer is over the new one.
            state.over = false;
            state.hide_at = Some(now + 2_500);
        }
        actions.extend(self.place_bars());
        actions
    }

    /// The windows an edge answers for: the hidden ones, or else the visible ones without the focus.
    fn at_edge(&self, monitor: usize, side: Side, touch: Touch) -> (Vec<u64>, bool) {
        let here = |hidden: bool| -> Vec<u64> {
            self.managed
                .iter()
                .filter(|(id, m)| {
                    m.hidden == hidden
                        && self.settings.rules[m.rule].touch == touch
                        && self.windows.get(id).is_some_and(|w| w.monitor == monitor)
                        && self.side(**id) == Some(side)
                        && (hidden || self.focus != Some(**id))
                })
                .map(|(id, _)| *id)
                .collect()
        };
        let hidden = here(true);
        if !hidden.is_empty() {
            return (hidden, true);
        }
        (if self.settings.raise_on_edge { here(false) } else { Vec::new() }, false)
    }

    fn latest(&self, ids: &[u64]) -> Option<u64> {
        ids.iter().copied().max_by_key(|id| self.managed.get(id).map(|m| m.last_active))
    }

    fn answer_edge(&mut self, monitor: usize, side: Side, touch: Touch, now: u64) -> Vec<Action> {
        let (ids, hidden) = self.at_edge(monitor, side, touch);
        if hidden && ids.len() > 1 && self.settings.previews && !self.windows_only {
            return vec![Action::Previews { monitor, side, ids }];
        }
        let Some(id) = self.latest(&ids) else { return Vec::new() };
        if hidden { self.show(id, true, now).into_iter().collect() } else { self.raise(id, now) }
    }

    fn raise(&mut self, id: u64, now: u64) -> Vec<Action> {
        if let Some(m) = self.managed.get_mut(&id) {
            m.last_active = now;
        }
        vec![Action::Raise { id }]
    }

    fn set_window(&mut self, mut window: Window, now: u64) -> Vec<Action> {
        if self.windows.len() >= MAX_WINDOWS && !self.windows.contains_key(&window.id) {
            return Vec::new();
        }
        for text in [&mut window.app, &mut window.class, &mut window.title] {
            if text.chars().count() > 1_000 {
                *text = text.chars().take(1_000).collect();
            }
        }
        let id = window.id;
        let rule = self.rule_for(&window);
        let minimized = window.minimized;
        self.windows.insert(id, window);
        match (rule, self.managed.get_mut(&id)) {
            (Some(rule), Some(managed)) => managed.rule = rule,
            (Some(rule), None) => {
                self.managed.insert(id, Managed { rule, hidden: minimized, last_active: now });
            }
            // A title that no longer matches only frees a visible window; a hidden one keeps its rule until it is back.
            (None, Some(managed)) if !managed.hidden => {
                self.managed.remove(&id);
            }
            (None, _) => {}
        }
        Vec::new()
    }

    fn forget_edge_outside(&mut self) {
        if self.touching.as_ref().is_some_and(|t| t.monitor >= self.monitors.len()) {
            self.touching = None;
        }
    }

    pub fn handle(&mut self, event: Event, now: u64) -> Vec<Action> {
        match event {
            Event::Hello { monitors, primary, windows, focus } => {
                self.monitors = monitors;
                self.primary = primary;
                self.bars.clear();
                self.windows.clear();
                self.managed.clear();
                self.shown_together.clear();
                self.touching = None;
                self.focus = focus;
                for window in windows {
                    self.set_window(window, now);
                }
                let mut actions = vec![self.configure(), Action::LightOff];
                actions.extend(self.managed.keys().filter_map(|id| self.rest(*id)));
                actions.extend(self.place_bars());
                actions
            }
            Event::Monitors { monitors, primary } => {
                self.monitors = monitors;
                self.primary = primary;
                self.forget_edge_outside();
                let mut actions = vec![self.configure()];
                actions.extend(self.managed.keys().filter_map(|id| self.rest(*id)));
                actions.extend(self.place_bars());
                actions
            }
            Event::Window { window } => self.set_window(window, now),
            Event::Closed { id } => {
                self.windows.remove(&id);
                self.managed.remove(&id);
                self.shown_together.retain(|w| *w != id);
                if self.focus == Some(id) {
                    self.focus = None;
                }
                Vec::new()
            }
            Event::Focus { id } => {
                // Time without the focus counts from the moment it is lost.
                for window in [self.focus, id].into_iter().flatten() {
                    if let Some(m) = self.managed.get_mut(&window) {
                        m.last_active = now;
                    }
                }
                self.focus = id;
                Vec::new()
            }
            Event::Minimized { id } => {
                let was_hidden = self.is_hidden(id);
                self.set_minimized(id, true, now);
                // Minimized by the person: it still leaves its strip at the edge.
                if was_hidden { Vec::new() } else { self.rest(id).into_iter().collect() }
            }
            Event::Restored { id } => {
                self.set_minimized(id, false, now);
                Vec::new()
            }
            Event::Edge { monitor, side, fullscreen } => {
                if fullscreen {
                    self.touching = None;
                    return Vec::new();
                }
                let bars = self.bars_at(monitor, side, Touch::Hover);
                for id in &bars {
                    if let Some(state) = self.bars.get_mut(id) {
                        state.hide_at = None;
                    }
                }
                if self.touching.as_ref().is_some_and(|t| t.monitor == monitor && t.side == side) {
                    return Vec::new();
                }
                let (ids, _) = self.at_edge(monitor, side, Touch::Hover);
                let hold = ids
                    .iter()
                    .filter_map(|id| self.managed.get(id))
                    .map(|m| &self.settings.rules[m.rule])
                    .map(|r| u64::from(if r.hold_ms > 0 { r.hold_ms } else { self.settings.hold_ms }))
                    .min();
                let bars_hold = bars
                    .iter()
                    .filter(|id| !self.bars.get(*id).is_some_and(|s| s.shown))
                    .filter_map(|id| self.bar(id))
                    .map(|b| u64::from(if b.hold_ms > 0 { b.hold_ms } else { self.settings.hold_ms }))
                    .min();
                // Nothing to bring now, and nothing that hides meanwhile comes out by itself.
                self.touching = Some(Touching { monitor, side, due: hold.map(|h| now + h), bars_due: bars_hold.map(|h| now + h) });
                let Some(hold) = hold.into_iter().chain(bars_hold).max() else { return Vec::new() };
                let mut actions = Vec::new();
                if self.settings.edge_light && hold >= LIGHT_MIN_MS {
                    actions.push(Action::Light { monitor, side, ms: hold });
                }
                actions.extend(self.tick(now));
                actions
            }
            Event::EdgeLeft { monitor, side } => {
                for id in self.bars_at(monitor, side, Touch::Hover) {
                    self.let_go_of_bar(&id, now);
                }
                match &self.touching {
                    Some(t) if t.monitor == monitor && t.side == side => {
                        let waiting = t.due.is_some() || t.bars_due.is_some();
                        self.touching = None;
                        if waiting { vec![Action::LightOff] } else { Vec::new() }
                    }
                    _ => Vec::new(),
                }
            }
            Event::EdgeClick { monitor, side, fullscreen } => {
                if fullscreen {
                    return Vec::new();
                }
                let mut actions = self.answer_edge(monitor, side, Touch::Click, now);
                for id in self.bars_at(monitor, side, Touch::Click) {
                    if self.bars.get(&id).is_some_and(|s| s.shown) {
                        actions.extend(self.hide_bar(&id));
                    } else {
                        actions.extend(self.show_bar(&id, false));
                        // The pointer is still at the edge; if it never gets to the bar, the bar leaves.
                        self.let_go_of_bar(&id, now + 1_500);
                    }
                }
                actions
            }
            Event::BarEnter { id } => {
                if let Some(state) = self.bars.get_mut(&id).filter(|s| s.shown) {
                    state.over = true;
                    state.hide_at = None;
                }
                Vec::new()
            }
            Event::BarLeave { id } => {
                if let Some(state) = self.bars.get_mut(&id) {
                    state.over = false;
                }
                self.let_go_of_bar(&id, now);
                Vec::new()
            }
            Event::BarDone { id } => self.hide_bar(&id).into_iter().collect(),
            Event::Pick { id } => {
                if self.is_hidden(id) { self.show(id, true, now).into_iter().collect() } else { Vec::new() }
            }
            Event::Shortcut { name } => self.shortcut(&name, now),
            Event::Taken { mut keys } => {
                keys.truncate(crate::settings::MAX_RULES + 1);
                self.taken = keys;
                Vec::new()
            }
        }
    }

    fn set_minimized(&mut self, id: u64, minimized: bool, now: u64) {
        if let Some(w) = self.windows.get_mut(&id) {
            w.minimized = minimized;
        }
        if let Some(m) = self.managed.get_mut(&id) {
            if m.hidden && !minimized {
                m.last_active = now;
            }
            m.hidden = minimized;
        }
    }

    fn shortcut(&mut self, name: &str, now: u64) -> Vec<Action> {
        if name == "all" {
            let hidden: Vec<u64> = self.managed.iter().filter(|(_, m)| m.hidden).map(|(id, _)| *id).collect();
            if !hidden.is_empty() {
                self.shown_together = hidden.clone();
                return hidden.into_iter().filter_map(|id| self.show(id, false, now)).collect();
            }
            let back = std::mem::take(&mut self.shown_together);
            return back.into_iter().filter(|id| !self.is_hidden(*id)).collect::<Vec<_>>().into_iter().filter_map(|id| self.hide(id)).collect();
        }
        if let Some(id) = name.strip_prefix("bar:") {
            let leaving = self.bar(id).is_some_and(|b| b.auto_hide) && self.bars.get(id).is_some_and(|s| s.shown);
            return if leaving { self.hide_bar(id) } else { self.show_bar(id, true) }.into_iter().collect();
        }
        let Some(rule) = name.strip_prefix("rule:").and_then(|id| self.settings.rules.iter().position(|r| r.id == id)) else {
            return Vec::new();
        };
        let of = |hidden: bool| -> Vec<u64> {
            self.managed.iter().filter(|(_, m)| m.rule == rule && m.hidden == hidden).map(|(id, _)| *id).collect()
        };
        let (hidden, visible) = (of(true), of(false));
        if let Some(id) = self.focus.filter(|id| visible.contains(id)) {
            return self.hide(id).into_iter().collect();
        }
        if let Some(id) = self.latest(&hidden) {
            return self.show(id, true, now).into_iter().collect();
        }
        match self.latest(&visible) {
            // Without the focus it may be covered: bring it forward instead of hiding it.
            Some(id) if self.settings.raise_on_edge => self.raise(id, now),
            Some(id) => self.hide(id).into_iter().collect(),
            None => Vec::new(),
        }
    }

    /// When something is due by itself, if ever. Nothing runs before that.
    pub fn next_deadline(&self) -> Option<u64> {
        let edge = self.touching.iter().flat_map(|t| [t.due, t.bars_due]).flatten();
        let bars = self.bars.values().filter_map(|s| s.hide_at);
        self.managed.keys().filter_map(|id| self.idle_deadline(*id)).chain(edge).chain(bars).min()
    }

    fn idle_deadline(&self, id: u64) -> Option<u64> {
        let m = self.managed.get(&id)?;
        let rule = &self.settings.rules[m.rule];
        if m.hidden || rule.paused || self.focus == Some(id) {
            return None;
        }
        // While the edge is being held for this window it stays.
        if let (Some(t), Some(w)) = (&self.touching, self.windows.get(&id))
            && t.due.is_some()
            && t.monitor == w.monitor
            && Some(t.side) == self.side(id)
        {
            return None;
        }
        Some(m.last_active.saturating_add(self.idle_ms(rule)))
    }

    pub fn tick(&mut self, now: u64) -> Vec<Action> {
        let mut actions = Vec::new();
        if let Some(t) = &mut self.touching
            && t.due.is_some_and(|due| due <= now)
        {
            t.due = None;
            let (monitor, side) = (t.monitor, t.side);
            actions.push(Action::LightOff);
            actions.extend(self.answer_edge(monitor, side, Touch::Hover, now));
        }
        if let Some(t) = &mut self.touching
            && t.bars_due.is_some_and(|due| due <= now)
        {
            t.bars_due = None;
            let (monitor, side) = (t.monitor, t.side);
            if t.due.is_none() {
                actions.push(Action::LightOff);
            }
            for id in self.bars_at(monitor, side, Touch::Hover) {
                if !self.bars.get(&id).is_some_and(|s| s.shown) {
                    actions.extend(self.show_bar(&id, false));
                }
            }
        }
        let leaving: Vec<String> = self.bars.iter().filter(|(_, s)| s.hide_at.is_some_and(|due| due <= now)).map(|(id, _)| id.clone()).collect();
        actions.extend(leaving.into_iter().filter_map(|id| self.hide_bar(&id)));
        let idle: Vec<u64> =
            self.managed.keys().copied().filter(|id| self.idle_deadline(*id).is_some_and(|due| due <= now)).collect();
        actions.extend(idle.into_iter().filter_map(|id| self.hide(id)));
        actions
    }
}
