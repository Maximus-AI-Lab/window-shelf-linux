"""Tools for the tests on the real COSMIC compositor. What is on screen is judged by the colours of the picture, not by our own word."""
import os, subprocess, sys, time, traceback
import gi
gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf
import shell
from shell import *
TAG, RT = os.environ['TAG'], os.environ['XDG_RUNTIME_DIR']
ENV = dict(os.environ, WAYLAND_DISPLAY='wayland-1', XDG_CURRENT_DESKTOP='COSMIC')
COLORS = dict(red=(255, 0, 0), blue=(0, 0, 255), lime=(0, 255, 0))
children, daemon = {}, None

def picture(keep=None):
    name = keep or f'/tmp/p-{time.monotonic_ns()}.png'
    shot(name)
    p = GdkPixbuf.Pixbuf.new_from_file(name)
    if not keep: os.unlink(name)
    return p
def count(color, keep=None):
    """How much of the screen has that colour, and the columns it spans (every 8 pixels)."""
    p = picture(keep); data, line, n = p.get_pixels(), p.get_rowstride(), p.get_n_channels()
    want = COLORS[color]; xs = []
    for y in range(4, p.get_height(), 8):
        for x in range(4, p.get_width(), 8):
            i = y * line + x * n
            if all(abs(data[i + k] - want[k]) < 40 for k in range(3)): xs.append(x)
    return len(xs), (min(xs), max(xs)) if xs else None
seen = lambda c: count(c)[0] > 300
def opened(color):
    name = 'test.' + color
    children[color] = subprocess.Popen(['gjs', '-m', shell.HERE + '/app.js', name, color], env=ENV)
    assert until(lambda: seen(color), 20), color + ' did not open'
    time.sleep(.5)
def rule(color, side, **more): return dict(id='r-' + color, name=color, app='test.' + color, side=side) | more
def listed(): return {w['title']: w for w in json.loads(service('ListWindows')[0])}
def away(): move(640, 780); time.sleep(.25)
def edge(side='left'):
    away()
    x, y = dict(left=(0, 400), right=(1279, 400), top=(640, 0), bottom=(640, 799))[side]
    move(x, y)
def cli(*a): return subprocess.run(['/work/bin/window-shelf', *a], env=ENV, capture_output=True, text=True, timeout=10)
def hide(name='red'):
    """Hidden, whatever it was before."""
    away()
    for _ in range(2):
        if listed()[name]['minimized']: return time.sleep(.45)
        assert cli('toggle', name).returncode == 0
        if until(lambda: listed()[name]['minimized'], 2): return time.sleep(.45)
    raise AssertionError(name + ' did not hide')
def running(): return dbus('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'NameHasOwner', GLib.Variant('(s)', (ME,)))[0]
def begin():
    global daemon
    open(f'/work/out/daemon-{TAG}.log', 'a').close()
    daemon = subprocess.Popen(['/work/bin/window-shelf', 'daemon'], env=ENV, stdout=open(f'/work/out/daemon-{TAG}.log', 'a'), stderr=subprocess.STDOUT)
    assert until(running, 10), 'the program did not start'

def run(tests):
    """In order, on one desktop: a clean start, each test, and nothing left running."""
    start(); w = 'global.get_window_actors().map(a => a.meta_window)[0]'
    assert until(lambda: js(f'!!{w}'), 20), 'COSMIC did not open'
    js(f'{w}.make_fullscreen(); 1'); time.sleep(1.5)
    begin(); bad = 0; only = os.environ.get('ONLY')
    for name, test in [(n, t) for n, t in tests.items() if n.startswith('t_')]:
        if only and name[2:] not in only.split(','): continue
        try: test(); print('ok  ', name[2:], flush=True)
        except Exception as e:
            bad += 1; print('FAIL', name[2:], repr(e)[:400], traceback.extract_tb(e.__traceback__)[-1].lineno, flush=True)
            try: shot(f'/work/out/{TAG}-{name}.png')
            except Exception: pass
    for c in [*children.values(), daemon]: c.kill()
    print('daemon said:', open(f'/work/out/daemon-{TAG}.log').read()[-600:]); sys.exit(bad > 0)
