"""Talks to the test desktop: evaluates code in GNOME Shell and moves its virtual mouse."""
import json, os, subprocess, sys, time
from gi.repository import Gio, GLib

BUS = Gio.bus_get_sync(Gio.BusType.SESSION)
ME = 'io.github.MaxTheMiracle.WindowShelf'
HERE = os.path.dirname(os.path.abspath(__file__))

def dbus(name, path, interface, method, args=None, timeout=15000):
    return BUS.call_sync(name, path, interface, method, args, None, 0, timeout, None).unpack()

CINNAMON = bool(os.environ.get('CINNAMON'))
SHELL = ('org.Cinnamon', '/org/Cinnamon', 'org.Cinnamon') if CINNAMON else ('org.gnome.Shell', '/org/gnome/Shell', 'org.gnome.Shell')

def js(code):
    if CINNAMON:
        code = code.replace('imports.gi.Shell', 'imports.gi.Cinnamon').replace('Main.layoutManager.uiGroup', 'Main.uiGroup').replace('Main.layoutManager.getWorkAreaForMonitor(', 'global.workspace_manager.get_active_workspace().get_work_area_for_monitor(')
    ok, value = dbus(*SHELL, 'Eval', GLib.Variant('(s)', (code,)))
    if not ok:
        raise RuntimeError(value)
    return json.loads(value) if value else None

def service(method, *args):
    return dbus(ME, '/io/github/MaxTheMiracle/WindowShelf', ME + '1', method, GLib.Variant('(s)', args) if args else None)

def until(check, seconds=12, step=.05):
    end = time.time() + seconds
    while time.time() < end:
        try:
            value = check()
            if value:
                return value
        except (GLib.Error, RuntimeError):
            pass
        time.sleep(step)
    return None

def start():
    assert until(lambda: js('1+1') == 2, 45), 'the desktop did not start'
    js('global.t_seat = (global.stage.get_context?.().get_backend() ?? imports.gi.Clutter.get_default_backend()).get_default_seat(); 1')
    js('''global.t_mouse = global.t_seat.create_virtual_device(imports.gi.Clutter.InputDeviceType.POINTER_DEVICE);
          global.t_win = n => global.get_window_actors().map(a => a.meta_window).find(w => w.get_title() === n); 1''')
    if CINNAMON:
        js('Main.animations_enabled = true; Main.wm.desktop_effects_windows = true; 1')   # off without a graphics card
        assert os.environ.get('INSTALLED') or until(lambda: ours()['state'] == 1), 'the extension did not start'
        time.sleep(1); move(600, 300); move(640, 400)
        return
    assert until(lambda: not js('Main.layoutManager._startingUp'), 30), 'the desktop never finished starting'
    js('Main.overview.hide(); 1')
    assert until(lambda: js('!Main.overview.visible && !Main.overview.animationInProgress && Main.actionMode === 1')), 'the overview stayed open'
    # Without a graphics card GNOME turns its animations off.
    js('while (!imports.gi.St.Settings.get().enable_animations && (global.t_n = (global.t_n ?? 0) + 1) < 9) imports.gi.St.Settings.get().uninhibit_animations(); 1')
    move(600, 300); move(640, 400)

def move(x, y):
    js(f'global.t_mouse.notify_absolute_motion(global.get_current_time(), {x}, {y}); 1')

def push(dx, dy, times=4):
    for _ in range(times):
        js(f'global.t_mouse.notify_relative_motion(global.get_current_time(), {dx}, {dy}); 1')

def click():
    for state in (1, 0):
        js(f'global.t_mouse.notify_button(global.get_current_time(), imports.gi.Clutter.BUTTON_PRIMARY, {state}); 1')

def key(*names):
    js('global.t_keys ??= global.t_seat.create_virtual_device(imports.gi.Clutter.InputDeviceType.KEYBOARD_DEVICE); 1')
    for state, order in ((1, names), (0, reversed(names))):
        for n in order:
            js(f'global.t_keys.notify_keyval(global.get_current_time(), imports.gi.Clutter.KEY_{n}, {state}); 1')

def app(name, color, *size):
    process = subprocess.Popen(['gjs', '-m', HERE + '/app.js', 'test.' + name, color, *map(str, size)])
    assert until(lambda: js(f'!!global.t_win("{name}")'), 25), name + ' did not open'
    time.sleep(.4)
    return process

def window(name):
    return js(f'''(() => {{ const w = global.t_win("{name}"); if (!w) return null; const f = w.get_frame_rect(), a = w.get_compositor_private();
        return {{minimized: w.minimized, focus: w.has_focus(), above: w.is_above(), opacity: a.opacity, visible: a.visible, x: f.x, y: f.y, w: f.width, h: f.height, monitor: w.get_monitor()}}; }})()''')

CINNAMON_STATE = '''Main.extensionManager ??= {lookup: id => {
    const E = imports.ui.extension, e = E.extensions.find(x => x.uuid === id);
    let o; try { o = (e.module ?? imports.misc.fileUtils.getModuleByIndex(e.moduleIndex)).shelf(); } catch {}
    return {state: o?._windows ? 1 : 2, error: null, stateObj: o};
}, disableExtension: () => global.settings.set_strv('enabled-extensions', []),
    enableExtension: id => global.settings.set_strv('enabled-extensions', [id])}; '''

def ours():
    return js((CINNAMON_STATE if CINNAMON else '') + '''(() => { const s = Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io"); const o = s.stateObj;
        return {state: s.state, error: s.error ?? null, slides: o?._slides?.size ?? -1, quiet: o?._quiet?.size ?? -1, keys: o?._keys?.size ?? -1, edges: o?._edges?._parts.length ?? -1, previews: !!o?._previews, bars: [...(o?._bars?.values() ?? [])].map(b => b.shown), light: !!o?._edges?._light, windows: o?._windows?.size ?? -1}; })()''')

def settings(**values):
    base = dict(idle_seconds=600, hold_ms=100, animation_ms=200, rules=[])
    return json.loads(service('SetSettings', json.dumps(base | values))[0])

def shot(name):
    if CINNAMON:
        # In a process of its own: the asking for a picture has changed between versions, X11's root window has not.
        return subprocess.run([sys.executable, '-c', '''import gi, sys; gi.require_version("Gdk", "3.0"); from gi.repository import Gdk
r = Gdk.get_default_root_window(); Gdk.pixbuf_get_from_window(r, 0, 0, r.get_width(), r.get_height()).savev(sys.argv[1], "png", [], [])''', name], check=True, timeout=20)
    dbus('org.gnome.Shell', '/org/gnome/Shell/Screenshot', 'org.gnome.Shell.Screenshot', 'Screenshot', GLib.Variant('(bbs)', (True, False, name)))
