//! KDE Plasma 6. KWin runs scripts, so a script inside it (kde/main.qml) carries out the actions and tells what happens. It is
//! loaded from here each time KWin starts, and KWin forgets it when it ends: nothing is written in KDE's settings.
use crate::{Shared, refused};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::future::poll_fn;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Poll, Waker};
use std::time::{Duration, SystemTime};
use window_shelf::core::{Action, PlacedBar};
use window_shelf::settings::{ItemKind, MAX_TEXT, Settings};
use zbus::blocking::{Connection, fdo::DBusProxy};
use zbus::message::Header;
use zbus::names::BusName;

pub const KWIN: &str = "org.kde.KWin";
pub const PATH: &str = "/io/github/MaxTheMiracle/WindowShelf/Desktop";
const SCRIPT: &str = "window-shelf";
const EFFECT: &str = "window-shelf-motion";
/// Qt gives up on a call after 25 seconds, and an answer it no longer waits for would be lost.
const ANSWER_WITHIN: Duration = Duration::from_secs(15);

type Failure = Box<dyn std::error::Error>;

#[derive(Default)]
struct Inside {
    actions: Vec<Value>,
    waiting: Option<Waker>,
    /// Which question is being waited for: an older one gets an empty answer.
    question: u64,
    overdue: bool,
}

/// All that is only for KDE.
#[derive(Default)]
pub struct Kde {
    pub mailbox: Mailbox,
    pub surfaces: crate::kde_surface::Surfaces,
    items: Mutex<Items>,
}

/// What is in the bars, and how the folders with the apps were when it was looked up.
#[derive(Default)]
struct Items {
    wanted: Vec<(ItemKind, String)>,
    folders: Vec<Option<SystemTime>>,
}

/// What the script has to do, until it asks. The second part says whether our motion can be used.
#[derive(Default)]
pub struct Mailbox(Mutex<Inside>, AtomicBool);

impl Mailbox {
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn push(&self, actions: &[Action]) {
        if actions.is_empty() {
            return;
        }
        let waker = {
            let mut inside = self.lock();
            let still = !self.1.load(Ordering::Relaxed);
            for action in actions {
                let mut value = serde_json::to_value(action).unwrap_or_default();
                if still && let Some(ms) = value.get_mut("animation_ms") {
                    *ms = 0.into();
                }
                inside.actions.push(value);
            }
            inside.waiting.take()
        };
        waker.into_iter().for_each(Waker::wake);
    }
    /// Something that is not decided by the rules, for the script.
    pub fn say(&self, value: Value) {
        let waker = {
            let mut inside = self.lock();
            inside.actions.push(value);
            inside.waiting.take()
        };
        waker.into_iter().for_each(Waker::wake);
    }
    /// A new script starts from the beginning.
    pub fn clear(&self) {
        self.lock().actions.clear();
    }
    fn answer_now(&self) {
        let waker = {
            let mut inside = self.lock();
            inside.overdue = inside.waiting.is_some();
            inside.waiting.take()
        };
        waker.into_iter().for_each(Waker::wake);
    }
    async fn next(&self) -> Vec<Value> {
        let mine = {
            let mut inside = self.lock();
            inside.question += 1;
            inside.overdue = false;
            let old = inside.waiting.take();
            let mine = inside.question;
            drop(inside);
            old.into_iter().for_each(Waker::wake);
            mine
        };
        poll_fn(|context| {
            let mut inside = self.lock();
            if inside.question != mine {
                return Poll::Ready(Vec::new());
            }
            if !inside.actions.is_empty() || inside.overdue {
                inside.overdue = false;
                return Poll::Ready(std::mem::take(&mut inside.actions));
            }
            inside.waiting = Some(context.waker().clone());
            Poll::Pending
        })
        .await
    }
}

pub struct Desktop(pub Arc<Shared>);

/// On its own path, because its answer can take seconds and must not hold up the rest.
#[zbus::interface(name = "io.github.MaxTheMiracle.WindowShelf.Desktop1")]
impl Desktop {
    async fn next(&self, #[zbus(header)] header: Header<'_>) -> zbus::fdo::Result<String> {
        let kde = self.kde(&header)?;
        serde_json::to_string(&kde.mailbox.next().await).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    /// Opens something that is in a Shelf Bar, and nothing else.
    async fn open(&self, kind: &str, target: &str, action: &str, #[zbus(header)] header: Header<'_>) -> zbus::fdo::Result<()> {
        self.kde(&header)?;
        let kind = if kind == "app" { ItemKind::App } else { ItemKind::File };
        let known = self.0.lock().core.settings().bars.iter().flat_map(|b| &b.items).any(|i| i.kind == kind && i.target == target);
        if !known || action.len() > MAX_TEXT {
            return Err(refused("It is not in a Shelf Bar."));
        }
        let mut arguments = vec!["open".to_string(), kind_name(kind).into(), target.into()];
        if !action.is_empty() {
            arguments.push(action.into());
        }
        std::thread::spawn(move || {
            let result = helper(&arguments).and_then(|mut c| Ok(c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?.wait_with_output()?));
            let problem = match result {
                Ok(out) if out.status.success() => return,
                Ok(out) => String::from_utf8_lossy(&out.stderr).trim().chars().take(300).collect(),
                Err(e) => e.to_string(),
            };
            if let Ok(bus) = Connection::session() {
                crate::notify(&bus, &format!("It could not be opened: {problem}"));
            }
        });
        Ok(())
    }

    async fn settings(&self, #[zbus(header)] header: Header<'_>) -> zbus::fdo::Result<()> {
        self.kde(&header)?;
        std::thread::spawn(|| {
            if let Err(e) = crate::open_settings() {
                eprintln!("window-shelf: {e}");
            }
        });
        Ok(())
    }

    /// Goes through the same door as the settings window, which checks and saves.
    async fn remove_item(&self, bar: &str, index: &str, #[zbus(header)] header: Header<'_>, #[zbus(connection)] bus: &zbus::Connection) -> zbus::fdo::Result<()> {
        self.kde(&header)?;
        // As text, because what kind of number a script sends is up to it.
        let Ok(index) = index.parse::<usize>() else { return Ok(()) };
        let mut settings: Settings = self.0.lock().core.settings().clone();
        let Some(items) = settings.bars.iter_mut().find(|b| b.id == bar).map(|b| &mut b.items).filter(|i| index < i.len()) else { return Ok(()) };
        items.remove(index);
        let text = serde_json::to_string(&settings).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        bus.call_method(Some(crate::NAME), crate::PATH, Some("io.github.MaxTheMiracle.WindowShelf1"), "SetSettings", &(text,)).await?;
        Ok(())
    }

    async fn keep(&self, rooms: &str, #[zbus(header)] header: Header<'_>) -> zbus::fdo::Result<()> {
        self.kde(&header)?;
        crate::kde_surface::keep(&self.0, crate::kde_surface::rooms(rooms).map_err(zbus::fdo::Error::InvalidArgs)?);
        Ok(())
    }

    async fn listen(&self, on: bool, #[zbus(header)] header: Header<'_>) -> zbus::fdo::Result<()> {
        self.kde(&header)?;
        crate::kde_surface::listen(&self.0, on);
        Ok(())
    }
}

impl Desktop {
    fn kde(&self, header: &Header<'_>) -> zbus::fdo::Result<&Kde> {
        self.0.kde.as_ref().filter(|_| self.0.is_desktop(header)).ok_or_else(|| refused("Only the desktop can ask."))
    }
}

fn kind_name(kind: ItemKind) -> &'static str {
    if kind == ItemKind::App { "app" } else { "file" }
}

fn helper(arguments: &[String]) -> Result<Command, Failure> {
    let mut command = Command::new("gjs");
    command.arg("-m").arg(script()?.with_file_name("apps.js")).args(arguments);
    Ok(command)
}

/// Where the desktop looks for apps.
fn app_folders() -> Vec<PathBuf> {
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let home = set("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(Path::new(&set("HOME")?).join(".local/share")));
    let shared = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    home.into_iter().chain(shared.split(':').map(PathBuf::from)).map(|d| d.join("applications")).collect()
}

/// Tells the script the names and icons of what is in the bars: when that changes, and when a bar comes out after an app was
/// installed or removed. The folders are only looked at then.
pub fn describe_items(shared: &Arc<Shared>, actions: &[Action]) {
    let Some(kde) = &shared.kde else { return };
    let bars: Option<&Vec<PlacedBar>> = actions.iter().find_map(|a| if let Action::Configure { bars, .. } = a { Some(bars) } else { None });
    if bars.is_none() && !actions.iter().any(|a| matches!(a, Action::ShowBar { .. })) {
        return;
    }
    let folders: Vec<Option<SystemTime>> = app_folders().iter().map(|f| f.metadata().and_then(|m| m.modified()).ok()).collect();
    let wanted = {
        let mut items = kde.items.lock().unwrap_or_else(|e| e.into_inner());
        let wanted = match bars {
            Some(bars) => {
                let all: BTreeMap<String, (ItemKind, String)> = bars
                    .iter()
                    .flat_map(|b| &b.bar.items)
                    .filter(|i| matches!(i.kind, ItemKind::App | ItemKind::File))
                    .map(|i| (format!("{}:{}", kind_name(i.kind), i.target), (i.kind, i.target.clone())))
                    .collect();
                all.into_values().collect()
            }
            None => items.wanted.clone(),
        };
        // A script that starts again has forgotten them, so new settings always tell them.
        if wanted.is_empty() || bars.is_none() && items.folders == folders {
            return;
        }
        *items = Items { wanted: wanted.clone(), folders };
        wanted
    };
    let shared = shared.clone();
    std::thread::spawn(move || {
        let look = || -> Result<Value, Failure> {
            let question = serde_json::to_vec(&wanted.iter().map(|(k, t)| (kind_name(*k), t)).collect::<Vec<_>>())?;
            let mut child = helper(&["look".into()])?.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
            child.stdin.take().ok_or("no input")?.write_all(&question)?;
            let found: Vec<Value> = serde_json::from_slice(&child.wait_with_output()?.stdout)?;
            Ok(wanted.iter().zip(found).map(|((k, t), v)| (format!("{}:{t}", kind_name(*k)), v)).collect::<serde_json::Map<_, _>>().into())
        };
        match look() {
            Ok(items) => {
                if let Some(kde) = &shared.kde {
                    kde.mailbox.say(json!({ "type": "found", "items": items }));
                }
            }
            Err(e) => eprintln!("window-shelf: the apps of the bars could not be looked up: {e}"),
        }
    });
}

fn script() -> Result<PathBuf, Failure> {
    let program = std::env::current_exe()?;
    let share = program.parent().and_then(|bin| bin.parent()).ok_or("no folder")?.join("share");
    Some(share.join("window-shelf/kde/main.qml")).filter(|f| f.is_file()).ok_or_else(|| "The part for KDE is missing. Install Window Shelf again.".into())
}

/// Whether the person turned animations off in KDE's settings.
fn animations_off() -> bool {
    let Some(config) = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config"))) else {
        return false;
    };
    let text = std::fs::read_to_string(config.join("kdeglobals")).unwrap_or_default();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[KDE]";
        } else if inside && let Some(value) = line.strip_prefix("AnimationDurationFactor=") {
            return value.trim().parse::<f64>() == Ok(0.0);
        }
    }
    false
}

fn load(bus: &Connection, mailbox: &Mailbox) -> Result<(), Failure> {
    let file = script()?;
    let scripting = |method: &str, arguments: &[&str]| match arguments {
        [one] => bus.call_method(Some(KWIN), "/Scripting", Some("org.kde.kwin.Scripting"), method, &(one,)),
        more => bus.call_method(Some(KWIN), "/Scripting", Some("org.kde.kwin.Scripting"), method, &(more[0], more[1])),
    };
    // One from before, if this program ended and started again.
    scripting("unloadScript", &[SCRIPT])?;
    // Without it the windows still hide, with KDE's own animation.
    // It answers no when it was there already.
    let effects = |method: &str| {
        let answer = bus.call_method(Some(KWIN), "/Effects", Some("org.kde.kwin.Effects"), method, &(EFFECT,));
        answer.is_ok_and(|r| r.body().deserialize::<bool>().unwrap_or(false))
    };
    let loaded = effects("loadEffect") || effects("isEffectLoaded");
    if !loaded {
        eprintln!("window-shelf: KWin could not load the motion.");
    }
    mailbox.1.store(loaded && !animations_off(), Ordering::Relaxed);
    let id: i32 = scripting("loadDeclarativeScript", &[file.to_str().ok_or("strange folder")?, SCRIPT])?.body().deserialize()?;
    if id < 0 {
        return Err("KWin did not accept the script.".into());
    }
    let object = format!("/Scripting/Script{id}");
    bus.call_method(Some(KWIN), object.as_str(), Some("org.kde.kwin.Script"), "run", &())?;
    Ok(())
}

/// Loads the script now and each time KWin starts again, and keeps its questions from waiting too long.
pub fn keep_loaded(bus: &Connection, shared: &Arc<Shared>) {
    let Some(Kde { mailbox, .. }) = &shared.kde else { return };
    let answers = shared.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(ANSWER_WITHIN);
            if let Some(kde) = &answers.kde {
                kde.mailbox.answer_now();
            }
        }
    });
    let watch = || -> Result<(), Failure> {
        let proxy = DBusProxy::new(bus)?;
        let changes = proxy.receive_name_owner_changed_with_args(&[(0, KWIN)])?;
        if proxy.name_has_owner(BusName::try_from(KWIN)?)? {
            load(bus, mailbox)?;
        }
        for change in changes {
            if change.args()?.new_owner().is_some() {
                // The name appears a moment before the rest of it is there.
                for wait in [300, 1_000, 3_000] {
                    std::thread::sleep(Duration::from_millis(wait));
                    match load(bus, mailbox) {
                        Ok(()) => break,
                        Err(e) => eprintln!("window-shelf: {e}"),
                    }
                }
            }
        }
        Ok(())
    };
    if let Err(e) = watch() {
        eprintln!("window-shelf: {e}");
    }
}
