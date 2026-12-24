"""Hiding and showing on KDE Plasma's KWin."""
import kdekit
from kdekit import *

def t_lists_windows_with_names():
    settings(); opened('red'); w = listed()['red']
    assert w['app'] == 'test.red.desktop' and not w['minimized'], w
def t_a_new_window_has_the_focus():
    settings(rules=[rule('red', 'left')]); assert cli('toggle', 'red').returncode == 0
    assert until(lambda: hidden('red'), 2), 'it was not known as the one in use'
    cli('toggle', 'red'); assert until(lambda: not hidden('red'), 2)
def t_hides_when_idle_and_edge_brings_it_back():
    settings(rules=[rule('red', 'left', idle_seconds=1)]); away(); opened('blue')
    assert until(lambda: hidden('red'), 8), 'did not hide'
    time.sleep(.6); assert span('red')[0] == 0
    edge(); assert until(lambda: not hidden('red') and span('red')[0] > 1500, 4), 'did not come back'
def t_short_touch_does_nothing():
    settings(hold_ms=600, rules=[rule('red', 'left')]); hide()
    edge(); time.sleep(.2); away(); time.sleep(1); assert hidden('red')
def t_every_side():
    for side in ('left', 'right', 'top', 'bottom'):
        settings(rules=[rule('red', side)]); hide(); assert span('red')[0] == 0, side + ' did not hide'
        edge(side); assert until(lambda: not hidden('red') and span('red')[0] > 1500, 4), side + ' did not show'
def slid(ms, act):
    """The boxes of the red window in pictures taken one after another."""
    act(); spans = []; end = time.time() + ms / 1000 + .5
    while time.time() < end: spans.append(span('red')[1])
    return spans
def t_slides_towards_its_edge_and_back():
    if kdekit.FLAT: return print('   skipped')
    settings(animation_ms=1200, rules=[rule('red', 'left')]); away(); hidden('red') and cli('toggle', 'red'); time.sleep(1.8); home = span('red')[1]
    out = slid(1200, lambda: cli('toggle', 'red')); print('   away', home, out)
    assert any(s and s[1] < home[1] - 16 for s in out), 'no picture of it moving left'
    assert all(s[2:] == home[2:] for s in out if s), 'it changed its size, so KDE moved it too'
    seen = [bool(s) for s in out]; assert all(seen[:seen.index(False)]) and seen[0] and not any(seen[seen.index(False):]), 'it blinked'
    assert out[-1] is None
    back = slid(1200, lambda: cli('toggle', 'red')); print('   back', back)
    assert any(s and s[1] < home[1] - 16 for s in back), 'no picture of it coming'
    assert all(s[2:] == home[2:] for s in back if s) and back[-1] == home
def t_turns_around():
    if kdekit.FLAT: return print('   skipped')
    settings(animation_ms=1500, rules=[rule('red', 'left')]); away(); hidden('red') and cli('toggle', 'red'); time.sleep(1.8); home = span('red')[1]
    cli('toggle', 'red'); time.sleep(.3); out = slid(1500, lambda: cli('toggle', 'red')); print('   turned', out)
    assert not hidden('red') and out[-1] == home and all(out)
def t_click_edge():
    settings(rules=[rule('red', 'left', touch='click')]); hide()
    edge(); time.sleep(.8); assert hidden('red'), 'hover was enough'
    click(); assert until(lambda: not hidden('red'), 3)
def t_edge_light():
    if kdekit.FLAT: return print('   skipped')
    settings(hold_ms=1500, accent='Lime', rules=[rule('red', 'left')]); hide()
    edge(); time.sleep(1.1); c = Picture().at(3, H // 2); print('   light', c); assert c[1] > 90, c
    away(); time.sleep(.5); c = Picture().at(3, H // 2); assert c[1] < 90, c
def t_shortcut():
    settings(rules=[rule('red', 'left', shortcut='<Super><Alt>F8')]); time.sleep(.5); was = hidden('red')
    keys(125, 56, 66); assert until(lambda: hidden('red') != was, 3), 'the shortcut did nothing'
def t_second_touch_raises_without_hiding():
    settings(rules=[rule('red', 'left')]); hide(); edge(); assert until(lambda: not hidden('red'), 3); time.sleep(.5); full = span('red')[0]
    move(W // 2, H - 20); away(); cli('toggle', 'nobody')
    edge(); time.sleep(.8); assert not hidden('red') and span('red')[0] >= full
def t_restarts_with_hidden_windows():
    settings(rules=[rule('red', 'left')]); hide()
    kdekit.daemon.kill(); kdekit.daemon.wait(); time.sleep(.3); begin(); assert until(lambda: 'red' in listed(), 5)
    edge(); assert until(lambda: not hidden('red'), 4)
def t_program_gone_leaves_nothing():
    settings(rules=[rule('red', 'left')]); away(); cli('toggle', 'red'); kdekit.daemon.kill(); kdekit.daemon.wait(); time.sleep(1.2)
    begin(); assert until(lambda: 'red' in listed(), 5); cli('toggle', 'red'); assert until(lambda: span('red')[0] > 1500, 3), 'it stayed invisible'
def t_rests():
    settings(rules=[rule('red', 'left')]); away(); time.sleep(1)
    ticks = lambda: sum(map(int, open(f'/proc/{kdekit.daemon.pid}/stat').read().rsplit(')', 1)[1].split()[11:13]))
    a = ticks(); time.sleep(8); used = ticks() - a; print('   ticks in 8 s:', used); assert used <= 1
def t_closed_window_is_forgotten():
    children['blue'].kill(); assert until(lambda: 'blue' not in listed(), 5)

run(globals())
