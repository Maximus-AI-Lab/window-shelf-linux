"""Shelf Bars, previews, the strip that stays in sight and the lights on KDE, used with the mouse and the keyboard."""
import kdekit
from kdekit import *
NAMES = ('mail', 'notes', 'music', 'photos', 'code'); APPS = os.environ['HOME'] + '/.local/share/applications'; os.makedirs(APPS, exist_ok=True)
TINT = dict(mail='#20a040', notes='#c0a020', music='#8040c0', photos='#2080c0', code='#404860')
def app_file(name, icon=None):
    if not icon:
        icon = f'/tmp/{name}.svg'; open(icon, 'w').write(f'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64" fill="{TINT[name]}"/></svg>')
    open(f'{APPS}/test.{name}.desktop', 'w').write(f'[Desktop Entry]\nType=Application\nName={name} app\nIcon={icon}\nExec=gjs -m {HERE}/app.js test.{name} {TINT[name]}\nActions=second;\n[Desktop Action second]\nName=Second action\nExec=touch /tmp/second-action\n')
for n in NAMES: app_file(n)

# KWin answers questions about its own windows only from a script, which calls back here.
answers = []
def called(_c, _s, _p, _i, _m, args, call): answers.append(json.loads(args.unpack()[0])); call.return_value(None)
bus.register_object('/t', Gio.DBusNodeInfo.new_for_xml('<node><interface name="t.t"><method name="Say"><arg type="s" direction="in"/></method></interface></node>').interfaces[0], called, None, None)
def kwin(code):
    answers.clear(); open('/tmp/q.js', 'w').write(f'callDBus("{bus.get_unique_name()}", "/t", "t.t", "Say", JSON.stringify((() => {{ {code} }})()));')
    name = 'q%d' % time.monotonic_ns(); n = dbus('org.kde.KWin', '/Scripting', 'org.kde.kwin.Scripting', 'loadScript', GLib.Variant('(ss)', ('/tmp/q.js', name)))[0]
    dbus('org.kde.KWin', f'/Scripting/Script{n}', 'org.kde.kwin.Script', 'run'); end = time.time() + 5
    while not answers and time.time() < end: GLib.MainContext.default().iteration(False); time.sleep(.005)
    dbus('org.kde.KWin', '/Scripting', 'org.kde.kwin.Scripting', 'unloadScript', GLib.Variant('(s)', (name,))); assert answers, 'KWin did not answer'; return answers[0]
def ours(): return {c: (x, y, w, h) for c, x, y, w, h in kwin('return workspace.windowList().filter(w => w.caption.startsWith("window-shelf") && !w.deleted).map(w => [w.caption, w.x, w.y, w.width, w.height]);')}
def area(): return kwin('const a = workspace.clientArea(KWin.MaximizeArea, workspace.screens[0], workspace.currentDesktop); return [a.x, a.y, a.width, a.height];')
def active(): return kwin('return workspace.activeWindow?.caption ?? null;')

def items(*names): return [dict(kind='app', target=f'test.{n}.desktop') for n in names or NAMES]
def bar(**k): return dict(id='b', name='Dock <b>', side='bottom', items=items(), hide_ms=300) | k
def rect():
    found = [r for c, r in ours().items() if c.startswith('window-shelf-slide bar-') and not c.endswith('halo')]; return found[0] if found else None
def shown(): return rect()
def gone(): return not rect()
def cell(i, side='bottom', size=40):
    """The middle of an icon, for bars with the usual sizes."""
    x, y, w, h = rect(); at = 8 + i * (size + 12 + 8) + (size + 12) // 2
    return (x + (8 if side == 'left' else 0) + 34, y + at) if side in ('left', 'right') else (x + at, y + (8 if side == 'top' else 0) + 34)
def set_bar(wait=True, **k):
    general = {n: k.pop(n) for n in list(k) if n in ('animation_ms', 'hold_ms', 'glow', 'glow_style', 'accent', 'rules', 'motion')}
    away(); saved = settings(bars=[bar(**k)], **dict(dict(animation_ms=200), **general))
    if wait and k.get('auto_hide', True): time.sleep(.3); assert until(gone, 8), 'it stayed'
    return saved
def bring(side='bottom'): edge(side); assert until(shown, 5), side + ' did not come'; time.sleep(.6)
def rest(): move(300, 300)
def shot(name):
    if not kdekit.FLAT: Picture().save(f'{TAG}-{name}')
def right(): kdekit.hand.button(1, 0x111); time.sleep(.04); kdekit.hand.button(0, 0x111); time.sleep(.1)
def kdekit_away(): move(300, 300); time.sleep(.25)
kdekit.away = away = kdekit_away
def need(*names):
    for n in names:
        if n not in listed():
            kdekit.children[n] = subprocess.Popen(['gjs', '-m', HERE + '/app.js', 'test.' + n, TINT[n]], env=dict(os.environ, GDK_BACKEND='wayland'), stderr=subprocess.DEVNULL)
            assert until(lambda: n in listed(), 20), n; time.sleep(.4)
LEFT, RIGHT, ENTER, ESC, END, UP, DOWN = 105, 106, 28, 1, 107, 103, 108

def t_comes_and_goes_on_every_side():
    settings(); opened('blue')
    for side in ('left', 'right', 'top', 'bottom'):
        set_bar(side=side); bring(side); x, y, w, h = rect(); shot('side-' + side)
        assert (w > h) == (side in ('top', 'bottom')) and x >= 0 and y >= 0 and x + w <= W and y + h <= H, (side, x, y, w, h)
        assert max(w, h) == 5 * 52 + 6 * 8 and min(w, h) == 52 + 24, (side, w, h)
        time.sleep(.5); assert shown(), 'it left alone'; rest(); assert until(gone, 4), side + ' did not leave'
def t_its_icons_are_there():
    if kdekit.FLAT: return print('   skipped')
    set_bar(); bring(); p = Picture()
    for i, n in enumerate(NAMES):
        x, y = cell(i); want = tuple(int(TINT[n][k:k + 2], 16) for k in (1, 3, 5)); got = p.at(int(x), int(y)); assert all(abs(a - b) < 24 for a, b in zip(got, want)), (n, got, want)
def t_stays_under_the_pointer():
    set_bar(); bring(); move(*cell(1)); time.sleep(1.2); assert shown(); shot('hover'); assert 'window-shelf-tip' in ours(), 'no name'
    rest(); assert until(gone, 4); assert 'window-shelf-tip' not in ours()
def t_a_click_opens_the_app_and_the_bar_leaves():
    set_bar(); bring(); move(*cell(0)); time.sleep(.2); click(); assert until(lambda: 'mail' in listed(), 20), 'the app did not open'; assert until(gone, 4)
    assert until(lambda: active() == 'mail', 3), active()
def t_a_click_brings_the_open_app():
    if 'red' not in listed(): opened('red')
    kwin('workspace.activeWindow = workspace.windowList().find(w => w.caption === "red"); return 1'); assert active() == 'red'
    set_bar(); bring(); shot('mark'); move(*cell(0)); time.sleep(.2); click(); assert until(lambda: active() == 'mail', 3), active(); assert len([t for t in listed() if t == 'mail']) == 1
def t_a_click_brings_a_hidden_window():
    need('mail')
    for rules in ([dict(id='m', app='test.mail', side='left')], []):
        set_bar(rules=rules); kwin('workspace.windowList().find(w => w.caption === "mail").minimized = true; return 1'); time.sleep(.5); assert hidden('mail')
        bring(); move(*cell(0)); time.sleep(.2); click(); assert until(lambda: not hidden('mail') and active() == 'mail', 4), (rules, active())
def t_with_the_keyboard():
    need('mail'); set_bar(shortcut='<Super><Alt>F7', hide_ms=100); time.sleep(.4); keys(125, 56, 65); assert until(shown, 3), 'the shortcut did nothing'; time.sleep(1); assert shown(), 'it left while waiting'
    shot('keys'); keys(RIGHT); time.sleep(.1); keys(ESC); assert until(gone, 3); assert until(lambda: active() == 'mail', 3), ('the focus did not go back', active())
    keys(125, 56, 65); assert until(shown, 3); time.sleep(.5); keys(END); time.sleep(.05); keys(LEFT); time.sleep(.05); keys(LEFT); time.sleep(.05); keys(LEFT); time.sleep(.05); keys(ENTER)
    assert until(lambda: 'notes' in listed(), 20), 'Enter did not open the one that was chosen'; assert until(gone, 3)
def t_a_click_outside_ends_the_keyboard():
    set_bar(shortcut='<Super><Alt>F7'); time.sleep(.4); keys(125, 56, 65); assert until(shown, 3); time.sleep(.5); print(ours()) if os.environ.get('TRACE') else 0; move(640, 300); click(); assert until(gone, 4), ours()
    assert 'window-shelf-catcher' not in ours()
    keys(125, 56, 65); assert until(shown, 3); time.sleep(.6); move(*cell(1)); time.sleep(.1); click(); assert until(lambda: active() == 'notes', 4), 'a click on the bar was lost'
def t_the_menu():
    set_bar(); bring(); move(*cell(2)); time.sleep(.2); right(); assert until(lambda: 'window-shelf-menu' in ours(), 3); move(640, 300); time.sleep(1); assert shown(), 'it left with its menu open'; shot('menu')
    click(); assert until(lambda: 'window-shelf-menu' not in ours(), 3); assert until(gone, 4)
    set_bar(shortcut='<Super><Alt>F7'); time.sleep(.4); keys(125, 56, 65); assert until(shown, 3); time.sleep(.5); keys(127); assert until(lambda: 'window-shelf-menu' in ours(), 3), 'no menu with the keyboard'
    for _ in range(3): keys(DOWN); time.sleep(.05)
    keys(ENTER); assert until(lambda: os.path.exists('/tmp/second-action'), 10), 'the action of the app did not run'
    time.sleep(.5); keys(125, 56, 65); assert until(shown, 3); time.sleep(.5); keys(127); time.sleep(.3)
    keys(UP); time.sleep(.05); keys(UP); time.sleep(.05); keys(ENTER)
    left = until(lambda: (n := json.loads(service('GetSettings')[0])['bars'][0]['items']) and len(n) == 4 and n, 5); assert left and left[0]['target'] == 'test.notes.desktop', left
def t_one_that_stays_keeps_its_room():
    before = area(); set_bar(side='left', auto_hide=False, reserve=True); assert until(shown, 5); now = until(lambda: (a := area()) != before and a, 4); x, y, w, h = rect()
    assert now and abs(now[0] - (x + w)) <= 1, (before, now, rect()); time.sleep(1); assert rect() == (x, y, w, h), 'it moved because of its own room'; shot('room')
    set_bar(); assert until(lambda: area() == before, 4), area()
def t_two_that_keep_their_room_stay_put():
    rest(); settings(bars=[bar(auto_hide=False, reserve=True), bar(auto_hide=False, reserve=True, id='c')]); time.sleep(1.5); a = (area(), ours()); time.sleep(1.5); b = (area(), ours()); assert a == b, (a, b); assert b[0][3] > 500, b[0]
def t_a_full_screen_app_covers_one_that_stays():
    need('mail'); set_bar(auto_hide=False); assert until(shown, 5); kwin('const w = workspace.windowList().find(w => w.caption === "mail"); workspace.activeWindow = w; w.fullScreen = true; return 1'); assert until(gone, 3), 'over a full screen app'
    kwin('workspace.windowList().find(w => w.caption === "mail").fullScreen = false; return 1'); assert until(shown, 3)
def t_looks():
    more = [dict(kind='separator'), dict(kind='file', target='/usr', name=''), dict(kind='spacer'), dict(kind='file', target='https://example.org')]
    for i, k in enumerate((dict(background='Carbon fiber', gold=True, labels='below'), dict(background='Aurora', three_d=True), dict(background='Brushed metal', labels='beside', tracks=2, side='left'), dict(background='Spotlight', icon_size=72, radius=30, items=items() + more), dict(background='Horizon', accent='Violet'), dict(background='Side glow', accent='Gold'))):
        set_bar(**k); bring(k.get('side', 'bottom')); x, y, w, h = rect(); move(x + 90, y + 36); time.sleep(.7); shot(f'look{i}'); assert shown()
def t_what_does_not_exist_is_left_out():
    set_bar(items=items('mail') + [dict(kind='app', target='gone.desktop'), dict(kind='file', target='/usr')]); bring(); assert rect()[2] == 2 * 52 + 3 * 8, rect()
    app_file('gone', '/tmp/mail.svg') if 'gone' in TINT else TINT.update(gone='#ff00ff') or app_file('gone')
    os.rename(f'{APPS}/test.gone.desktop', f'{APPS}/gone.desktop'); rest(); assert until(gone, 4); bring(); assert until(lambda: rect() and rect()[2] == 3 * 52 + 4 * 8, 4), ('one that was installed did not appear', rect())
    set_bar(items=[]); bring(); assert rect()[2] > 60
def t_more_than_fit():
    set_bar(items=items() * 12); bring(); x, y, w, h = rect(); assert x >= 0 and w <= W, rect(); shot('many')
def t_previews():
    need('mail', 'notes'); rules = [dict(id=n, app='test.' + n, side='left') for n in ('mail', 'notes')]; away(); settings(rules=rules, animation_ms=200)
    for n in ('mail', 'notes'): kwin(f'workspace.windowList().find(w => w.caption === "{n}").minimized = true; return 1')
    time.sleep(.6); edge('left'); found = until(lambda: ours().get('window-shelf-previews'), 4); assert found, 'no previews'; time.sleep(.5); shot('previews'); x, y, w, h = found
    move(x + w // 2, y + h // 4); time.sleep(.2); click(); assert until(lambda: 1 == sum(hidden(n) for n in ('mail', 'notes')), 4), 'none came'; assert until(lambda: 'window-shelf-previews' not in ours(), 2)
    kwin('for (const n of ["mail", "notes"]) workspace.windowList().find(w => w.caption === n).minimized = true; return 1'); time.sleep(.6); edge('left'); assert until(lambda: 'window-shelf-previews' in ours(), 4); away(); assert until(lambda: 'window-shelf-previews' not in ours(), 6), 'they stayed'
    settings(); [kwin(f'workspace.windowList().find(w => w.caption === "{n}").minimized = false; return 1') for n in ('mail', 'notes')]
def t_a_strip_stays_in_sight():
    if 'red' not in listed(): opened('red')
    settings(animation_ms=300, rules=[rule('red', 'left', visible_pixels=40)]); hidden('red') or hide(); found = until(lambda: next((r for c, r in ours().items() if c.startswith('window-shelf-rest')), None), 3); assert found and found[0] == 0 and found[2] == 40, found
    if not kdekit.FLAT: n, box = span('red'); assert n and box[1] < 44, box; shot('strip')
    move(20, found[1] + found[3] // 2); click(); assert until(lambda: not hidden('red'), 4); time.sleep(.5); assert not any(c.startswith('window-shelf-rest') for c in ours())
def t_every_light():
    if kdekit.FLAT: return print('   skipped')
    if 'blue' not in listed(): opened('blue')
    for style in ('Around', 'Ripple', 'Border', 'Scan', 'Sparks', 'Dots', 'Soft', 'Comet', 'Neon', 'Aurora'):
        set_bar(glow_style=style, accent='Gold', animation_ms=700, rules=[rule('blue', 'left')]); cli('toggle', 'blue'); until(lambda: hidden('blue'), 1.5); hide('blue');  # the first time it may only come to the front
        time.sleep(1.4);  # until the light of hiding it is over
        cli('toggle', 'blue'); time.sleep(.2); p = Picture(); p.save(f'{TAG}-light-{style}')
        time.sleep(1.6); q = Picture(); assert not hidden('blue'); gold = lambda i: sum(c[0] > 25 and c[1] > 18 and (c[2] > 150 or c[2] < c[1]) and c[0] < 235 for y in range(100, 700, 3) for x in range(0, 1280, 3) for c in [i.at(x, y)]); now = gold(q); changed = gold(p) - now; time.sleep(.3); assert gold(Picture()) == now, 'light that stayed'; print('   ', style, changed); assert changed > 25, style
        assert not any(c.startswith('window-shelf-slide') for c in ours()), ('something stayed', ours())
        bring(); rest(); assert until(gone, 5)
def t_two_monitors():
    if os.environ.get('SCREENS') != '2': return print('   skipped')
    for side in ('left', 'right', 'bottom'):
        away(); settings(bars=[bar(side=side, monitor=2)], animation_ms=250); time.sleep(1); x, y = dict(left=(W, H // 2), right=(2 * W - 1, H // 2), bottom=(W + W // 2, H - 1))[side]
        for at in (W - 1, W + 300, W + 500): hand_move(at, 300)
        hand_move(x, y); hand_move(x, y - 1); found = until(shown, 4); assert found, side; time.sleep(.6); a = rect(); shot('second-' + side); assert a[0] >= W and a[0] + a[2] <= 2 * W, a
        hand_move(W + 500, 300); assert until(gone, 4), side
    away(); settings(bars=[bar(side='left', monitor=2, auto_hide=False, reserve=True)]); assert until(shown, 4); time.sleep(1)
    a = kwin('return workspace.screens.map(s => { const a = workspace.clientArea(KWin.MaximizeArea, s, workspace.currentDesktop); return [a.x, a.width]; });'); assert a[0] == [0, W] and a[1][0] > W + 60, a
def hand_move(x, y): kdekit.hand.move(x, y); time.sleep(.08)
def t_leaves_nothing_behind():
    settings(); time.sleep(.5)
    for i in range(12): settings(bars=[bar(side=('left', 'right', 'top', 'bottom')[i % 4], reserve=i % 2 == 0, auto_hide=i % 2 == 1)])
    settings(); time.sleep(1); left = [c for c in ours() if c != 'window-shelf-bell {}' and not c.startswith('window-shelf-bell')]; assert not left, left; assert area() == [0, 0, W, H], area()
def t_rests():
    set_bar(); time.sleep(1); ticks = lambda: sum(map(int, open(f'/proc/{kdekit.daemon.pid}/stat').read().rsplit(')', 1)[1].split()[11:13])); a = ticks(); time.sleep(6); assert ticks() - a <= 1
run(globals())
