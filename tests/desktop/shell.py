"""Talks to the test desktop: evaluates code in GNOME Shell and moves its virtual mouse."""
import json, os, subprocess, time
from gi.repository import Gio, GLib

BUS = Gio.bus_get_sync(Gio.BusType.SESSION)
ME = 'io.github.MaxTheMiracle.WindowShelf'
HERE = os.path.dirname(os.path.abspath(__file__))

def dbus(name, path, interface, method, args=None, timeout=15000):
    return BUS.call_sync(name, path, interface, method, args, None, 0, timeout, None).unpack()

def js(code):
    ok, value = dbus('org.gnome.Shell', '/org/gnome/Shell', 'org.gnome.Shell', 'Eval', GLib.Variant('(s)', (code,)))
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
    assert until(lambda: js('1+1') == 2, 45), 'GNOME Shell did not start'
    js('global.t_seat = (global.stage.get_context?.().get_backend() ?? imports.gi.Clutter.get_default_backend()).get_default_seat(); 1')
    js('''global.t_mouse = global.t_seat.create_virtual_device(imports.gi.Clutter.InputDeviceType.POINTER_DEVICE);
          global.t_win = n => global.get_window_actors().map(a => a.meta_window).find(w => w.get_title() === n); 1''')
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

def ours():
    return js('''(() => { const s = Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io"); const o = s.stateObj;
        return {state: s.state, error: s.error ?? null, slides: o?._slides?.size ?? -1, quiet: o?._quiet?.size ?? -1, keys: o?._keys?.size ?? -1, edges: o?._edges?._parts.length ?? -1, previews: !!o?._previews, bars: [...(o?._bars?.values() ?? [])].map(b => b.shown), light: !!o?._edges?._light, windows: o?._windows?.size ?? -1}; })()''')

def settings(**values):
    base = dict(idle_seconds=600, hold_ms=100, animation_ms=200, rules=[])
    return json.loads(service('SetSettings', json.dumps(base | values))[0])

def shot(name):
    dbus('org.gnome.Shell', '/org/gnome/Shell/Screenshot', 'org.gnome.Shell.Screenshot', 'Screenshot', GLib.Variant('(bbs)', (True, False, name)))
