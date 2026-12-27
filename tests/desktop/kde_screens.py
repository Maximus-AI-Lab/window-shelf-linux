"""KDE with two monitors (SCREENS=2), side by side, and an app that takes the whole screen."""
from kdekit import *
def script(code):
    open('/tmp/s.js', 'w').write(code); n = dbus('org.kde.KWin', '/Scripting', 'org.kde.kwin.Scripting', 'loadScript', GLib.Variant('(ss)', ('/tmp/s.js', 's%d' % time.monotonic_ns())))[0]
    dbus('org.kde.KWin', f'/Scripting/Script{n}', 'org.kde.kwin.Script', 'run'); time.sleep(.4)
def on(window, what): script('for (const w of workspace.stackingOrder) if (w.caption === "%s") { %s }' % (window, what))
def to(monitor): on('red', 'workspace.sendClientToScreen(w, workspace.screens[%d]);' % monitor); assert until(lambda: listed()['red']['monitor'] == monitor, 3), listed()['red']
def t_each_monitor_has_its_edges():
    settings(); opened('red'); time.sleep(.6); to(1); settings(rules=[rule('red', 'right')]); hide()
    edge('right'); time.sleep(.6); assert hidden('red'), 'the edge of the other monitor brought it'
    away(); [move(x, H // 2) for x in (W - 1, W + 300, W + 500, 2 * W - 1)]  # KDE holds the pointer a little between two monitors
    assert until(lambda: not hidden('red'), 3), 'its own edge did not'
    assert listed()['red']['monitor'] == 1
def t_nothing_hides_between_two_monitors():
    to(0); settings(rules=[rule('red', 'right')]); hide()  # there is a monitor to its right, so it waits at the left
    edge('right'); time.sleep(.6); assert hidden('red'); edge('left'); assert until(lambda: not hidden('red'), 3)
def t_unless_it_is_allowed():
    settings(rules=[rule('red', 'right', inner_edges=True)]); hide(); edge('right'); assert until(lambda: not hidden('red'), 3)
def t_a_full_screen_app_keeps_its_screen():
    settings(rules=[rule('red', 'left')]); hide(); opened('blue'); on('blue', 'workspace.sendClientToScreen(w, workspace.screens[0]);')
    on('blue', 'workspace.activeWindow = w; w.fullScreen = true;'); edge(); time.sleep(.8); assert hidden('red'), 'it came over the full screen app'
    on('blue', 'w.fullScreen = false;'); edge(); assert until(lambda: not hidden('red'), 3)
run(globals())
