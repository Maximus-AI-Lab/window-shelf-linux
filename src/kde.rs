//! KDE Plasma 6. KWin runs scripts, so a script inside it (kde/main.qml) carries out the actions and tells what happens. It is
//! loaded from here each time KWin starts, and KWin forgets it when it ends: nothing is written in KDE's settings.
use crate::{Shared, refused};
use std::future::poll_fn;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Poll, Waker};
use std::time::Duration;
use window_shelf::core::Action;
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
    actions: Vec<Action>,
    waiting: Option<Waker>,
    /// Which question is being waited for: an older one gets an empty answer.
    question: u64,
    overdue: bool,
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
            inside.actions.extend_from_slice(actions);
            if !self.1.load(Ordering::Relaxed) {
                for action in &mut inside.actions {
                    if let Action::Hide { animation_ms, .. } | Action::Show { animation_ms, .. } = action {
                        *animation_ms = 0;
                    }
                }
            }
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
    async fn next(&self) -> Vec<Action> {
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
        let mailbox = self.0.kde.as_ref().filter(|_| self.0.is_desktop(&header)).ok_or_else(|| refused("Only the desktop can ask."))?;
        serde_json::to_string(&mailbox.next().await).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }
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
    let Some(mailbox) = &shared.kde else { return };
    let answers = shared.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(ANSWER_WITHIN);
            if let Some(mailbox) = &answers.kde {
                mailbox.answer_now();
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
