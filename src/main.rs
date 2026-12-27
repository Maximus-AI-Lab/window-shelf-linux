//! `window-shelf daemon` is started by the desktop when the extension calls it; the rest is for people.
mod cosmic;
mod kde;
mod kde_surface;

use std::process::ExitCode;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use window_shelf::core::{Action, Core, Event};
use window_shelf::settings::{MAX_JSON, Settings};
use window_shelf::store::Store;
use zbus::fdo::RequestNameFlags;
use zbus::blocking::{Connection, MessageIterator, connection, fdo::DBusProxy};
use zbus::message::Header;
use zbus::names::{BusName, OwnedUniqueName};
use zbus::object_server::SignalEmitter;

const NAME: &str = "io.github.MaxTheMiracle.WindowShelf";
const PATH: &str = "/io/github/MaxTheMiracle/WindowShelf";
const UUID: &str = "window-shelf@maxthemiracle.github.io";
/// Enough for thousands of windows; anything bigger is a mistake or an attack.
const MAX_EVENT: usize = 4 * 1024 * 1024;

struct State {
    core: Core,
    shell: Option<OwnedUniqueName>,
    /// Linux Mint's desktop. Its extension is GNOME's, converted.
    cinnamon: bool,
    notice: Option<String>,
}

struct Shared {
    /// On COSMIC the actions go to a part of this same program; on GNOME, over the bus to the extension.
    cosmic: Option<cosmic::Outbox>,
    /// On KDE a script inside KWin comes to ask for them.
    kde: Option<kde::Kde>,
    state: Mutex<State>,
    changed: Condvar,
    start: Instant,
    store: Store,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn now(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

impl Shared {
    /// Who may report windows here: the desktop itself.
    fn desktop_names(&self) -> &'static [&'static str] {
        if self.kde.is_some() { &[kde::KWIN] } else { &["org.gnome.Shell", CINNAMON] }
    }
    fn is_desktop(&self, header: &Header<'_>) -> bool {
        header.sender().is_some_and(|s| self.lock().shell.as_ref().is_some_and(|shell| shell.as_str() == s.as_str()))
    }
}

const CINNAMON: &str = "org.Cinnamon";

struct Service(Arc<Shared>);

fn refused(text: &str) -> zbus::fdo::Error {
    zbus::fdo::Error::AccessDenied(text.into())
}

/// Actions go only to the desktop, never to everyone on the bus: they say which windows are open.
async fn send(shared: &Arc<Shared>, emitter: &SignalEmitter<'_>, shell: Option<OwnedUniqueName>, actions: &[Action]) -> zbus::fdo::Result<()> {
    if let Some(outbox) = &shared.cosmic {
        outbox.push(actions);
        return Ok(());
    }
    if let Some(kde) = &shared.kde {
        kde.mailbox.push(actions);
        kde::describe_items(shared, actions);
        return Ok(());
    }
    let Some(shell) = shell.filter(|_| !actions.is_empty()) else { return Ok(()) };
    let text = serde_json::to_string(actions).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
    let emitter = emitter.clone().set_destination(BusName::Unique(shell.into_inner()));
    Service::actions(&emitter, &text).await?;
    Ok(())
}

#[zbus::interface(name = "io.github.MaxTheMiracle.WindowShelf1")]
impl Service {
    /// Only the desktop itself may report events. `&mut self` keeps calls, and their answers, in order.
    async fn event(
        &mut self,
        json: &str,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        if json.len() > MAX_EVENT {
            return Err(zbus::fdo::Error::InvalidArgs("The event is too large.".into()));
        }
        let sender: OwnedUniqueName = header.sender().ok_or_else(|| refused("Unknown sender."))?.to_owned().into();
        let event: Event = serde_json::from_str(json).map_err(|e| zbus::fdo::Error::InvalidArgs(e.to_string()))?;
        if matches!(event, Event::Hello { .. }) {
            let bus = zbus::fdo::DBusProxy::new(connection).await?;
            let mut desktop = None;
            for name in self.0.desktop_names() {
                if bus.get_name_owner(BusName::try_from(*name).map_err(zbus::Error::from)?).await.is_ok_and(|owner| owner == sender) {
                    desktop = Some(*name);
                    break;
                }
            }
            let Some(desktop) = desktop else {
                return Err(refused("Only the desktop can report windows."));
            };
            {
                let mut state = self.0.lock();
                state.shell = Some(sender);
                state.cinnamon = desktop == CINNAMON;
            }
            if let Some(kde) = &self.0.kde {
                kde.mailbox.clear();
            }
        } else if !self.0.is_desktop(&header) {
            return Err(refused("Only the desktop can report windows."));
        }
        let (actions, shell) = {
            let mut state = self.0.lock();
            let now = self.0.now();
            (state.core.handle(event, now), state.shell.clone())
        };
        self.0.changed.notify_all();
        send(&self.0, &emitter, shell, &actions).await
    }

    /// Whatever is due by now. The timer calls it through the bus, so it shares the order of the events.
    async fn wake(
        &mut self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        if header.sender().map(|s| s.as_str()) != connection.unique_name().map(|s| s.as_str()) {
            return Err(refused("Internal."));
        }
        let (actions, shell) = {
            let mut state = self.0.lock();
            let now = self.0.now();
            (state.core.tick(now), state.shell.clone())
        };
        self.0.changed.notify_all();
        send(&self.0, &emitter, shell, &actions).await
    }

    fn get_settings(&self) -> zbus::fdo::Result<String> {
        serde_json::to_string(self.0.lock().core.settings()).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    /// Checks, saves and applies. Returns the settings as they ended up.
    async fn set_settings(&mut self, json: &str, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> zbus::fdo::Result<String> {
        if json.len() > MAX_JSON {
            return Err(zbus::fdo::Error::InvalidArgs("The settings are too large.".into()));
        }
        let settings = Settings::parse(json).map_err(zbus::fdo::Error::InvalidArgs)?;
        self.0.store.save(&settings).map_err(|e| zbus::fdo::Error::IOError(format!("The settings could not be saved: {e}")))?;
        let (actions, shell) = {
            let mut state = self.0.lock();
            state.notice = None;
            let now = self.0.now();
            (state.core.apply_settings(settings, now), state.shell.clone())
        };
        self.0.changed.notify_all();
        send(&self.0, &emitter, shell, &actions).await?;
        self.get_settings()
    }

    /// For `window-shelf toggle`, which any shortcut of the system can run. False when no rule has that name.
    async fn toggle(&mut self, name: &str, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> zbus::fdo::Result<bool> {
        let (actions, shell) = {
            let mut state = self.0.lock();
            let now = self.0.now();
            (state.core.toggle(name, now), state.shell.clone())
        };
        self.0.changed.notify_all();
        let found = actions.is_some();
        send(&self.0, &emitter, shell, &actions.unwrap_or_default()).await?;
        Ok(found)
    }

    /// Open windows, for "add an app" in the settings.
    fn list_windows(&self) -> zbus::fdo::Result<String> {
        let state = self.0.lock();
        let windows: Vec<_> = state.core.windows().collect();
        serde_json::to_string(&windows).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    /// Shortcuts that something else already uses.
    fn taken_shortcuts(&self) -> zbus::fdo::Result<String> {
        serde_json::to_string(self.0.lock().core.taken()).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    /// What went wrong while reading the settings, or nothing.
    #[zbus(property)]
    fn notice(&self) -> String {
        self.0.lock().notice.clone().unwrap_or_default()
    }

    /// "gnome", "cinnamon", "kde" or "cosmic": the settings window leaves out what the desktop cannot do.
    #[zbus(property)]
    fn desktop(&self) -> &str {
        if self.0.cosmic.is_some() { "cosmic" } else if self.0.kde.is_some() { "kde" } else if self.0.lock().cinnamon { "cinnamon" } else { "gnome" }
    }

    #[zbus(property)]
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    #[zbus(signal)]
    async fn actions(emitter: &SignalEmitter<'_>, json: &str) -> zbus::Result<()>;
}

fn daemon() -> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(Store::default_folder().ok_or("HOME is not set")?);
    let (settings, notice) = store.load();
    if let Some(notice) = &notice {
        eprintln!("window-shelf: {notice}");
    }
    let (on_cosmic, on_kde) = (on_cosmic(), on_kde());
    let (outbox, inbox) = if on_cosmic { cosmic::channel().map(|(o, i)| (Some(o), Some(i)))? } else { (None, None) };
    let core = if on_cosmic { Core::new(settings).windows_only() } else { Core::new(settings) };
    let shared = Arc::new(Shared {
        cosmic: outbox,
        kde: on_kde.then(kde::Kde::default),
        state: Mutex::new(State { core, shell: None, cinnamon: on("x-cinnamon"), notice }),
        changed: Condvar::new(),
        start: Instant::now(),
        store,
    });
    let connection = connection::Builder::session()?.serve_at(PATH, Service(shared.clone()))?.serve_at(kde::PATH, kde::Desktop(shared.clone()))?.build()?;
    // The login starts it, and so does the settings window: one is enough, and a second one must not wait in line.
    match connection.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into()) {
        Err(zbus::Error::NameTaken) => return Ok(()),
        other => other?,
    };

    if let Some(inbox) = inbox {
        let bus = connection.clone();
        std::thread::spawn(move || {
            for message in MessageIterator::from(bus) {
                if message.is_err() {
                    break;
                }
            }
            std::process::exit(0);
        });
        return cosmic::run(&shared, inbox);
    }

    if on_kde {
        let (bus, shared) = (connection.clone(), shared.clone());
        std::thread::spawn(move || kde::keep_loaded(&bus, &shared));
    }

    let timer = connection.clone();
    std::thread::spawn(move || {
        loop {
            let mut state = shared.lock();
            loop {
                let now = shared.now();
                match state.core.next_deadline() {
                    Some(due) if due <= now => break,
                    // No deadline: asleep until an event arrives.
                    None => state = shared.changed.wait(state).unwrap_or_else(|e| e.into_inner()),
                    Some(due) => {
                        state = shared.changed.wait_timeout(state, Duration::from_millis(due - now)).unwrap_or_else(|e| e.into_inner()).0;
                    }
                }
            }
            drop(state);
            if timer.call_method(Some(NAME), PATH, Some("io.github.MaxTheMiracle.WindowShelf1"), "Wake", &()).is_err() {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    });

    // Ends with the session: the bus closes and there is nothing left to serve.
    for message in MessageIterator::from(connection) {
        message?;
    }
    Ok(())
}

fn on(desktop: &str) -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|n| n.eq_ignore_ascii_case(desktop)))
}
fn on_cosmic() -> bool {
    on("cosmic")
}
fn on_kde() -> bool {
    on("kde")
}

/// The bus, with the program running. On COSMIC and KDE it is started from here, where the desktop's own variables are known:
/// started by the bus it might not know which desktop to talk to.
fn session() -> Result<Connection, Box<dyn std::error::Error>> {
    let bus = Connection::session()?;
    let ours = || DBusProxy::new(&bus)?.name_has_owner(BusName::try_from(NAME)?).map_err(zbus::Error::from);
    if (on_cosmic() || on_kde()) && !ours()? {
        let mut child = std::process::Command::new(std::env::current_exe()?).arg("daemon").stdin(std::process::Stdio::null()).spawn()?;
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(50));
            if ours()? {
                return Ok(bus);
            }
            if child.try_wait()?.is_some() {
                break;
            }
        }
        return Err("Window Shelf could not start.".into());
    }
    Ok(bus)
}

fn ask(method: &str) -> Result<String, Box<dyn std::error::Error>> {
    let bus = session()?;
    let reply = bus.call_method(Some(NAME), PATH, Some("io.github.MaxTheMiracle.WindowShelf1"), method, &())?;
    Ok(reply.body().deserialize::<String>()?)
}

fn toggle(name: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let name = name.ok_or("Say which app: window-shelf toggle NAME, or window-shelf toggle all")?;
    let reply = session()?.call_method(Some(NAME), PATH, Some("io.github.MaxTheMiracle.WindowShelf1"), "Toggle", &(&name,))?;
    if reply.body().deserialize::<bool>()? { Ok(()) } else { Err(format!("No app in the list is called {name}.").into()) }
}

fn notify(bus: &Connection, text: &str) {
    let hints = std::collections::HashMap::<&str, zbus::zvariant::Value>::new();
    let _ = bus.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.Notifications"),
        "Notify",
        &("Window Shelf", 0u32, "window-shelf", "Window Shelf", text, Vec::<&str>::new(), hints, 10_000i32),
    );
}

/// Cinnamon starts an extension as soon as it is in this list, and keeps the ones that are there.
fn enable_on_cinnamon() -> Result<(), Box<dyn std::error::Error>> {
    let gsettings = |arguments: &[&str]| -> Result<String, Box<dyn std::error::Error>> {
        let out = std::process::Command::new("gsettings").args(arguments).output()?;
        if out.status.success() { Ok(String::from_utf8(out.stdout)?) } else { Err("Cinnamon's list of extensions could not be changed.".into()) }
    };
    if let Some(list) = with_extension(&gsettings(&["get", "org.cinnamon", "enabled-extensions"])?, UUID) {
        gsettings(&["set", "org.cinnamon", "enabled-extensions", &list])?;
    }
    Ok(())
}

/// The list as gsettings writes it, with one more. None when it was there already.
fn with_extension(list: &str, id: &str) -> Option<String> {
    let inside = list.trim().trim_start_matches("@as").trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    if inside.contains(&format!("{id}'")) {
        return None;
    }
    Some(if inside.is_empty() { format!("['{id}']") } else { format!("[{inside}, '{id}']") })
}

/// The launcher icon: turns the extension on the first time and opens its settings.
fn open_settings() -> Result<(), Box<dyn std::error::Error>> {
    let bus = session()?;
    let shell = |method: &str, id: &str| {
        bus.call_method(Some("org.gnome.Shell"), "/org/gnome/Shell", Some("org.gnome.Shell.Extensions"), method, &(id,))
    };
    let has = |name: &'static str| DBusProxy::new(&bus)?.name_has_owner(BusName::try_from(name)?).map_err(zbus::Error::from);
    let cinnamon = has(CINNAMON)?;
    if cinnamon {
        enable_on_cinnamon()?;
    }
    if cinnamon || on_cosmic() || on_kde() || !has("org.gnome.Shell")? {
        // Everywhere but on GNOME: the same settings window, on its own.
        let file = std::env::current_exe()?
            .parent()
            .and_then(|bin| bin.parent())
            .map(|usr| usr.join("share/gnome-shell/extensions").join(UUID).join("window.js"))
            .filter(|f| f.is_file())
            .ok_or("The settings window is missing. Install Window Shelf again.")?;
        let status = std::process::Command::new("gjs").arg("-m").arg(file).status()?;
        return if status.success() { Ok(()) } else { Err("The settings window could not open.".into()) };
    }
    let known = shell("EnableExtension", UUID)?.body().deserialize::<bool>()?;
    if !known {
        let text = "Log out and back in once, then open Window Shelf again to finish installing it.";
        notify(&bus, text);
        return Err(text.into());
    }
    let none = std::collections::HashMap::<&str, zbus::zvariant::Value>::new();
    bus.call_method(Some("org.gnome.Shell"), "/org/gnome/Shell", Some("org.gnome.Shell.Extensions"), "OpenExtensionPrefs", &(UUID, "", none))?;
    Ok(())
}

fn main() -> ExitCode {
    let command = std::env::args().nth(1).unwrap_or_default();
    let result = match command.as_str() {
        "daemon" => daemon(),
        "settings" => open_settings(),
        "toggle" => toggle(std::env::args().nth(2)),
        "status" => ask("GetSettings").map(|s| println!("{s}")),
        "windows" => ask("ListWindows").map(|s| println!("{s}")),
        "--version" => {
            println!("window-shelf {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            eprintln!("Usage: window-shelf settings | toggle NAME | toggle all | status | windows | --version");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("window-shelf: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::with_extension;

    #[test]
    fn cinnamon_list() {
        assert_eq!(with_extension("@as []\n", "a@b").as_deref(), Some("['a@b']"));
        assert_eq!(with_extension("['x@y', 'z']\n", "a@b").as_deref(), Some("['x@y', 'z', 'a@b']"));
        assert_eq!(with_extension("['x@y', 'a@b']", "a@b"), None);
        assert_eq!(with_extension("nonsense", "a@b"), None);
    }
}
