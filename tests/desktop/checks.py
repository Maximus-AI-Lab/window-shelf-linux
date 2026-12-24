"""One line per check, and a failure code at the end."""
import sys, traceback
from shell import *
TAG = os.environ['TAG']
failed, passed = [], []
# PART=1/3: one third of the checks, so that three desktops can share them.
share, of = map(int, (os.environ.get('PART') or '0/1').split('/')); turn = [0]

def check(f):
    turn[0] += 1
    if turn[0] % of != share: return
    if len(failed) > 4: return print('skip', f.__name__)
    if os.environ.get('ONLY') and os.environ['ONLY'] not in f.__name__: return
    try:
        f(); passed.append(f.__name__); print('ok  ', f.__name__, flush=True)
    except Exception as e:
        failed.append(f.__name__)
        where = traceback.extract_tb(e.__traceback__)[-1]
        print('FAIL', f.__name__, repr(e)[:200], where.line, flush=True)
        for name in ('chat', 'other'):
            try: print('    ', name, window(name), flush=True)
            except Exception: pass
        try: print('    ', ours(), flush=True)
        except Exception: pass
        try: shot(f'/work/out/{TAG}-FAIL-{f.__name__}.png')
        except Exception: pass

def front(name):
    js(f'global.t_win("{name}").activate(global.display.get_current_time_roundtrip()); 1')
    assert until(lambda: window(name)['focus']), name + ' did not get the focus'

def service_pid():
    return dbus('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'GetConnectionUnixProcessID', GLib.Variant('(s)', (ME,)))[0]

def cpu(pid):
    f = open(f'/proc/{pid}/stat').read().rsplit(')', 1)[1].split()
    return (int(f[11]) + int(f[12])) / os.sysconf('SC_CLK_TCK')

def finish():
    print(f'{len(passed)} passed, {len(failed)} failed', flush=True)
    sys.exit(bool(failed))
