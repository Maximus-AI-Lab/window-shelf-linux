//! KDE. Two things KWin does not give to its scripts: room at an edge that other windows leave free, and the keyboard for a while.
//! A clear surface of one pixel asks for each. The thread that has them ends when nobody needs any.
use crate::Shared;
use rustix::event::{PollFd, PollFlags, poll};
use serde::Deserialize;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, MutexGuard};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer::WlBuffer, wl_compositor::WlCompositor, wl_keyboard::{self, WlKeyboard}, wl_output::{self, WlOutput}, wl_region::WlRegion, wl_registry::{self, WlRegistry},
    wl_seat::WlSeat, wl_shm::{self, WlShm}, wl_shm_pool::WlShmPool, wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1::ZxdgOutputManagerV1, zxdg_output_v1::{self, ZxdgOutputV1}};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1}, zwlr_layer_surface_v1::{self as layer, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};
use window_shelf::settings::{MAX_BARS, Side};

type Failure = Box<dyn std::error::Error>;

/// Room for one bar, at a side of the monitor that begins at that point.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Room {
    x: i32,
    y: i32,
    side: Side,
    depth: i32,
}

pub fn rooms(json: &str) -> Result<Vec<Room>, String> {
    let mut rooms: Vec<Room> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    rooms.truncate(MAX_BARS);
    rooms.retain(|r| (1..=4_000).contains(&r.depth));
    Ok(rooms)
}

#[derive(Clone, Default, PartialEq)]
struct Wanted {
    rooms: Vec<Room>,
    keyboard: bool,
}

#[derive(Default)]
struct Inside {
    wanted: Wanted,
    /// How to tell the thread that has the surfaces, while there is one.
    bell: Option<UnixStream>,
}

#[derive(Default)]
pub struct Surfaces(Mutex<Inside>);

impl Surfaces {
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn keep(shared: &Arc<Shared>, rooms: Vec<Room>) {
    change(shared, |w| w.rooms = rooms);
}

pub fn listen(shared: &Arc<Shared>, on: bool) {
    change(shared, |w| w.keyboard = on);
}

fn change(shared: &Arc<Shared>, how: impl FnOnce(&mut Wanted)) {
    let Some(kde) = &shared.kde else { return };
    let mut inside = kde.surfaces.lock();
    let before = inside.wanted.clone();
    how(&mut inside.wanted);
    if inside.wanted == before {
        return;
    }
    if let Some(bell) = &mut inside.bell {
        let _ = bell.write(&[1]);
        return;
    }
    let Ok((mine, theirs)) = UnixStream::pair() else { return };
    let _ = mine.set_nonblocking(true);
    inside.bell = Some(mine);
    drop(inside);
    let shared = shared.clone();
    std::thread::spawn(move || {
        if let Err(e) = run(&shared, theirs) {
            eprintln!("window-shelf: no room or keyboard for the Shelf Bars: {e}");
            if let Some(kde) = &shared.kde {
                kde.surfaces.lock().bell = None;
            }
        }
    });
}

struct Output {
    name: u32,
    proxy: WlOutput,
    at: Option<(i32, i32)>,
}

struct Piece {
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
}

impl Drop for Piece {
    fn drop(&mut self) {
        self.layer.destroy();
        self.surface.destroy();
    }
}

struct Client {
    qh: QueueHandle<Self>,
    compositor: WlCompositor,
    shell: ZwlrLayerShellV1,
    buffer: WlBuffer,
    outputs: Vec<Output>,
    rooms: Vec<(Room, Piece)>,
    keyboard: Option<Piece>,
    shift: bool,
    pressed: Vec<&'static str>,
}

impl Client {
    fn piece(&self, output: Option<&WlOutput>, side: Side, zone: i32, keyboard: bool) -> Piece {
        let surface = self.compositor.create_surface(&self.qh, ());
        let layer = self.shell.get_layer_surface(&surface, output, if keyboard { Layer::Overlay } else { Layer::Top }, "window-shelf".into(), &self.qh, ());
        layer.set_anchor(match side {
            Side::Left => Anchor::Left,
            Side::Right => Anchor::Right,
            Side::Top => Anchor::Top,
            Side::Bottom => Anchor::Bottom,
        });
        layer.set_size(1, 1);
        layer.set_exclusive_zone(zone);
        if keyboard {
            layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        }
        let nothing = self.compositor.create_region(&self.qh, ());
        surface.set_input_region(Some(&nothing));
        nothing.destroy();
        surface.commit();
        Piece { surface, layer }
    }

    fn set(&mut self, wanted: &Wanted) {
        self.rooms.retain(|(r, _)| wanted.rooms.contains(r));
        for room in &wanted.rooms {
            let count = |list: &mut dyn Iterator<Item = &Room>| list.filter(|r| *r == room).count();
            if count(&mut self.rooms.iter().map(|(r, _)| r)) < count(&mut wanted.rooms.iter()) {
                let output = self.outputs.iter().find(|o| o.at == Some((room.x, room.y))).map(|o| o.proxy.clone());
                let piece = self.piece(output.as_ref(), room.side, room.depth, false);
                self.rooms.push((room.clone(), piece));
            }
        }
        if wanted.keyboard != self.keyboard.is_some() {
            self.shift = false;
            self.keyboard = wanted.keyboard.then(|| self.piece(None, Side::Top, -1, true));
        }
    }

    fn add_output(&mut self, registry: &WlRegistry, name: u32, version: u32) {
        let proxy: WlOutput = registry.bind(name, version.min(2), &self.qh, name);
        self.outputs.push(Output { name, proxy, at: None });
    }
}

fn run(shared: &Shared, mut bell: UnixStream) -> Result<(), Failure> {
    let kde = shared.kde.as_ref().ok_or("not on KDE")?;
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Client>(&connection)?;
    let qh = queue.handle();
    let shm: WlShm = globals.bind(&qh, 1..=1, ())?;
    let mut file = File::from(rustix::fs::memfd_create("window-shelf", rustix::fs::MemfdFlags::CLOEXEC)?);
    file.write_all(&[0; 4])?;
    let pool = shm.create_pool(file.as_fd(), 4, &qh, ());
    let buffer = pool.create_buffer(0, 1, 1, 4, wl_shm::Format::Argb8888, &qh, ());
    let _keyboard = globals.bind::<WlSeat, _, _>(&qh, 1..=5, ())?.get_keyboard(&qh, ());
    let mut client = Client {
        compositor: globals.bind(&qh, 4..=6, ())?,
        shell: globals.bind(&qh, 1..=4, ())?,
        buffer,
        qh: qh.clone(),
        outputs: Vec::new(),
        rooms: Vec::new(),
        keyboard: None,
        shift: false,
        pressed: Vec::new(),
    };
    for global in globals.contents().clone_list().iter().filter(|g| g.interface == WlOutput::interface().name) {
        client.add_output(globals.registry(), global.name, global.version);
    }
    let places: Option<ZxdgOutputManagerV1> = globals.bind(&qh, 2..=3, ()).ok();
    if let Some(places) = &places {
        for output in &client.outputs {
            places.get_xdg_output(&output.proxy, &qh, output.name);
        }
    }
    queue.roundtrip(&mut client)?;
    queue.roundtrip(&mut client)?;
    loop {
        {
            let mut inside = kde.surfaces.lock();
            if inside.wanted == Wanted::default() {
                inside.bell = None;
                return Ok(());
            }
            client.set(&inside.wanted);
        }
        for key in std::mem::take(&mut client.pressed) {
            kde.mailbox.say(serde_json::json!({ "type": "key", "key": key }));
        }
        queue.flush()?;
        if queue.dispatch_pending(&mut client)? > 0 {
            continue;
        }
        let Some(guard) = queue.prepare_read() else { continue };
        let (wayland, rang) = {
            let mut both = [PollFd::new(&connection, PollFlags::IN), PollFd::new(&bell, PollFlags::IN)];
            match poll(&mut both, None) {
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

/// The keys that move along a bar, by their place on the keyboard, which is the same in every language.
fn key_name(code: u32, shift: bool) -> Option<&'static str> {
    Some(match code {
        1 => "Escape",
        15 if shift => "BackTab",
        15 => "Tab",
        28 | 96 => "Return",
        57 => "Space",
        102 => "Home",
        103 => "Up",
        105 => "Left",
        106 => "Right",
        107 => "End",
        108 => "Down",
        127 | 139 => "Menu",
        _ => return None,
    })
}

impl Dispatch<WlKeyboard, ()> for Client {
    fn event(state: &mut Self, _: &WlKeyboard, event: wl_keyboard::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_keyboard::Event::Key { key: 42 | 54, state: WEnum::Value(how), .. } => state.shift = how == wl_keyboard::KeyState::Pressed,
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } => state.pressed.extend(key_name(key, state.shift)),
            _ => {}
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for Client {
    fn event(state: &mut Self, surface: &ZwlrLayerSurfaceV1, event: layer::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            layer::Event::Configure { serial, .. } => {
                surface.ack_configure(serial);
                if let Some(piece) = state.rooms.iter().map(|(_, p)| p).chain(&state.keyboard).find(|p| p.layer == *surface) {
                    piece.surface.attach(Some(&state.buffer), 0, 0);
                    piece.surface.commit();
                }
            }
            // Its monitor is gone. The bar says again what it needs when it finds its new place.
            layer::Event::Closed => state.rooms.retain(|(_, p)| p.layer != *surface),
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Client {
    fn event(state: &mut Self, _: &WlRegistry, event: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_registry::Event::GlobalRemove { name } = event {
            state.outputs.retain(|o| o.name != name);
        }
    }
}

impl Dispatch<WlOutput, u32> for Client {
    fn event(state: &mut Self, _: &WlOutput, event: wl_output::Event, name: &u32, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Geometry { x, y, .. } = event
            && let Some(output) = state.outputs.iter_mut().find(|o| o.name == *name)
        {
            output.at.get_or_insert((x, y));
        }
    }
}

impl Dispatch<ZxdgOutputV1, u32> for Client {
    fn event(state: &mut Self, _: &ZxdgOutputV1, event: zxdg_output_v1::Event, name: &u32, _: &Connection, _: &QueueHandle<Self>) {
        if let zxdg_output_v1::Event::LogicalPosition { x, y } = event
            && let Some(output) = state.outputs.iter_mut().find(|o| o.name == *name)
        {
            output.at = Some((x, y));
        }
    }
}

delegate_noop!(Client: WlCompositor);
delegate_noop!(Client: WlRegion);
delegate_noop!(Client: WlShmPool);
delegate_noop!(Client: ZwlrLayerShellV1);
delegate_noop!(Client: ZxdgOutputManagerV1);
delegate_noop!(Client: ignore WlBuffer);
delegate_noop!(Client: ignore WlSeat);
delegate_noop!(Client: ignore WlShm);
delegate_noop!(Client: ignore WlSurface);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rooms_that_make_sense() {
        let read = |depth: i32| rooms(&format!(r#"[{{"x":0,"y":0,"side":"left","depth":{depth}}}]"#)).map(|r| r.len());
        assert_eq!((read(60), read(0), read(-5), read(9_999)), (Ok(1), Ok(0), Ok(0), Ok(0)));
        assert!(rooms("{}").is_err() && rooms(r#"[{"side":"middle"}]"#).is_err());
        let many = vec![r#"{"x":0,"y":0,"side":"top","depth":9}"#; 100].join(",");
        assert_eq!(rooms(&format!("[{many}]")).map(|r| r.len()), Ok(MAX_BARS));
    }

    #[test]
    fn keys_of_a_bar() {
        assert_eq!((key_name(106, false), key_name(15, true), key_name(15, false), key_name(30, false)), (Some("Right"), Some("BackTab"), Some("Tab"), None));
    }
}
