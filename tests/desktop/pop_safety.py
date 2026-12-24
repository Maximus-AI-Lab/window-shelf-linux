"""What must not break, or be broken into, on Pop!_OS."""
import popkit, random, resource
from popkit import *

def refused(method, *args):
    try: service(method, *args)
    except GLib.Error as e: return e.message
    return None
def t_other_programs_cannot_pretend_to_be_the_desktop():
    for event in ('{"type":"hello","monitors":[],"windows":[]}', '{}', 'x' * 100000): assert refused('Event', event), event[:40]
def t_bad_settings_change_nothing():
    settings(rules=[rule('red', 'left')]); before = service('GetSettings')
    for bad in ('', '[]', 'null', '{', '{"rules": 5}', '[' * 50000): assert refused('SetSettings', bad), bad[:20]
    assert service('GetSettings') == before
def t_names_are_never_run():
    evil = "a'; touch /tmp/owned; $(touch /tmp/owned) `touch /tmp/owned`"
    settings(rules=[dict(rule('red', 'left'), name=evil)]); assert cli('toggle', evil).returncode == 0
    cli('toggle', '--help'); cli('toggle', ''); cli('toggle', '\n' * 5000); assert not os.path.exists('/tmp/owned')
def t_settings_file_is_private():
    f = [os.path.join(d, n) for d, _, ns in os.walk(os.environ['XDG_CONFIG_HOME']) for n in ns if 'window-shelf' in os.path.join(d, n).lower()]
    assert f and all(os.stat(p).st_mode & 0o77 == 0 for p in f), f
def t_a_window_with_an_odd_title():
    settings(rules=[]); opened('red')
    p = children['odd'] = subprocess.Popen(['gjs', '-m', shell.HERE + '/app.js', 'test.' + 'x' * 200, 'lime'], env=ENV)
    assert until(lambda: 'x' * 200 in listed(), 15); p.kill(); assert until(lambda: 'x' * 200 not in listed(), 5)
def t_fifty_fast_toggles_end_well():
    settings(rules=[rule('red', 'left')]); away()
    for _ in range(50): cli('toggle', 'red')
    time.sleep(1); hide(); edge(); assert until(lambda: not listed()['red']['minimized'] and count('red')[0] > 1500, 5)
def t_shaking_the_mouse_at_the_edge():
    settings(hold_ms=0, rules=[rule('red', 'left')]); hide(); random.seed(4)
    for _ in range(150): move(random.choice([0, 0, 1, 5, 400]), random.randrange(800))
    edge(); assert until(lambda: seen('red'), 4); assert popkit.daemon.poll() is None
def t_changing_settings_while_it_moves():
    for i in range(12):
        settings(hold_ms=0, accent=['Lime', 'Red'][i % 2], rules=[rule('red', ['left', 'top', 'right'][i % 3])]); cli('toggle', 'red')
    settings(rules=[rule('red', 'left')]); hide(); edge(); assert until(lambda: seen('red'), 4)
def t_does_not_grow():
    pid = popkit.daemon.pid; about = lambda: (int([l for l in open(f'/proc/{pid}/status') if l.startswith('VmRSS')][0].split()[1]), len(os.listdir(f'/proc/{pid}/fd')))
    settings(hold_ms=0, rules=[rule('red', 'left')])
    def rounds(n):
        for _ in range(n): cli('toggle', 'red'); move(0, 400); time.sleep(.06); move(400, 780); time.sleep(.06)
    rounds(15); time.sleep(1); a = about(); rounds(80); time.sleep(1); b = about(); print('   kB and files:', a, b)
    assert b[0] - a[0] < 1500 and b[1] <= a[1] + 1
def t_only_one_runs():
    r = subprocess.run(['/work/bin/window-shelf', 'daemon'], env=ENV, timeout=10, capture_output=True, text=True); assert r.returncode == 0, r
    assert popkit.daemon.poll() is None
def t_without_the_desktop_it_says_why():
    popkit.daemon.kill(); popkit.daemon.wait()
    r = subprocess.run(['/work/bin/window-shelf', 'daemon'], env=dict(ENV, WAYLAND_DISPLAY='nothing'), timeout=10, capture_output=True, text=True); assert r.returncode == 1 and r.stderr and 'panicked' not in r.stderr, r
    r = subprocess.run(['/work/bin/window-shelf', 'daemon'], env=dict(ENV, WAYLAND_DISPLAY='ws-test'), timeout=10, capture_output=True, text=True); assert r.returncode == 1 and 'does not offer' in r.stderr, r
    popkit.begin()
run(globals())
