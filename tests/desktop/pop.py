"""Hiding and showing on Pop!_OS."""
import popkit
from popkit import *

def t_lists_windows_with_names():
    settings(); opened('red')
    assert until(lambda: 'red' in listed()), listed()
    w = listed()['red']; assert w['app'] == 'test.red' and not w['minimized'], w
def t_hides_when_idle_and_edge_brings_it_back():
    settings(rules=[rule('red', 'left', idle_seconds=1)]); away(); opened('blue')
    assert until(lambda: not seen('red') and listed()['red']['minimized'], 8), 'did not hide'
    edge(); assert until(lambda: count('red')[0] > 1500, 4), 'did not come back'
def t_short_touch_does_nothing():
    settings(hold_ms=600, rules=[rule('red', 'left')]); hide()
    edge(); time.sleep(.2); away(); time.sleep(1); assert listed()['red']['minimized']
def t_every_side():
    for side in ('left', 'right', 'top', 'bottom'):
        settings(rules=[rule('red', side)]); hide()
        assert until(lambda: listed()['red']['minimized'] and not seen('red'), 4), side + ' did not hide'
        edge(side); assert until(lambda: not listed()['red']['minimized'] and count('red')[0] > 1500, 4), side + ' did not show'
def t_slides_towards_its_edge():
    settings(rules=[rule('red', 'left')]); away(); time.sleep(.6)
    before = count('red')[1]; cli('toggle', 'red'); spans = []
    end = time.time() + .5
    while time.time() < end: spans.append(count('red')[1])
    print('   columns while hiding:', before, spans)
    assert until(lambda: listed()['red']['minimized'], 3)
    moving = [s for s in spans if s and s[0] < before[0] - 16]
    assert moving, 'no picture of it moving left'
    edge(); assert until(lambda: seen('red'), 4)
def t_click_edge():
    settings(rules=[rule('red', 'left', touch='click')]); away(); hide()
    edge(); time.sleep(.8); assert listed()['red']['minimized'], 'hover was enough'
    click(); assert until(lambda: not listed()['red']['minimized'], 3)
def t_edge_light():
    settings(hold_ms=1500, accent='Lime', rules=[rule('red', 'left')]); away(); hide()
    edge(); time.sleep(1.1); p = picture(f'/work/out/{TAG}-light.png'); i = 400 * p.get_rowstride() + 3 * p.get_n_channels()
    c = tuple(p.get_pixels()[i:i + 3]); print('   light', c); assert c[1] > 90, c
    away(); time.sleep(.4)
def t_toggle_errors_are_clear():
    r = cli('toggle', 'nobody'); assert r.returncode and 'nobody' in r.stderr, r
def t_restarts_with_hidden_windows():
    settings(rules=[rule('red', 'left')]); away(); hide()
    popkit.daemon.kill(); popkit.daemon.wait(); popkit.begin(); assert until(lambda: 'red' in listed(), 5)
    edge(); assert until(lambda: not listed()['red']['minimized'], 4)
def t_rests():
    settings(rules=[rule('red', 'left')]); away(); time.sleep(1)
    ticks = lambda: sum(map(int, open(f'/proc/{popkit.daemon.pid}/stat').read().rsplit(')', 1)[1].split()[11:13]))
    a = ticks(); time.sleep(8); used = ticks() - a; print('   ticks in 8 s:', used); assert used <= 1
def t_closed_window_is_forgotten():
    children['blue'].kill(); assert until(lambda: 'blue' not in listed(), 5)

run(globals())
