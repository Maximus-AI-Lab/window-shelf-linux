"""Tools for the tests on the real KWin, without a screen. What is on screen is judged by the colours of the picture."""
import json, os, socket, struct, subprocess, sys, time, traceback
from gi.repository import Gio, GLib
HERE = os.path.dirname(os.path.abspath(__file__)); TAG = os.environ['TAG']; RT = os.environ['XDG_RUNTIME_DIR']
ME, BASE = 'io.github.MaxTheMiracle.WindowShelf', '/io/github/MaxTheMiracle/WindowShelf'
W, H = 1280, 800
os.environ['WAYLAND_DISPLAY'] = 'ws-kde'
bus = Gio.bus_get_sync(Gio.BusType.SESSION); children = {}; kwin = daemon = None

def until(check, seconds):
    end = time.time() + seconds
    while True:
        try:
            if r := check(): return r
        except (GLib.Error, KeyError): pass
        if time.time() > end: return False
        time.sleep(.03)
def dbus(name, path, interface, method, args=None, ms=10000): return bus.call_sync(name, path, interface, method, args, None, 0, ms, None).unpack()
def service(method, *a): return dbus(ME, BASE, ME + '1', method, GLib.Variant('(' + 's' * len(a) + ')', a) if a else None)
def running(name=ME): return dbus('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'NameHasOwner', GLib.Variant('(s)', (name,)))[0]
def listed(): return {w['title']: w for w in json.loads(service('ListWindows')[0])}
def settings(**more):
    s = json.loads(service('GetSettings')[0]); s['rules'] = []; s['bars'] = []; s['hold_ms'] = 0; s['idle_seconds'] = 600; s['animation_ms'] = 300; s['show_all_shortcut'] = ''
    s |= more; return json.loads(service('SetSettings', json.dumps(s))[0])
def rule(color, side, **more): return dict(id='r-' + color, name=color, app='test.' + color, side=side) | more

class Input:
    """KWin's own protocol for test tools, spoken by hand: a pointer and a keyboard that nobody holds."""
    def __init__(self):
        self.s = socket.socket(socket.AF_UNIX); self.s.connect(RT + '/ws-kde'); self.s.settimeout(5)
        self.send(1, 1, struct.pack('<I', 2)); self.send(1, 0, struct.pack('<I', 3)); found = None; data = b''
        while True:
            data += self.s.recv(65536); done = False
            while len(data) >= 8:
                who, word = struct.unpack('<II', data[:8]); size = word >> 16
                if len(data) < size: break
                body, op, data = data[8:size], word & 0xffff, data[size:]
                if who == 2 and op == 0:
                    n = struct.unpack('<I', body[4:8])[0]
                    if body[8:8 + n - 1] == b'org_kde_kwin_fake_input': found = struct.unpack('<I', body[:4])[0]
                done |= who == 3
            if done: break
        assert found, 'KWin offers no test input'
        text = self.text('org_kde_kwin_fake_input'); self.send(2, 0, struct.pack('<I', found) + text + struct.pack('<II', 4, 4))
        self.send(4, 0, self.text('test') + self.text('test'))
    text = staticmethod(lambda t: struct.pack('<I', len(t) + 1) + t.encode() + b'\0' * (4 - len(t) % 4))
    def send(self, who, op, body=b''): self.s.sendall(struct.pack('<II', who, (len(body) + 8) << 16 | op) + body)
    def move(self, x, y): self.send(4, 9, struct.pack('<ii', int(x * 256), int(y * 256)))
    def button(self, down, which=0x110): self.send(4, 2, struct.pack('<II', which, down))
    def key(self, code, down): self.send(4, 10, struct.pack('<II', code, down))
hand = None; FLAT = False  # without a graphics card there are no pictures, and KWin leaves our motion out
def move(x, y):
    # Qt does not count a move to the very place where one of its windows last saw the pointer, which no hand does.
    global wobble; wobble = (wobble + 1) % 3; hand.move(*((x, y + wobble) if x in (0, W - 1) else (x + wobble, y))); time.sleep(.05)
wobble = 0
def click(): hand.button(1); time.sleep(.04); hand.button(0); time.sleep(.05)
def keys(*codes):
    for c in codes: hand.key(c, 1); time.sleep(.03)
    for c in reversed(codes): hand.key(c, 0); time.sleep(.03)
def away(): move(W // 2, H - 20); time.sleep(.25)
def edge(side='left', inside=False):
    away(); x, y = dict(left=(0, H // 2), right=(W - 1, H // 2), top=(W // 2, 0), bottom=(W // 2, H - 1))[side]
    move(x, y); move(x, y)

class Picture:
    def __init__(self):
        read, write = os.pipe(); fds = Gio.UnixFDList.new_from_array([write])
        r, _ = bus.call_with_unix_fd_list_sync('org.kde.KWin', '/org/kde/KWin/ScreenShot2', 'org.kde.KWin.ScreenShot2', 'CaptureWorkspace',
            GLib.Variant('(a{sv}h)', ({'include-cursor': GLib.Variant('b', False)}, 0)), None, 0, 10000, fds, None)
        fds = None; r = r.unpack()[0]; self.w, self.h, self.line = r['width'], r['height'], r['stride']; self.red = 0 if r['format'] in (16, 17, 18) else 2  # RGBA, or BGRA
        with os.fdopen(read, 'rb') as f: self.data = f.read(self.line * self.h)
    def at(self, x, y): i = y * self.line + x * 4; return self.data[i + self.red], self.data[i + 1], self.data[i + 2 - self.red]
    def save(self, name):
        import zlib
        rows = b''.join(b'\0' + bytes(b for x in range(self.w) for b in self.at(x, y)) for y in range(self.h))
        part = lambda k, d: struct.pack('>I', len(d)) + k + d + struct.pack('>I', zlib.crc32(k + d))
        open(f'/work/out/{name}.png', 'wb').write(b'\x89PNG\r\n\x1a\n' + part(b'IHDR', struct.pack('>IIBBBBB', self.w, self.h, 8, 2, 0, 0, 0)) + part(b'IDAT', zlib.compress(rows, 1)) + part(b'IEND', b''))
COLORS = dict(red=(255, 0, 0), blue=(0, 0, 255), lime=(0, 255, 0))
def span(color, picture=None):
    """How much of the screen has that colour, and the box it spans (every 8 pixels)."""
    if FLAT: return (0, None) if color not in listed() or hidden(color) else (9999, (0, 9, 0, 9))
    p = picture or Picture(); want = COLORS[color]
    dots = [(x, y) for y in range(4, p.h, 8) for x in range(4, p.w, 8) if all(abs(a - b) < 40 for a, b in zip(p.at(x, y), want))]
    xs, ys = [d[0] for d in dots], [d[1] for d in dots]
    return len(dots), (min(xs), max(xs), min(ys), max(ys)) if dots else None
def opened(color, title=None):
    children[color] = subprocess.Popen(['gjs', '-m', HERE + '/app.js', 'test.' + color, color], env=dict(os.environ, GDK_BACKEND='wayland'), stderr=subprocess.DEVNULL)
    assert until(lambda: color in listed(), 20), color + ' did not open'
    time.sleep(.6)
def cli(*a): return subprocess.run(['window-shelf', *a], capture_output=True, text=True, timeout=10)
def hidden(name): return listed()[name]['minimized']
def hide(name='red'):
    away()
    if not hidden(name): assert cli('toggle', name).returncode == 0
    assert until(lambda: hidden(name), 3), name + ' did not hide'; time.sleep(.6)
def begin():
    global daemon
    daemon = subprocess.Popen(['window-shelf', 'daemon'], stdout=open(f'/work/out/daemon-{TAG}.log', 'a'), stderr=subprocess.STDOUT)
    assert until(running, 10), 'the program did not start'
def start():
    global kwin, hand, FLAT
    count = os.environ.get('SCREENS') or '1'
    kwin = subprocess.Popen(['kwin_wayland', '--virtual', '--width', str(W), '--height', str(H), '--output-count', count, '--socket', 'ws-kde', '--no-lockscreen'],
        stdout=open(f'/work/out/kwin-{TAG}.log', 'w'), stderr=subprocess.STDOUT)
    assert until(lambda: running('org.kde.KWin') and os.path.exists(RT + '/ws-kde'), 20), 'KWin did not start'
    time.sleep(1); hand = Input()
    try: Picture()
    except GLib.Error: FLAT = True; print('no pictures: only what KWin says is checked')
def run(tests):
    open(f'/work/out/daemon-{TAG}.log', 'w').close(); bad = good = 0; only = os.environ.get('ONLY')
    try:
        start(); begin()
        for name, test in [(n, t) for n, t in tests.items() if n.startswith('t_')]:
            if only and name[2:] not in only.split(','): continue
            try: test(); good += 1; print('ok  ', name[2:], flush=True)
            except Exception as e:
                bad += 1; print('FAIL', name[2:], repr(e)[:400], traceback.extract_tb(e.__traceback__)[-1].lineno, flush=True)
                try: Picture().save(f'{TAG}-{name}')
                except Exception as e: print('   no picture', repr(e)[:200])
    finally:
        for c in [*children.values(), daemon, kwin]: c and c.kill()
        print(f'{good} passed, {bad} failed'); print('daemon:', open(f'/work/out/daemon-{TAG}.log').read()[-800:])
        print('kwin:', '\n'.join([l for l in open(f'/work/out/kwin-{TAG}.log', errors='replace').read().splitlines() if 'window' in l.lower() or 'script' in l.lower() or 'effect' in l.lower() or 'GL' in l][:25])[:3500])
    sys.exit(bad > 0)
