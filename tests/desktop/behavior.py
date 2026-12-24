"""The behavior on a real GNOME Shell with real windows and a virtual mouse."""
from checks import *

def rule(**k): return dict(id='c', app='test.chat', side='left', shortcut='<Super>j') | k
def reset(**k):
    move(640, 400)
    if window('chat')['minimized']: js('global.t_win("chat").unminimize(); 1')
    front('other'); time.sleep(.3)
    settings(rules=[rule(**k)]); time.sleep(.1)
def gone(name='chat', seconds=6): return until(lambda: window(name)['minimized'], seconds)
def here(name='chat', seconds=6): return until(lambda: not window(name)['minimized'] and window(name)['opacity'] == 255, seconds)
def calm(): return until(lambda: ours()['slides'] == 0 and ours()['quiet'] == 0)
def toggle(): key('Super_L', 'j')

start(); until(lambda: ours()['state'] == 1)
app('other', '#2040d0', 700, 500); app('chat', '#d02020')
# A window that is still opening would take the focus back.
until(lambda: window('chat')['focus']); time.sleep(.5)

@check
def hides_by_itself_after_losing_the_focus():
    front('other'); settings(rules=[rule()], idle_seconds=1)
    assert gone() and calm()
    assert window('other')['focus']

@check
def every_edge_brings_it_back_with_the_focus():
    for side, at, by in (('left', (4, 400), (-9, 0)), ('right', (1275, 400), (9, 0)), ('top', (700, 4), (0, -9)), ('bottom', (640, 795), (0, 9))):
        reset(side=side); front('chat'); toggle(); assert gone(), side
        move(*at); push(*by); assert here(), side
        assert window('chat')['focus'] and calm(), side

@check
def a_wrong_or_short_touch_does_nothing():
    reset(); front('chat'); toggle(); assert gone()
    move(1275, 400); push(9, 0); time.sleep(.5); assert window('chat')['minimized']
    settings(rules=[rule()], hold_ms=900); move(4, 400); push(-9, 0, 2); push(40, 0, 2); time.sleep(1.2); assert window('chat')['minimized']

@check
def second_touch_raises_without_hiding():
    reset(); front('other'); move(4, 400); push(-9, 0)
    assert until(lambda: window('chat')['focus']); assert not window('chat')['minimized']

@check
def turning_around_half_way():
    reset(); settings(rules=[rule()], animation_ms=1200, hold_ms=0); front('chat'); toggle(); assert gone()
    time.sleep(.2); move(4, 400); push(-9, 0); assert here(seconds=8) and calm()
    front('chat'); toggle(); toggle(); toggle(); assert gone() and calm() and window('chat')['opacity'] == 255

@check
def strip_stays_visible_and_answers_to_a_click():
    reset(side='right', visible_pixels=40); front('chat'); toggle(); assert gone(); time.sleep(.6)
    assert ours()['slides'] == 1
    move(1262, 420); time.sleep(.2); click(); assert here() and calm()

@check
def window_minimized_by_hand_answers_too():
    reset(); js('global.t_win("chat").minimize(); 1'); assert gone(); time.sleep(.3); move(4, 400); push(-9, 0); assert here()

@check
def dock_and_alt_tab_still_bring_it():
    reset(); front('chat'); toggle(); assert gone(); js('Main.activateWindow(global.t_win("chat")); 1'); assert here() and calm()

@check
def closing_another_window_does_not_bring_it():
    reset(); front('chat'); toggle(); assert gone()
    extra = app('extra', '#20a040'); js('global.t_win("extra").delete(global.display.get_current_time_roundtrip()); 1')
    assert until(lambda: not js('!!global.t_win("extra")')); time.sleep(.6); assert window('chat')['minimized']; extra.wait(5)

@check
def two_at_one_edge_offer_previews():
    reset(); app('mail', '#20a040'); two = [rule(), dict(id='m', app='test.mail', side='left', shortcut='<Super>k')]
    settings(rules=two); front('chat'); toggle(); assert gone(); front('mail'); key('Super_L', 'k'); assert gone('mail')
    move(4, 400); push(-9, 0); assert until(lambda: ours()['previews']); time.sleep(.3); shot(f'/work/out/{TAG}-previews.png')
    x, y = js('''(() => { const b = Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io").stateObj._previews._box.get_child_at_index(0); const [x, y] = b.get_transformed_position(); return [x + b.width / 2, y + b.height / 2]; })()''')
    move(x, y); time.sleep(.2); click(); assert until(lambda: not window('chat')['minimized'] or not window('mail')['minimized'])
    assert window('chat')['minimized'] != window('mail')['minimized'] and until(lambda: not ours()['previews'])
    move(640, 400); time.sleep(.2); move(4, 400); push(-9, 0); assert until(lambda: not window('chat')['minimized'] and not window('mail')['minimized'])

@check
def closing_the_app_in_the_middle_of_a_slide():
    extra = app('extra', '#a020a0'); settings(rules=[dict(id='e', app='test.extra', side='top', shortcut='<Super>e')], animation_ms=1500)
    front('extra'); key('Super_L', 'e'); until(lambda: ours()['slides'] == 1); extra.kill(); assert until(lambda: ours()['slides'] == 0)
    assert until(lambda: not js('!!global.t_win("extra")'))

@check
def fullscreen_is_left_alone():
    reset(); front('chat'); toggle(); assert gone(); js('global.t_win("other").make_fullscreen(); 1')
    assert until(lambda: js('global.display.get_monitor_in_fullscreen(0)')); move(4, 400); push(-9, 0); time.sleep(.6); assert window('chat')['minimized']
    js('global.t_win("other").unmake_fullscreen(); 1'); assert until(lambda: not js('global.display.get_monitor_in_fullscreen(0)'))
    push(-9, 0); assert here()

@check
def slide_minimize_works_for_any_window():
    settings(rules=[], slide_minimize=True, animation_ms=900); front('other'); js('global.t_win("other").minimize(); 1')
    assert until(lambda: ours()['slides'] == 1, 3, .01) and calm(); js('global.t_win("other").unminimize(); 1'); assert here('other') and calm()

@check
def rests_without_using_the_processor():
    settings(rules=[rule()]); assert calm(); time.sleep(2)
    pid = service_pid(); before = cpu(pid); time.sleep(8); used = cpu(pid) - before
    assert used <= .01, f'{used} s in 8 s'

finish()
