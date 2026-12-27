"""Every light on real windows and on a bar: it shows, it ends, and it leaves nothing."""
from checks import *
import gi
gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf
STYLES = ['Ripple', 'Border', 'Scan', 'Sparks', 'Dots', 'Soft', 'Comet', 'Neon', 'Aurora']
start(); until(lambda: ours()['state'] == 1); app('chat', '#202020', 700, 460)
# X11 puts it in a corner, where part of a light on its border falls out of the screen.
time.sleep(.5); js('global.t_win("chat").move_frame(true, 290, 134); 1')
def light(style, **k): return settings(**(dict(rules=[dict(id='c', app='test.chat', side='left')], animation_ms=200, hold_ms=0, glow=True, slide_minimize=True, glow_style=style, accent='Lime') | k))
def lit(): assert until(lambda: js(WAVES) > 0, 3, .01), 'no light'
WAVES = 'Main.layoutManager.uiGroup.get_children().filter(c => c.get_children().some(k => k.get_effects?.().some(e => e.constructor.$gtype.name.startsWith("WindowShelfLight")))).length'
def green(path):
    f = window('chat')
    p = GdkPixbuf.Pixbuf.new_from_file(path); data, line, n = p.get_pixels(), p.get_rowstride(), p.get_n_channels(); found = 0
    for y in range(f['y'] + 45, f['y'] + f['h'], 2):
        for x in range(f['x'], f['x'] + f['w'], 1):
            r, g, b = data[y * line + x * n:y * line + x * n + 3]; found += g > r + 25 and g > b + 25
    return found

@check
def each_light_shows_and_ends():
    errors = []
    for style in STYLES:
        light(style, animation_ms=900); time.sleep(.2); front('chat'); js('global.t_win("chat").minimize(); 1'); assert until(lambda: window('chat')['minimized'] and js(WAVES) == 0, 5), style
        move(500, 400); time.sleep(.1); js('global.t_win("chat").unminimize(); 1')
        # Its clock is held at some moments, so that a loaded machine shows the same picture.
        n, held = 0, 'global.t_w = [...Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io").stateObj._slides.values()][0]?._wave; '
        assert until(lambda: js(held + 'global.t_w ? (global.t_w._clock.pause(), true) : false'), 3, .01), style + ': no light'
        for at in (.25, .4, .55):
            js(f'global.t_w._clock.advance(Math.round(global.t_w._clock.duration * {at})); global.t_w._clock.emit("new-frame", 0); 1'); time.sleep(.15)
            path = f'/work/out/{TAG}-{style}-{at}.png'; shot(path); n = max(n, green(path))
        js('global.t_w._clock.start(); 1')
        if n < 40: errors.append((style, n))
        if not until(lambda: js(WAVES) == 0 and ours()['slides'] == 0, 6): errors.append((style, 'did not end'))
        if window('chat')['opacity'] != 255: errors.append((style, 'left transparent'))
    assert not errors, errors

@check
def turned_around_many_times():
    light('Comet', animation_ms=300)
    for i in range(16): js(f'global.t_win("chat").{"un" if i % 2 else ""}minimize(); 1'); time.sleep(.09)
    lit()
    assert until(lambda: js(WAVES) == 0 and ours()['slides'] == 0, 6); w = window('chat'); assert not w['minimized'] and w['opacity'] == 255, w

@check
def closed_in_the_middle_of_its_light():
    light('Neon'); app('gone', '#303030'); js('global.t_win("gone").minimize(); 1'); time.sleep(.8); js('global.t_win("gone").unminimize(); 1'); lit(); js('global.t_win("gone").delete(global.get_current_time()); 1')
    assert until(lambda: js(WAVES) == 0 and ours()['slides'] == 0, 5)

@check
def on_a_bar():
    settings(bars=[dict(id='b', name='Bar', side='bottom', items=[dict(kind='app', target=f'test.{n}.desktop') for n in ('mail', 'notes', 'music')], hide_ms=300)], glow_style='Neon', accent='Lime', glow=True)
    assert until(lambda: ours()['bars'] == [False], 8); move(640, 795); push(0, 9); time.sleep(.35); shot(f'/work/out/{TAG}-bar.png'); assert until(lambda: js('Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io").stateObj._bars.get("b")._wave === null'), 4)

@check
def turned_off_during_the_light():
    light('Aurora'); u = '"window-shelf@maxthemiracle.github.io"'; front('chat'); js('global.t_win("chat").minimize(); 1'); time.sleep(.7); js('global.t_win("chat").unminimize(); 1'); lit()
    js(f'Main.extensionManager.disableExtension({u}); 1'); time.sleep(.3); assert js(WAVES) == 0; assert window('chat')['opacity'] == 255

finish()
