//! Pop!_OS. COSMIC has no extensions, but it lets a program minimize and activate windows, and minimizes them towards a
//! rectangle that the program chooses. That rectangle is the window itself, just past its edge: so COSMIC slides it.
//! The edges are transparent surfaces one pixel deep, so nothing runs while the pointer is anywhere else.
use crate::Shared;
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::{self as cosmic_handle, ZcosmicToplevelHandleV1};
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1;
use cosmic_protocols::toplevel_management::v1::client::zcosmic_toplevel_manager_v1::ZcosmicToplevelManagerV1;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::sync::Mutex;
use wayland_client::globals::{GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer}, wl_callback::{self, WlCallback}, wl_compositor::WlCompositor, wl_output::{self, WlOutput},
    wl_pointer::{self, WlPointer}, wl_region::WlRegion, wl_registry::{self, WlRegistry}, wl_seat::{self, WlSeat},
    wl_shm::{self, WlShm}, wl_shm_pool::WlShmPool, wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self as ext_handle, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self as ext_list, ExtForeignToplevelListV1},
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1}, wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1::ZxdgOutputManagerV1, zxdg_output_v1::{self, ZxdgOutputV1}};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1}, zwlr_layer_surface_v1::{self as layer, Anchor, ZwlrLayerSurfaceV1},
};
use window_shelf::core::{Action, EdgeWatch, Event, Monitor, Window};
use window_shelf::settings::{Side, accent_color};

type Failure = Box<dyn std::error::Error>;

/// Actions decided while answering the bus, for the thread that talks to COSMIC.
pub struct Outbox {
    actions: Mutex<Vec<Action>>,
    bell: File,
}

pub struct Inbox(File);

pub fn channel() -> Result<(Outbox, Inbox), Failure> {
    let (read, write) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC | rustix::pipe::PipeFlags::NONBLOCK)?;
    Ok((Outbox { actions: Mutex::default(), bell: write.into() }, Inbox(read.into())))
}

impl Outbox {
    /// Also with nothing to do: a new setting can change when to wake up.
    pub fn push(&self, actions: &[Action]) {
        self.actions.lock().unwrap_or_else(|e| e.into_inner()).extend_from_slice(actions);
        // A full pipe already has a call waiting.
        let _ = (&self.bell).write(&[1]);
    }
    fn take(&self) -> Vec<Action> {
        std::mem::take(&mut *self.actions.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

struct Output {
    name: u32,
    proxy: WlOutput,
    xdg: Option<ZxdgOutputV1>,
    area: Monitor,
}

#[derive(Default)]
struct Toplevel {
    ext: Option<ExtForeignToplevelHandleV1>,
    cosmic: Option<ZcosmicToplevelHandleV1>,
    title: String,
    app: String,
    outputs: Vec<WlOutput>,
    /// Where it is on its monitor, while visible.
    place: Option<Monitor>,
    minimized: bool,
    active: bool,
    fullscreen: bool,
    ready: bool,
    sent: Option<Window>,
}

enum Use {
    Edge(EdgeWatch),
    Light { side: Side, ms: u64, start: u64, color: [u8; 3] },
}

struct Piece {
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    usage: Use,
    size: (u32, u32),
}

impl Drop for Piece {
    fn drop(&mut self) {
        self.layer.destroy();
        self.surface.destroy();
    }
}

struct Desktop {
    qh: QueueHandle<Self>,
    compositor: WlCompositor,
    shm: WlShm,
    shell: ZwlrLayerShellV1,
    info: ZcosmicToplevelInfoV1,
    manager: ZcosmicToplevelManagerV1,
    xdg_outputs: Option<ZxdgOutputManagerV1>,
    shapes: Option<WpCursorShapeManagerV1>,
    seat: WlSeat,
    pointer: Option<(WlPointer, Option<WpCursorShapeDeviceV1>)>,
    /// The surface under the pointer, and where along it.
    over: Option<(WlSurface, f64, f64)>,
    outputs: Vec<Output>,
    toplevels: BTreeMap<u64, Toplevel>,
    next: u64,
    pieces: HashMap<u32, Piece>,
    watches: Vec<EdgeWatch>,
    focus: Option<u64>,
    greeted: bool,
    outputs_changed: bool,
    now: u64,
    accent: String,
    pending: Vec<Event>,
    failed: Option<String>,
}

fn is_across(side: Side) -> bool {
    matches!(side, Side::Left | Side::Right)
}

/// Same size, just past the edge, in the coordinates of the surface that covers that edge.
/// `at` and `area` are the window on its monitor and the monitor.
pub fn beyond(side: Side, at: Monitor, area: Monitor) -> Monitor {
    // The strips on the right and the bottom begin one pixel before the end of the monitor.
    match side {
        Side::Left => Monitor { x: -at.width, ..at },
        Side::Right => Monitor { x: 1, ..at },
        Side::Top => Monitor { y: -at.height, ..at },
        Side::Bottom => Monitor { y: 1, ..at },
    }
    .kept(area)
}

trait Kept {
    fn kept(self, area: Monitor) -> Self;
}
impl Kept for Monitor {
    /// A place that makes no sense must not become a request that ends the connection.
    fn kept(self, area: Monitor) -> Self {
        Self { width: self.width.clamp(1, area.width.max(1) * 4), height: self.height.clamp(1, area.height.max(1) * 4), ..self }
    }
}

/// The light as pixels: strong at the edge and in the middle, nothing at the ends. Premultiplied, as Wayland wants it.
fn paint_light(side: Side, (w, h): (u32, u32), color: [u8; 3], strength: f64) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            let (along, deep) = if is_across(side) { (f64::from(y) / f64::from(h), f64::from(x) / f64::from(w)) } else { (f64::from(x) / f64::from(w), f64::from(y) / f64::from(h)) };
            let deep = if matches!(side, Side::Left | Side::Top) { deep } else { 1.0 - deep };
            let alpha = (std::f64::consts::PI * along).sin().max(0.0).sqrt() * (1.0 - deep).max(0.0).powi(2) * 0.9 * strength;
            let part = |c: u8| (f64::from(c) * alpha).round() as u8;
            pixels.extend_from_slice(&[part(color[2]), part(color[1]), part(color[0]), (255.0 * alpha).round() as u8]);
        }
    }
    pixels
}

impl Desktop {
    fn buffer(&self, (w, h): (u32, u32), pixels: &[u8]) -> Result<WlBuffer, Failure> {
        let memory: OwnedFd = rustix::fs::memfd_create("window-shelf", rustix::fs::MemfdFlags::CLOEXEC)?;
        let mut file = File::from(memory);
        file.write_all(pixels)?;
        let pool = self.shm.create_pool(file.as_fd(), i32::try_from(pixels.len())?, &self.qh, ());
        let buffer = pool.create_buffer(0, w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888, &self.qh, ());
        pool.destroy();
        Ok(buffer)
    }

    fn draw(&self, piece: &Piece) -> Result<(), Failure> {
        let (w, h) = piece.size;
        if w == 0 || h == 0 || w > 32_768 || h > 32_768 {
            return Ok(());
        }
        let pixels = match &piece.usage {
            Use::Edge(_) => vec![0; w as usize * h as usize * 4],
            Use::Light { side, ms, start, color } => {
                let part = (self.now.saturating_sub(*start) as f64 / (*ms).max(1) as f64).min(1.0);
                if part < 1.0 {
                    piece.surface.frame(&self.qh, piece.surface.id().protocol_id());
                }
                paint_light(*side, piece.size, *color, 1.0 - (1.0 - part) * (1.0 - part))
            }
        };
        let buffer = self.buffer(piece.size, &pixels)?;
        piece.surface.attach(Some(&buffer), 0, 0);
        piece.surface.damage_buffer(0, 0, w as i32, h as i32);
        piece.surface.commit();
        Ok(())
    }

    fn add_piece(&mut self, output: usize, usage: Use, size: (u32, u32), offset: i32) {
        let Some(output) = self.outputs.get(output) else { return };
        let surface = self.compositor.create_surface(&self.qh, ());
        let key = surface.id().protocol_id();
        let layer = self.shell.get_layer_surface(&surface, Some(&output.proxy), Layer::Overlay, "window-shelf".into(), &self.qh, key);
        let (side, light) = match &usage {
            Use::Edge(w) => (w.side, false),
            Use::Light { side, .. } => (*side, true),
        };
        let own = match side {
            Side::Left => Anchor::Left,
            Side::Right => Anchor::Right,
            Side::Top => Anchor::Top,
            Side::Bottom => Anchor::Bottom,
        };
        let along = if is_across(side) { [Anchor::Top, Anchor::Bottom] } else { [Anchor::Left, Anchor::Right] };
        // The light sits at a distance from one end; an edge goes from end to end.
        layer.set_anchor(if light { own | along[0] } else { own | along[0] | along[1] });
        layer.set_size(size.0, size.1);
        layer.set_exclusive_zone(-1);
        if light {
            if is_across(side) { layer.set_margin(offset, 0, 0, 0) } else { layer.set_margin(0, 0, 0, offset) }
            let nothing = self.compositor.create_region(&self.qh, ());
            surface.set_input_region(Some(&nothing));
            nothing.destroy();
        }
        surface.commit();
        self.pieces.insert(key, Piece { surface, layer, usage, size: (0, 0) });
    }

    fn set_edges(&mut self) {
        self.pieces.clear();
        self.over = None;
        for watch in self.watches.clone() {
            let deep = if watch.inner { 3 } else { 1 };
            let size = if is_across(watch.side) { (deep, 0) } else { (0, deep) };
            // One surface per side: hover and click can share it.
            let same = |p: &&mut Piece| matches!(&p.usage, Use::Edge(w) if w.monitor == watch.monitor && w.side == watch.side);
            if self.pieces.values_mut().find(same).is_none() {
                self.add_piece(watch.monitor, Use::Edge(watch), size, 0);
            }
        }
    }

    fn light(&mut self, monitor: usize, side: Side, ms: u64) {
        self.light_off();
        let Some(area) = self.outputs.get(monitor).map(|o| o.area) else { return };
        let (length, whole) = (280, if is_across(side) { area.height } else { area.width });
        let at = self.over.as_ref().map_or(f64::from(whole) / 2.0, |(_, x, y)| if is_across(side) { *y } else { *x });
        let offset = (at as i32 - length / 2).clamp(0, (whole - length).max(0));
        let size = if is_across(side) { (18, length as u32) } else { (length as u32, 18) };
        let usage = Use::Light { side, ms, start: self.now, color: accent_color(&self.accent) };
        self.add_piece(monitor, usage, size, offset);
    }

    fn light_off(&mut self) {
        self.pieces.retain(|_, p| matches!(p.usage, Use::Edge(_)));
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Configure { edges, accent, .. } => {
                self.accent = accent;
                // The same edges again would lose the pointer that is on one of them.
                if edges != self.watches || self.pieces.is_empty() {
                    self.watches = edges;
                    self.set_edges();
                }
            }
            Action::Hide { id, side, .. } => {
                let Some(window) = self.toplevels.get(&id) else { return };
                let Some(handle) = &window.cosmic else { return };
                let monitor = window.sent.as_ref().map_or(0, |w| w.monitor);
                let edge = self.pieces.values().find(|p| matches!(&p.usage, Use::Edge(w) if w.monitor == monitor && w.side == side));
                if let (Some(place), Some(edge), Some(output)) = (window.place, edge, self.outputs.get(monitor)) {
                    let to = beyond(side, place, output.area);
                    self.manager.set_rectangle(handle, &edge.surface, to.x, to.y, to.width, to.height);
                }
                self.manager.set_minimized(handle);
            }
            Action::Show { id, activate, .. } => {
                if let Some(handle) = self.toplevels.get(&id).and_then(|w| w.cosmic.as_ref()) {
                    self.manager.unset_minimized(handle);
                    if activate {
                        self.manager.activate(handle, &self.seat);
                    }
                }
            }
            Action::Raise { id } => {
                if let Some(handle) = self.toplevels.get(&id).and_then(|w| w.cosmic.as_ref()) {
                    self.manager.activate(handle, &self.seat);
                }
            }
            Action::Light { monitor, side, ms } => self.light(monitor, side, ms),
            Action::LightOff => self.light_off(),
            // The strip of a hidden window and the previews need the picture of the window, which is not done here.
            Action::Rest { .. } | Action::Previews { .. } | Action::ShowBar { .. } | Action::HideBar { .. } => {}
        }
    }

    fn monitors(&self) -> Vec<Monitor> {
        self.outputs.iter().map(|o| o.area).collect()
    }

    fn describe(&self, id: u64, w: &Toplevel) -> Window {
        // Minimized windows are on no monitor: the last one stays.
        let last = w.sent.as_ref().map_or(0, |s| s.monitor);
        let monitor = w.outputs.first().and_then(|o| self.outputs.iter().position(|x| x.proxy == *o)).unwrap_or(last);
        Window { id, app: w.app.clone(), class: String::new(), title: w.title.clone(), monitor, minimized: w.minimized }
    }

    /// What changed since the last time, as events. Everything of one moment is looked at together.
    fn news(&mut self) -> Vec<Event> {
        let mut events = std::mem::take(&mut self.pending);
        let known: Vec<(u64, Window)> = self.toplevels.iter().filter(|(_, w)| w.ready).map(|(id, w)| (*id, self.describe(*id, w))).collect();
        let focus = self.toplevels.iter().find(|(_, w)| w.ready && w.active && !w.minimized).map(|(id, _)| *id);
        let hello = !self.greeted;
        if hello {
            self.greeted = true;
            self.outputs_changed = false;
            events.clear();
            events.push(Event::Hello { monitors: self.monitors(), primary: 0, windows: known.iter().map(|(_, w)| w.clone()).collect(), focus });
        } else if std::mem::take(&mut self.outputs_changed) {
            self.watches.clear();
            events.push(Event::Monitors { monitors: self.monitors(), primary: 0 });
        }
        for (id, window) in known {
            let before = self.toplevels.get_mut(&id).and_then(|w| w.sent.replace(window.clone()));
            if hello || before.as_ref() == Some(&window) {
                continue;
            }
            let turned = before.as_ref().is_some_and(|b| b.minimized != window.minimized);
            let minimized = window.minimized;
            events.push(Event::Window { window });
            if turned {
                events.push(if minimized { Event::Minimized { id } } else { Event::Restored { id } });
            }
        }
        if focus != self.focus {
            self.focus = focus;
            if !hello {
                events.push(Event::Focus { id: focus });
            }
        }
        events
    }

    fn edge_under(&self, surface: &WlSurface) -> Option<(usize, Side)> {
        match &self.pieces.get(&surface.id().protocol_id())?.usage {
            Use::Edge(w) => Some((w.monitor, w.side)),
            Use::Light { .. } => None,
        }
    }

    fn fullscreen(&self, monitor: usize) -> bool {
        self.toplevels.values().any(|w| w.fullscreen && !w.minimized && w.active && w.sent.as_ref().is_some_and(|s| s.monitor == monitor))
    }

    fn add_output(&mut self, registry: &WlRegistry, name: u32, version: u32) {
        let proxy: WlOutput = registry.bind(name, version.min(4), &self.qh, name);
        let xdg = self.xdg_outputs.as_ref().map(|m| m.get_xdg_output(&proxy, &self.qh, name));
        self.outputs.push(Output { name, proxy, xdg, area: Monitor::default() });
    }
}

pub fn run(shared: &Shared, inbox: Inbox) -> Result<(), Failure> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue): (GlobalList, EventQueue<Desktop>) = registry_queue_init(&connection)?;
    let qh = queue.handle();
    let missing = |what: &str| format!("This desktop does not offer {what}, which Window Shelf needs.");
    // Kept alive: dropping the list would end the news about windows.
    let _list: ExtForeignToplevelListV1 = globals.bind(&qh, 1..=1, ()).map_err(|_| missing("a list of windows"))?;
    let mut desktop = Desktop {
        compositor: globals.bind(&qh, 4..=6, ())?,
        shm: globals.bind(&qh, 1..=1, ())?,
        shell: globals.bind(&qh, 1..=4, ()).map_err(|_| missing("surfaces at the edges"))?,
        info: globals.bind(&qh, 2..=3, ()).map_err(|_| missing("the state of windows"))?,
        manager: globals.bind(&qh, 1..=4, ()).map_err(|_| missing("control of windows"))?,
        xdg_outputs: globals.bind(&qh, 2..=3, ()).ok(),
        shapes: globals.bind(&qh, 1..=1, ()).ok(),
        seat: globals.bind(&qh, 1..=5, ())?,
        qh: qh.clone(),
        pointer: None,
        over: None,
        outputs: Vec::new(),
        toplevels: BTreeMap::new(),
        next: 1,
        pieces: HashMap::new(),
        watches: Vec::new(),
        focus: None,
        greeted: false,
        outputs_changed: false,
        now: shared.now(),
        accent: String::new(),
        pending: Vec::new(),
        failed: None,
    };
    for global in globals.contents().clone_list().iter().filter(|g| g.interface == WlOutput::interface().name) {
        desktop.add_output(globals.registry(), global.name, global.version);
    }
    // The list, then the details of each window, then their states.
    for _ in 0..3 {
        queue.roundtrip(&mut desktop)?;
    }
    let outbox = shared.cosmic.as_ref().ok_or("no outbox")?;
    let mut bell = &inbox.0;
    loop {
        desktop.now = shared.now();
        let mut actions = outbox.take();
        {
            let mut state = shared.lock();
            for event in desktop.news() {
                actions.extend(state.core.handle(event, desktop.now));
            }
            actions.extend(state.core.tick(desktop.now));
        }
        for action in actions {
            desktop.act(action);
        }
        if let Some(problem) = desktop.failed.take() {
            return Err(problem.into());
        }
        queue.flush()?;
        if queue.dispatch_pending(&mut desktop)? > 0 {
            continue;
        }
        let Some(guard) = queue.prepare_read() else { continue };
        let wait = shared.lock().core.next_deadline().map(|due| due.saturating_sub(shared.now()).max(1));
        let limit = wait.map(|ms| Timespec { tv_sec: (ms / 1000) as i64, tv_nsec: ((ms % 1000) * 1_000_000) as _ });
        let (wayland, rang) = {
            let mut both = [PollFd::new(&connection, PollFlags::IN), PollFd::new(&inbox.0, PollFlags::IN)];
            match poll(&mut both, limit.as_ref()) {
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => continue,
                Err(e) => return Err(e.into()),
            }
            (!both[0].revents().is_empty(), !both[1].revents().is_empty())
        };
        if wayland {
            match guard.read() {
                Ok(_) => {}
                Err(wayland_client::backend::WaylandError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            }
        } else {
            drop(guard);
        }
        if rang {
            let _ = bell.read(&mut [0; 64]);
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Desktop {
    fn event(state: &mut Self, registry: &WlRegistry, event: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_registry::Event::Global { name, interface, version } if interface == WlOutput::interface().name => {
                state.add_output(registry, name, version);
            }
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(at) = state.outputs.iter().position(|o| o.name == name) {
                    let gone = state.outputs.remove(at);
                    if let Some(xdg) = gone.xdg {
                        xdg.destroy();
                    }
                    state.outputs_changed = true;
                }
            }
            _ => {}
        }
    }
}

impl Desktop {
    fn area(&mut self, name: u32, change: impl FnOnce(&mut Monitor)) {
        if let Some(output) = self.outputs.iter_mut().find(|o| o.name == name) {
            let before = output.area;
            change(&mut output.area);
            self.outputs_changed |= before != output.area;
        }
    }
}

impl Dispatch<WlOutput, u32> for Desktop {
    fn event(state: &mut Self, _: &WlOutput, event: wl_output::Event, name: &u32, _: &Connection, _: &QueueHandle<Self>) {
        // Only without xdg_output, which knows about scale and rotation.
        if state.xdg_outputs.is_some() {
            return;
        }
        match event {
            wl_output::Event::Geometry { x, y, .. } => state.area(*name, |a| (a.x, a.y) = (x, y)),
            wl_output::Event::Mode { width, height, .. } => state.area(*name, |a| (a.width, a.height) = (width, height)),
            _ => {}
        }
    }
}

impl Dispatch<ZxdgOutputV1, u32> for Desktop {
    fn event(state: &mut Self, _: &ZxdgOutputV1, event: zxdg_output_v1::Event, name: &u32, _: &Connection, _: &QueueHandle<Self>) {
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => state.area(*name, |a| (a.x, a.y) = (x, y)),
            zxdg_output_v1::Event::LogicalSize { width, height } => state.area(*name, |a| (a.width, a.height) = (width, height)),
            _ => {}
        }
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for Desktop {
    fn event(state: &mut Self, _: &ExtForeignToplevelListV1, event: ext_list::Event, (): &(), _: &Connection, qh: &QueueHandle<Self>) {
        match event {
            ext_list::Event::Toplevel { toplevel } => {
                let id = state.next;
                state.next += 1;
                let cosmic = state.info.get_cosmic_toplevel(&toplevel, qh, id);
                state.toplevels.insert(id, Toplevel { ext: Some(toplevel), cosmic: Some(cosmic), ..Toplevel::default() });
            }
            ext_list::Event::Finished => state.failed = Some("COSMIC stopped sending the list of windows.".into()),
            _ => {}
        }
    }
    event_created_child!(Self, ExtForeignToplevelListV1, [ext_list::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ())]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for Desktop {
    fn event(state: &mut Self, handle: &ExtForeignToplevelHandleV1, event: ext_handle::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        let Some(id) = state.toplevels.iter().find(|(_, w)| w.ext.as_ref() == Some(handle)).map(|(id, _)| *id) else { return };
        if matches!(event, ext_handle::Event::Closed) {
            if let Some(w) = state.toplevels.remove(&id) {
                if let Some(h) = w.cosmic { h.destroy() }
                if let Some(h) = w.ext { h.destroy() }
            }
            state.pending.push(Event::Closed { id });
            return;
        }
        let Some(window) = state.toplevels.get_mut(&id) else { return };
        match event {
            ext_handle::Event::Title { title } => window.title = title,
            ext_handle::Event::AppId { app_id } => window.app = app_id,
            ext_handle::Event::Done => window.ready = true,
            _ => {}
        }
    }
}

impl Dispatch<ZcosmicToplevelHandleV1, u64> for Desktop {
    fn event(state: &mut Self, _: &ZcosmicToplevelHandleV1, event: cosmic_handle::Event, id: &u64, _: &Connection, _: &QueueHandle<Self>) {
        let Some(window) = state.toplevels.get_mut(id) else { return };
        match event {
            cosmic_handle::Event::OutputEnter { output } if !window.outputs.contains(&output) => window.outputs.push(output),
            cosmic_handle::Event::OutputLeave { output } => window.outputs.retain(|o| *o != output),
            cosmic_handle::Event::Geometry { x, y, width, height, .. } => window.place = Some(Monitor { x, y, width, height }),
            cosmic_handle::Event::State { state: list } => {
                let has = |wanted: cosmic_handle::State| {
                    list.as_chunks::<4>().0.iter().any(|c| u32::from_ne_bytes(*c) == wanted as u32)
                };
                window.minimized = has(cosmic_handle::State::Minimized);
                window.active = has(cosmic_handle::State::Activated);
                window.fullscreen = has(cosmic_handle::State::Fullscreen);
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, u32> for Desktop {
    fn event(state: &mut Self, surface: &ZwlrLayerSurfaceV1, event: layer::Event, key: &u32, _: &Connection, _: &QueueHandle<Self>) {
        match event {
            layer::Event::Configure { serial, width, height } => {
                surface.ack_configure(serial);
                if let Some(piece) = state.pieces.get_mut(key).filter(|p| p.layer == *surface) {
                    piece.size = (width, height);
                }
                if let Some(piece) = state.pieces.get(key).filter(|p| p.layer == *surface)
                    && let Err(e) = state.draw(piece)
                {
                    state.failed = Some(e.to_string());
                }
            }
            layer::Event::Closed => state.pieces.retain(|_, p| p.layer != *surface),
            _ => {}
        }
    }
}

/// The next picture of the light.
impl Dispatch<WlCallback, u32> for Desktop {
    fn event(state: &mut Self, _: &WlCallback, event: wl_callback::Event, key: &u32, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_callback::Event::Done { .. } = event
            && let Some(piece) = state.pieces.get(key).filter(|p| matches!(p.usage, Use::Light { .. }))
            && let Err(e) = state.draw(piece)
        {
            state.failed = Some(e.to_string());
        }
    }
}

impl Dispatch<WlBuffer, ()> for Desktop {
    fn event(_: &mut Self, buffer: &WlBuffer, event: wl_buffer::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}

impl Dispatch<WlSeat, ()> for Desktop {
    fn event(state: &mut Self, seat: &WlSeat, event: wl_seat::Event, (): &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event {
            if has.contains(wl_seat::Capability::Pointer) {
                if state.pointer.is_none() {
                    let pointer = seat.get_pointer(qh, ());
                    let shape = state.shapes.as_ref().map(|s| s.get_pointer(&pointer, qh, ()));
                    state.pointer = Some((pointer, shape));
                }
            } else if let Some((pointer, _)) = state.pointer.take() {
                state.over = None;
                if pointer.version() >= 3 {
                    pointer.release();
                }
            }
        }
    }
}

impl Dispatch<WlPointer, ()> for Desktop {
    fn event(state: &mut Self, _: &WlPointer, event: wl_pointer::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_pointer::Event::Enter { serial, surface, surface_x, surface_y } => {
                if let Some((_, Some(shape))) = &state.pointer {
                    shape.set_shape(serial, Shape::Default);
                }
                if let Some((monitor, side)) = state.edge_under(&surface) {
                    let fullscreen = state.fullscreen(monitor);
                    state.pending.push(Event::Edge { monitor, side, fullscreen });
                }
                state.over = Some((surface, surface_x, surface_y));
            }
            wl_pointer::Event::Leave { surface, .. } => {
                if let Some((monitor, side)) = state.edge_under(&surface) {
                    state.pending.push(Event::EdgeLeft { monitor, side });
                }
                state.over = None;
            }
            wl_pointer::Event::Button { state: WEnum::Value(wl_pointer::ButtonState::Pressed), .. } => {
                if let Some((monitor, side)) = state.over.as_ref().and_then(|(s, ..)| state.edge_under(s)) {
                    let fullscreen = state.fullscreen(monitor);
                    state.pending.push(Event::EdgeClick { monitor, side, fullscreen });
                }
            }
            _ => {}
        }
    }
}

delegate_noop!(Desktop: WlCompositor);
delegate_noop!(Desktop: WlRegion);
delegate_noop!(Desktop: WlShmPool);
delegate_noop!(Desktop: ZwlrLayerShellV1);
delegate_noop!(Desktop: ZxdgOutputManagerV1);
delegate_noop!(Desktop: WpCursorShapeManagerV1);
delegate_noop!(Desktop: WpCursorShapeDeviceV1);
delegate_noop!(Desktop: ignore WlShm);
delegate_noop!(Desktop: ignore WlSurface);
delegate_noop!(Desktop: ignore ZcosmicToplevelInfoV1);
delegate_noop!(Desktop: ignore ZcosmicToplevelManagerV1);

#[cfg(test)]
mod tests {
    use super::*;
    const AREA: Monitor = Monitor { x: 0, y: 0, width: 1000, height: 800 };
    const AT: Monitor = Monitor { x: 200, y: 100, width: 300, height: 200 };

    #[test]
    fn a_window_leaves_whole_and_with_its_size() {
        assert_eq!(beyond(Side::Left, AT, AREA), Monitor { x: -300, ..AT });
        assert_eq!(beyond(Side::Right, AT, AREA), Monitor { x: 1, ..AT });
        assert_eq!(beyond(Side::Top, AT, AREA), Monitor { y: -200, ..AT });
        assert_eq!(beyond(Side::Bottom, AT, AREA), Monitor { y: 1, ..AT });
        let odd = beyond(Side::Left, Monitor { width: 0, height: -5, ..AT }, AREA);
        assert!(odd.width > 0 && odd.height > 0);
    }

    #[test]
    fn light_is_valid_and_fades_away_from_the_edge() {
        for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
            let p = paint_light(side, (18, 18), [255, 128, 0], 1.0);
            assert_eq!(p.len(), 18 * 18 * 4);
            assert!(p.chunks(4).all(|c| c[0] <= c[3] && c[1] <= c[3] && c[2] <= c[3]), "premultiplied");
            assert!(paint_light(side, (18, 18), [255; 3], 0.0).iter().all(|b| *b == 0));
        }
        let p = paint_light(Side::Left, (18, 280), [255; 3], 1.0);
        let alpha = |x: usize| p[(140 * 18 + x) * 4 + 3];
        assert!(alpha(0) > 200 && alpha(17) < 5);
    }
}
