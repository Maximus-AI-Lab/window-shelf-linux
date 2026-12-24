"""Many lights and bar appearances in a row: the memory of the desktop must level off."""
from checks import *
start(); until(lambda: ours()['state'] == 1); app('chat', '#202020', 700, 460)
settings(rules=[dict(id='c', app='test.chat', side='left')], slide_minimize=True, animation_ms=60, hold_ms=0, glow_style='Aurora', bars=[dict(id='b', name='Bar', side='bottom', background='Aurora', three_d=True, items=[dict(kind='app', target=f'test.{n}.desktop') for n in ('mail', 'notes', 'music')], hide_ms=100)])
B = 'Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io").stateObj._bars.get("b")'
def memory(): js('imports.system.gc(); 1'); time.sleep(.3); return js('Number(new TextDecoder().decode(imports.gi.GLib.file_get_contents("/proc/self/status")[1]).match(/VmRSS:\\s+(\\d+)/)[1])') // 1024
def turn(n):
    for i in range(n): js(f'global.t_win("chat").{"un" if i % 2 else ""}minimize(); {B}.{"hide" if i % 2 else "show"}(60); 1'); time.sleep(.07)
@check
def levels_off():
    turn(100); sizes = [memory()]
    for _ in range(4): turn(100); sizes.append(memory())
    print('   MB after each hundred:', sizes); assert sizes[-1] - sizes[1] < 25, sizes
finish()
