"""Impostors, crashes, bad data, two monitors and Ubuntu's own dock."""
import glob, signal, stat
from checks import *
DOCK = next((n for n in (os.listdir('/usr/share/gnome-shell/extensions') if os.path.isdir('/usr/share/gnome-shell/extensions') else []) if 'dock' in n), '')
O = 'Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io").stateObj'
def rule(**k): return dict(id='c', app='test.chat', side='left', shortcut='<Super>j') | k
def gone(): return until(lambda: window('chat')['minimized'])
def here(): return until(lambda: not window('chat')['minimized'] and window('chat')['opacity'] == 255)
def hide(**k):
    move(640, 400)
    if window('chat')['minimized']: js('global.t_win("chat").unminimize(); 1'); assert here()
    settings(rules=[rule(**k)], **({'animation_ms': k['animation_ms']} if 'animation_ms' in k else {})); front('chat'); key('Super_L', 'j'); assert gone()
def left(): move(4, 400); push(-9, 0)
def refused(f, *a):
    try: f(*a)
    except GLib.Error as e: return e.message
    raise AssertionError('it was accepted')

start(); until(lambda: ours()['state'] == 1)
app('other', '#2040d0', 700, 500); app('chat', '#d02020')
js('global.t_win("chat").move_to_monitor(0); global.t_win("other").move_to_monitor(0); 1'); time.sleep(.5)

@check if not CINNAMON else lambda f: f
def with_the_ubuntu_dock():
    assert js(f'Main.extensionManager.lookup("{DOCK}")?.state') == 1, 'the dock is not running'
    hide(); left(); assert here(); shot(f'/work/out/{TAG}-dock.png')

@check
def only_the_desktop_reports_events():
    for event in ('{"type":"hello","monitors":[],"windows":[],"focus":null}', '{"type":"shortcut","name":"all"}'):
        assert 'Only the desktop' in refused(service, 'Event', event)
    assert 'Internal' in refused(service, 'Wake')

@check
def fake_orders_are_ignored():
    order = json.dumps([{'type': 'hide', 'id': js('global.t_win("other").get_id()'), 'side': 'left', 'animation_ms': 0, 'visible_pixels': 0}])
    for target in (None, 'org.gnome.Shell'):
        BUS.emit_signal(target, '/io/github/MaxTheMiracle/WindowShelf', ME + '1', 'Actions', GLib.Variant('(s)', (order,)))
    BUS.flush_sync(); time.sleep(.5); assert not window('other')['minimized']

@check
def window_list_is_not_broadcast():
    heard = []; own = Gio.DBusConnection.new_for_address_sync(os.environ['DBUS_SESSION_BUS_ADDRESS'], Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    own.signal_subscribe(None, ME + '1', None, None, None, Gio.DBusSignalFlags.NONE, lambda *a: heard.append(a))
    hide(); left(); assert here(); end = time.time() + .5
    while time.time() < end: GLib.MainContext.default().iteration(False)
    assert not heard

@check
def bad_settings_change_nothing():
    settings(rules=[rule()]); before = service('GetSettings')
    for bad in ('', '[]', '{', 'null', '{"rules":[{"side":"up"}]}', '{"idle_seconds":-4}', '[' * 50000, '{"accent":"' + 'a' * 300000 + '"}'):
        refused(service, 'SetSettings', bad)
    assert service('GetSettings') == before

@check
def settings_file_is_private():
    f = os.environ['XDG_CONFIG_HOME'] + '/window-shelf'
    assert stat.S_IMODE(os.stat(f).st_mode) == 0o700 and stat.S_IMODE(os.stat(f + '/settings.json').st_mode) == 0o600

@check
def strange_titles_are_only_text():
    for t in ('<b>x</b>&amp;<span', 'a' * 50000, '\u202egnp.exe', '"];Main.panel.hide();["', '%s%n'):
        js(f'global.t_x = global.t_win("other") ?? global.t_x; {O}._link.send({{type:"window", window:{{id:4242, app:"evil", class:"", title:{json.dumps(t)}, monitor:0, minimized:false}}}}); 1')
        found = until(lambda: [w for w in json.loads(service('ListWindows')[0]) if w['id'] == 4242]); assert found and len(found[0]['title']) <= 1000
    js(f'{O}._link.send({{type:"closed", id:4242}}); 1'); assert js('[Main.panel ?? Main.panelManager.panels.find(p => p)].map(p => p.actor ?? p)[0].visible')

@check
def service_killed_with_a_window_hidden():
    hide(); old = service_pid(); os.kill(old, signal.SIGKILL)
    assert until(lambda: service_pid() != old); time.sleep(.5); assert window('chat')['minimized']; left(); assert here()

@check
def service_killed_in_the_middle_of_a_slide():
    hide(); settings(rules=[rule()], animation_ms=1500, hold_ms=0); left(); until(lambda: ours()['slides'] == 1, 3, .01)
    old = service_pid(); os.kill(old, signal.SIGKILL); assert here() and until(lambda: ours()['slides'] == 0); assert until(lambda: service_pid() != old)

@check
def turned_off_in_the_middle_of_a_slide():
    hide(); settings(rules=[rule()], animation_ms=1500, hold_ms=0); kept = 'global.t_kept = new Set(Main.layoutManager.uiGroup.get_children()); 1'; new = 'Main.layoutManager.uiGroup.get_children().filter(c => !global.t_kept.has(c)).map(c => `${c} ${c.style_class ?? ""} ${c.text ?? ""}`)'
    left(); until(lambda: ours()['slides'] == 1, 3, .01); u = '"window-shelf@maxthemiracle.github.io"'
    js(f'Main.extensionManager.disableExtension({u}); 1'); assert until(lambda: window('chat')['opacity'] == 255 and not window('chat')['minimized'])
    js(kept); js(f'Main.extensionManager.enableExtension({u}); 1'); assert until(lambda: ours()['state'] == 1 and ours()['edges'] == 2)
    js(f'Main.extensionManager.disableExtension({u}); 1'); assert until(lambda: ours()['state'] != 1); extra = js(new); assert not extra, extra
    js(f'Main.extensionManager.enableExtension({u}); 1'); assert until(lambda: ours()['state'] == 1 and ours()['edges'] == 2)
    hide(); left(); assert here()

@check
def two_monitors():
    assert len(js('Main.layoutManager.monitors.map(m => m.width)')) == 2
    # The right side of the first one continues in the second, so it uses the left.
    hide(side='right'); left(); assert here()
    # Allowed: it hides between both, cut at the border, and the pointer can cross.
    hide(side='right', inner_edges=True); move(1270, 400); time.sleep(.2); push(3, 0, 3); assert here()
    push(200, 0, 2); assert js('global.get_pointer()[0]') > 1290

@check if not CINNAMON else lambda f: f
def x11_apps():
    display = js('imports.gi.GLib.getenv("DISPLAY")'); os.environ.update(GDK_BACKEND='x11', DISPLAY=display or ':0', XAUTHORITY=glob.glob(os.environ['XDG_RUNTIME_DIR'] + '/.mutter-Xwaylandauth*')[0])
    x = app('oldapp', '#806020'); os.environ['GDK_BACKEND'] = 'wayland'
    assert js('global.t_win("oldapp").get_client_type() === imports.gi.Meta.WindowClientType.X11'); js('global.t_win("oldapp").move_to_monitor(0); 1'); assert until(lambda: window('oldapp')['monitor'] == 0), 'it did not move'; time.sleep(.5)
    w = next(w for w in json.loads(service('ListWindows')[0]) if w['title'] == 'oldapp'); print('     X11 app:', w)
    settings(rules=[dict(id='o', app=w['app'] or w['class'], side='left', shortcut='<Super>k')]); front('oldapp'); key('Super_L', 'k'); assert until(lambda: window('oldapp')['minimized']); time.sleep(.5); print('    ', window('oldapp'), [w for w in json.loads(service('ListWindows')[0]) if w['title'] == 'oldapp'])
    left(); assert until(lambda: not window('oldapp')['minimized'] and window('oldapp')['opacity'] == 255 and window('oldapp')['focus']); x.kill()

@check
def a_hundred_times():
    settings(rules=[rule()], animation_ms=40); front('chat'); time.sleep(.5); children = js('Main.layoutManager.uiGroup.get_children().map(String)')
    for i in range(50):
        js(f'{O}._link.send({{type:"shortcut", name:"rule:c"}}); 1'); assert gone(), i
        js(f'{O}._link.send({{type:"shortcut", name:"rule:c"}}); 1'); assert here(), i
    assert until(lambda: ours()['slides'] == 0 and ours()['quiet'] == 0); extra = lambda: [c for c in js("Main.layoutManager.uiGroup.get_children().map(String)") if c not in children and "dash-label" not in c]  # the dock renews its own labels
    assert until(lambda: not extra()), extra()

finish()
