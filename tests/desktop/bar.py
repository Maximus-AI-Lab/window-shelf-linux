"""Shelf Bars on a real GNOME Shell, used with the mouse and the keyboard."""
from checks import *
NAMES = ('mail', 'notes', 'music', 'photos', 'code')
def items(*names): return [dict(kind='app', target=f'test.{n}.desktop') for n in names or NAMES]
def bar(**k): return dict(id='b', name='Dock <b>', side='bottom', items=items(), hide_ms=300) | k
BAR = 'Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io").stateObj._bars.get("b")'
def rect(what='_panel'): return js(f'(() => {{ const a = {BAR}.{what}, [x, y] = a.get_transformed_position(), [w, h] = a.get_transformed_size(); return [x, y, w, h]; }})()')
def middle(what): x, y, w, h = rect(what); return x + w / 2, y + h / 2
def shown(): return js(f'{BAR}.shown && !{BAR}._clock && {BAR}._box.visible')
def away(): return js(f'!{BAR}.shown && !{BAR}._clock && !{BAR}._box.visible')
EDGES = dict(left=((4, 400), (-9, 0)), right=((1275, 400), (9, 0)), top=((700, 4), (0, -9)), bottom=((640, 795), (0, 9)))
def set_bar(wait=True, **k):
    general = {n: k.pop(n) for n in list(k) if n in ('animation_ms', 'hold_ms', 'glow', 'accent', 'rules')}
    move(300, 300); saved = settings(bars=[bar(**k)], **general)
    if wait and k.get('auto_hide', True): assert until(away, 8), 'it stayed'
    return saved
def bring(side='bottom'): at, by = EDGES[side]; move(*at); push(*by); assert until(shown, 5), side + ' did not come'; time.sleep(.15)
def on(name): assert until(lambda: focused() == name, 3), (name, focused())
def focused(): return js('global.stage.key_focus?.name ?? global.stage.key_focus?.accessible_name ?? null')
start(); until(lambda: ours()['state'] == 1); app('other', '#2040d0', 700, 400); until(lambda: js('!!imports.gi.Shell.AppSystem.get_default().lookup_app("test.code.desktop")'))

@check
def comes_and_goes_on_every_side():
    for side in EDGES:
        set_bar(side=side); bring(side); x, y, w, h = rect(); shot(f'/work/out/{TAG}-{side}.png')
        assert len(js(f'{BAR}._buttons.map(b => b.name)')) == 5
        for b in (0, 4):
            bx, by, bw, bh = rect(f'_buttons[{b}]'); assert x <= bx and y <= by and bx + bw <= x + w + 1 and by + bh <= y + h + 1, (side, b, (bx, by, bw, bh), (x, y, w, h))
        inside = x >= 0 and y >= 0 and x + w <= 1280 and y + h <= 800; assert inside, (side, x, y, w, h)
        assert (w > h) == (side in ('top', 'bottom')), (w, h)
        time.sleep(.5); assert shown(); move(300, 300); assert until(away, 4), side + ' did not leave'

@check
def stays_under_the_pointer():
    set_bar(); bring(); move(*middle('_buttons[1]')); time.sleep(1.2); assert shown(); shot(f'/work/out/{TAG}-hover.png')
    move(300, 300); assert until(away, 4)

@check
def a_click_opens_the_app_and_the_bar_leaves():
    set_bar(); bring(); move(*middle('_buttons[0]')); time.sleep(.3); click()
    assert until(lambda: js('!!global.t_win("mail")'), 20), 'the app did not open'; assert until(away, 4)
    set_bar(); bring(); assert js(f'{BAR}._buttons.map(b => b.mark.opacity > 0)') == [True, False, False, False, False]

@check
def a_click_brings_a_hidden_window():
    set_bar(rules=[dict(id='m', app='test.mail', side='left')]); js('!!global.t_win("mail")') or app('mail', '#20a040'); js('global.t_win("mail").minimize(); 1'); time.sleep(.6)
    bring(); move(*middle('_buttons[0]')); time.sleep(.2); click()
    assert until(lambda: not window('mail')['minimized'] and window('mail')['focus'] and window('mail')['opacity'] == 255, 5), window('mail')

@check
def with_the_keyboard():
    set_bar(shortcut='<Super>k', hide_ms=100); front('other'); key('Super_L', 'k'); assert until(shown); time.sleep(.6); assert shown(), 'it left while waiting'
    on('mail app'); key('Right'); on('notes app'); key('Right'); on('music app'); key('End'); on('code app'); key('Right'); on('mail app'); key('Left'); on('code app')
    shot(f'/work/out/{TAG}-keys.png'); key('Escape'); assert until(away); assert until(lambda: window('other')['focus']), 'the focus did not go back'
    key('Super_L', 'k'); assert until(shown); on('mail app'); key('Right'); on('notes app'); key('Return'); assert until(lambda: js('!!global.t_win("notes")'), 20); assert until(away)
    assert js('Main.modalCount') == 0

@check
def a_click_outside_ends_the_keyboard():
    set_bar(shortcut='<Super>k'); key('Super_L', 'k'); assert until(shown); on('mail app'); move(300, 300); time.sleep(.2); click(); assert until(away, 4); assert js('Main.modalCount') == 0

@check
def the_menu():
    set_bar(); bring(); move(*middle('_buttons[2]')); time.sleep(.2)
    for state in (1, 0): js(f'global.t_mouse.notify_button(global.get_current_time(), imports.gi.Clutter.BUTTON_SECONDARY, {state}); 1')
    assert until(lambda: js(f'!!{BAR}._popup?.isOpen')); move(640, 500); time.sleep(1); assert shown(), 'it left with its menu open'; shot(f'/work/out/{TAG}-menu.png')
    names = js(f'{BAR}._popup._getMenuItems().map(i => i.label?.text ?? "-")'); assert names[0] == 'Open music app' and 'Second action' in names and 'Remove from this bar' in names, names
    js(f'{BAR}._popup._getMenuItems().find(i => i.label?.text === "Remove from this bar").activate(null); 1')
    left = until(lambda: (n := json.loads(service('GetSettings')[0])['bars'][0]['items']) and len(n) == 4 and n); assert [i['target'] for i in left] == [f'test.{n}.desktop' for n in ('mail', 'notes', 'photos', 'code')], left
    assert until(lambda: len(js(f'{BAR}._buttons.map(b => b.name)')) == 4); assert js('Main.modalCount') == 0

@check
def one_that_stays_keeps_its_room():
    before = js('(() => { const a = Main.layoutManager.getWorkAreaForMonitor(0); return [a.x, a.y, a.width, a.height]; })()')
    set_bar(side='left', auto_hide=False, reserve=True); assert until(shown); time.sleep(.3); x, y, w, h = rect()
    now = until(lambda: (a := js('(() => { const a = Main.layoutManager.getWorkAreaForMonitor(0); return [a.x, a.y, a.width, a.height]; })()')) != before and a); assert now and abs(now[0] - (x + w)) <= 1, (now, x, w)
    time.sleep(1); assert rect() == [x, y, w, h], ('it moved because of its own room', rect(), (x, y, w, h)); shot(f'/work/out/{TAG}-reserve.png')
    set_bar(); assert until(lambda: js('Main.layoutManager.getWorkAreaForMonitor(0).x') == before[0])

@check
def two_that_keep_their_room_stay_put():
    move(300, 300); settings(bars=[bar(side='bottom', auto_hide=False, reserve=True), bar(side='bottom', auto_hide=False, reserve=True) | dict(id='c', name='Second')]); assert until(shown); time.sleep(.8)
    where = lambda: (js('(() => { const a = Main.layoutManager.getWorkAreaForMonitor(0); return [a.x, a.y, a.width, a.height]; })()'), rect())
    a = where(); time.sleep(1.5); b = where(); assert a == b, (a, b); assert b[0][3] > 500, b
    for side in ('right', 'top'):
        set_bar(side=side, auto_hide=False, reserve=True); assert until(shown); time.sleep(.6); x, y, w, h = rect(); time.sleep(.8); assert rect() == [x, y, w, h]
        assert x + w == 1280 - 8 if side == 'right' else y < 60, (side, x, y, w, h)

@check
def looks():
    for i, k in enumerate((dict(background='Carbon fiber', gold=True, labels='below'), dict(background='Aurora', three_d=True), dict(background='Brushed metal', labels='beside', tracks=2, side='left'), dict(background='Spotlight', icon_size=72, radius=30, items=items() + [dict(kind='separator'), dict(kind='file', target='/usr', name=''), dict(kind='spacer'), dict(kind='file', target='https://example.org')]))):
        set_bar(**k); bring(k.get('side', 'bottom')); move(*middle('_buttons[1]')); time.sleep(.6); shot(f'/work/out/{TAG}-look{i}.png')

@check
def what_does_not_exist_is_left_out():
    set_bar(items=items('mail') + [dict(kind='app', target='gone.desktop'), dict(kind='file', target='/no/such/file')]); bring(); assert js(f'{BAR}._buttons.map(b => b.name)') == ['mail app', 'file']
    move(*middle('_buttons[1]')); time.sleep(.2); click(); assert until(away, 4)
    set_bar(items=[]); bring(); assert rect()[2] > 60

@check
def more_than_fit():
    set_bar(items=items() * 12); bring(); x, y, w, h = rect(); assert x >= 0 and w <= 1280; js(f'{BAR}._buttons.at(-1).grab_key_focus(); 1'); time.sleep(.3)
    bx, _, bw, _ = rect('_buttons.at(-1)'); assert bx + bw <= x + w, (bx, bw, x, w); shot(f'/work/out/{TAG}-many.png')

@check
def leaves_nothing_behind():
    set_bar(); new = 'Main.layoutManager.uiGroup.get_children().filter(c => !global.t_kept.has(c)).map(c => `${c} ${c.style_class ?? ""}`)'; settings(bars=[]); time.sleep(.5); js('global.t_kept = new Set(Main.layoutManager.uiGroup.get_children()); 1')
    for i in range(12): settings(bars=[bar(side=list(EDGES)[i % 4], reserve=i % 2 == 0, auto_hide=i % 2 == 1)])
    settings(bars=[]); assert until(lambda: ours()['bars'] == []); time.sleep(.5); extra = js(new); assert not extra, extra; assert js('Main.modalCount') == 0

@check
def rests():
    set_bar(); time.sleep(.5); pid = service_pid(); a = cpu(pid); time.sleep(4); assert cpu(pid) - a <= .02

finish()
