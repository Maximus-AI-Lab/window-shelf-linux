//! What the person chose. Anything read from disk or sent by the settings window goes through `cleaned`.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_RULES: usize = 64;
pub const MAX_TEXT: usize = 200;
pub const MAX_BARS: usize = 16;
pub const MAX_ITEMS: usize = 200;
pub const MAX_JSON: usize = 256 * 1024;

pub const ACCENTS: [&str; 13] = [
    "Cyan", "Violet", "Magenta", "Lime", "Orange", "Red", "Gold", "Silver", "Ice", "Mint", "Lavender", "Peach", "Coral",
];

/// The same values as in the Windows app and in extension/motion.js.
pub fn accent_color(name: &str) -> [u8; 3] {
    let value: u32 = match name {
        "Violet" => 0x9D5CFF, "Magenta" => 0xFF3DAE, "Lime" => 0x7CFF4F, "Orange" => 0xFF8A1F, "Red" => 0xFF3B4E, "Gold" => 0xE8B84A,
        "Silver" => 0xDCE2E9, "Ice" => 0xB5DBFF, "Mint" => 0x61F0DA, "Lavender" => 0xC4AAFF, "Peach" => 0xFFA460, "Coral" => 0xFF7A70,
        _ => 0x00E5FF,
    };
    let [_, r, g, b] = value.to_be_bytes();
    [r, g, b]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// How a window answers to its edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Touch {
    #[default]
    Hover,
    Click,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    #[default]
    Smooth,
    Snappy,
    Bounce,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub id: String,
    pub name: String,
    /// Desktop id or window class, compared without case.
    pub app: String,
    /// Part of the window title; empty means any.
    pub title: String,
    pub side: Side,
    pub visible_pixels: u32,
    pub shortcut: String,
    pub touch: Touch,
    /// Zero means the general value, for these three.
    pub idle_seconds: u32,
    pub hold_ms: u32,
    pub animation_ms: u32,
    pub always_on_top: bool,
    /// Also use an edge that touches another monitor.
    pub inner_edges: bool,
    pub paused: bool,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            app: String::new(),
            title: String::new(),
            side: Side::Left,
            visible_pixels: 0,
            shortcut: String::new(),
            touch: Touch::Hover,
            idle_seconds: 0,
            hold_ms: 0,
            animation_ms: 0,
            always_on_top: false,
            inner_edges: false,
            paused: false,
        }
    }
}

/// Behind the icons of a bar and behind the settings, with the names of the Windows app.
pub const BACKGROUNDS: [&str; 7] = ["Plain", "Carbon fiber", "Brushed metal", "Side glow", "Horizon", "Aurora", "Spotlight"];

/// How the light of a moving window looks, in the order of the Windows app.
pub const GLOW_STYLES: [&str; 10] = ["Around", "Ripple", "Border", "Scan", "Sparks", "Dots", "Soft", "Comet", "Neon", "Aurora"];

pub const LOOKS: [&str; 13] = [
    "System", "Black and gold", "Carbon gold", "Midnight blue", "Neon violet", "Deep emerald", "Red alert", "Glacier", "Carbon silver", "Carbon red", "Violet aurora", "Ember",
    "Studio mint",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    #[default]
    App,
    /// A file, a folder or a web page, opened with its usual app.
    File,
    Separator,
    Spacer,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub kind: ItemKind,
    pub name: String,
    /// Desktop id of an app, or the path or address of a file. Never a command.
    pub target: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Labels {
    #[default]
    None,
    Below,
    Beside,
}

/// A Shelf Bar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub id: String,
    pub name: String,
    pub side: Side,
    /// 0 is the main monitor; then 1, 2... in the order of the desktop.
    pub monitor: u32,
    pub items: Vec<Item>,
    pub shortcut: String,
    pub touch: Touch,
    pub auto_hide: bool,
    /// Keeps windows from covering it, or being covered. Only for a bar that stays.
    pub reserve: bool,
    /// Zero means the general value, for these two.
    pub hold_ms: u32,
    pub animation_ms: u32,
    pub hide_ms: u32,
    pub icon_size: u32,
    pub tracks: u32,
    pub spacing: u32,
    pub margin: u32,
    pub radius: u32,
    pub opacity: u32,
    pub labels: Labels,
    pub three_d: bool,
    pub gold: bool,
    pub background: String,
}

impl Default for Bar {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            side: Side::Bottom,
            monitor: 0,
            items: Vec::new(),
            shortcut: String::new(),
            touch: Touch::Hover,
            auto_hide: true,
            reserve: false,
            hold_ms: 0,
            animation_ms: 0,
            hide_ms: 1200,
            icon_size: 40,
            tracks: 1,
            spacing: 8,
            margin: 8,
            radius: 12,
            opacity: 94,
            labels: Labels::None,
            three_d: false,
            gold: false,
            background: "Plain".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub idle_seconds: u32,
    pub hold_ms: u32,
    pub animation_ms: u32,
    pub motion: Motion,
    pub accent: String,
    pub glow: bool,
    pub glow_style: String,
    /// Colors of the settings window; "System" follows the desktop.
    pub look: String,
    /// "Auto" is the one that comes with the look.
    pub look_background: String,
    pub edge_light: bool,
    pub raise_on_edge: bool,
    pub slide_minimize: bool,
    pub previews: bool,
    pub show_all_shortcut: String,
    pub rules: Vec<Rule>,
    pub bars: Vec<Bar>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            idle_seconds: 10,
            hold_ms: 300,
            animation_ms: 220,
            motion: Motion::Smooth,
            accent: "Cyan".into(),
            glow_style: GLOW_STYLES[0].into(),
            look: LOOKS[0].into(),
            look_background: "Auto".into(),
            glow: true,
            edge_light: true,
            raise_on_edge: true,
            slide_minimize: false,
            previews: true,
            show_all_shortcut: String::new(),
            rules: Vec::new(),
            bars: Vec::new(),
        }
    }
}

fn text(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).take(MAX_TEXT).collect::<String>().trim().to_string()
}

/// One of a list of names, whatever its case, or the first one.
pub fn one_of(names: &[&str], value: &str) -> String {
    names.iter().find(|n| n.eq_ignore_ascii_case(value)).or(names.first()).unwrap_or(&"").to_string()
}

fn unique_id(value: &str, prefix: &str, ids: &mut HashSet<String>) -> String {
    let mut id: String = value.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(64).collect();
    let mut next = 1;
    while id.is_empty() || ids.contains(&id) {
        id = format!("{prefix}-{next}");
        next += 1;
    }
    ids.insert(id.clone());
    id
}

impl Item {
    fn cleaned(mut self) -> Option<Self> {
        self.name = text(&self.name);
        // A path can be longer than a name.
        self.target = self.target.chars().filter(|c| !c.is_control()).take(4_096).collect::<String>().trim().to_string();
        let good = match self.kind {
            ItemKind::App => !self.target.is_empty() && !self.target.contains('/') && self.target.len() <= MAX_TEXT,
            ItemKind::File => ["/", "file:///", "https://", "http://"].iter().any(|start| self.target.starts_with(start)),
            ItemKind::Separator | ItemKind::Spacer => {
                self.target.clear();
                true
            }
        };
        good.then_some(self)
    }
}

/// Accepts `<Control><Alt>w`. A plain key is refused: grabbing it would take it away from every app.
pub fn shortcut(value: &str) -> Option<String> {
    let mut rest = value.trim();
    let mut found: Vec<&str> = Vec::new();
    while let Some(tail) = rest.strip_prefix('<') {
        let (name, after) = tail.split_once('>')?;
        let name = match name.to_ascii_lowercase().as_str() {
            "control" | "ctrl" | "primary" => "Control",
            "alt" | "mod1" => "Alt",
            "shift" => "Shift",
            "super" | "mod4" => "Super",
            _ => return None,
        };
        if !found.contains(&name) {
            found.push(name);
        }
        rest = after;
    }
    let function_key = rest.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n));
    let strong = found.iter().any(|m| *m != "Shift");
    if rest.is_empty() || rest.len() > 32 || !rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || !(strong || function_key) {
        return None;
    }
    found.sort_unstable();
    Some(found.iter().map(|m| format!("<{m}>")).collect::<String>() + rest)
}

impl Settings {
    pub fn parse(json: &str) -> Result<Self, String> {
        if json.len() > MAX_JSON {
            return Err("The settings are too large.".into());
        }
        // A list would be read as "every value left out" and wipe the rules.
        if !json.trim_start().starts_with('{') {
            return Err("The settings could not be read: they are not an object.".into());
        }
        serde_json::from_str::<Self>(json).map(Self::cleaned).map_err(|e| format!("The settings could not be read: {e}"))
    }

    /// Every value inside its limits, every id and shortcut used once.
    pub fn cleaned(mut self) -> Self {
        self.idle_seconds = self.idle_seconds.clamp(1, 86_400);
        self.hold_ms = self.hold_ms.min(10_000);
        self.animation_ms = self.animation_ms.min(2_000);
        self.accent = one_of(&ACCENTS, &self.accent);
        self.glow_style = one_of(&GLOW_STYLES, &self.glow_style);
        self.look = one_of(&LOOKS, &self.look);
        self.look_background = if BACKGROUNDS.contains(&self.look_background.as_str()) { self.look_background } else { "Auto".into() };
        self.show_all_shortcut = shortcut(&self.show_all_shortcut).unwrap_or_default();
        let mut keys = HashSet::from([self.show_all_shortcut.to_ascii_lowercase()]);
        let mut ids = HashSet::new();
        self.rules.truncate(MAX_RULES);
        for rule in &mut self.rules {
            rule.app = text(&rule.app);
            rule.title = text(&rule.title);
            rule.name = text(&rule.name);
            if rule.name.is_empty() {
                rule.name = if rule.app.is_empty() { rule.title.clone() } else { rule.app.clone() };
            }
            rule.id = unique_id(&rule.id, "rule", &mut ids);
            rule.visible_pixels = rule.visible_pixels.min(400);
            rule.idle_seconds = rule.idle_seconds.min(86_400);
            rule.hold_ms = rule.hold_ms.min(10_000);
            rule.animation_ms = rule.animation_ms.min(2_000);
            rule.shortcut = shortcut(&rule.shortcut).unwrap_or_default();
            if !rule.shortcut.is_empty() && !keys.insert(rule.shortcut.to_ascii_lowercase()) {
                rule.shortcut.clear();
            }
        }
        // A rule that names nothing would take every window.
        self.rules.retain(|r| !r.app.is_empty() || !r.title.is_empty());
        let mut ids = HashSet::new();
        self.bars.truncate(MAX_BARS);
        for bar in &mut self.bars {
            bar.id = unique_id(&bar.id, "bar", &mut ids);
            bar.name = text(&bar.name);
            if bar.name.is_empty() {
                bar.name = "Shelf Bar".into();
            }
            bar.shortcut = shortcut(&bar.shortcut).unwrap_or_default();
            if !bar.shortcut.is_empty() && !keys.insert(bar.shortcut.to_ascii_lowercase()) {
                bar.shortcut.clear();
            }
            bar.monitor = bar.monitor.min(16);
            bar.hold_ms = bar.hold_ms.min(10_000);
            bar.animation_ms = bar.animation_ms.min(2_000);
            bar.hide_ms = bar.hide_ms.min(60_000);
            bar.icon_size = bar.icon_size.clamp(16, 96);
            bar.tracks = bar.tracks.clamp(1, 4);
            bar.spacing = bar.spacing.min(40);
            bar.margin = bar.margin.min(100);
            bar.radius = bar.radius.min(40);
            bar.opacity = bar.opacity.clamp(20, 100);
            bar.background = one_of(&BACKGROUNDS, &bar.background);
            bar.reserve &= !bar.auto_hide;
            bar.items = std::mem::take(&mut bar.items).into_iter().filter_map(Item::cleaned).take(MAX_ITEMS).collect();
        }
        self
    }
}

impl Rule {
    pub fn matches(&self, app: &str, class: &str, title: &str) -> bool {
        let plain = |s: &str| s.to_lowercase().trim_end_matches(".desktop").to_string();
        let wanted = plain(&self.app);
        if self.app.is_empty() && self.title.is_empty() {
            return false;
        }
        (wanted.is_empty() || wanted == plain(app) || wanted == plain(class))
            && (self.title.is_empty() || title.to_lowercase().contains(&self.title.to_lowercase()))
    }
}
