# Pictures of every moment, to look at. MONITORS may ask for more than one.
from shell import *
start(); until(lambda: ours()['state'] == 1)
app('other', '#2040d0', 700, 500); app('chat', '#d02020')
R=lambda **k: [dict(id='c', app='test.chat', side='left') | k]
def freeze(p):  # stops the slide at a point
    return js(f'''(() => {{ const s=[...Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io").stateObj._slides.values()][0]; if(!s?._timeline) return false; s._timeline.pause(); s._spring.value={p}; s._place(); return true; }})()''')
def go():
    js('[...Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io").stateObj._slides.values()].forEach(s=>s._timeline?.start()); 1')
print(js('imports.gi.St.Settings.get().enable_animations'))
settings(rules=R(shortcut='<Super>j'), animation_ms=1500, hold_ms=1200)
key('Super_L', 'j'); print('froze', until(lambda: freeze(.55), 3, .01)); time.sleep(.3); shot('/work/out/1-out.png'); print(window('chat'), ours()); go()
time.sleep(2.5); shot('/work/out/2-gone.png'); print(window('chat'), ours())
move(3, 400); push(-10, 0); time.sleep(.9); shot('/work/out/3-light.png')
print('froze', until(lambda: freeze(.4), 3, .01)); time.sleep(.3); print(window('chat'), ours()); shot('/work/out/4-in.png'); go(); time.sleep(2.8); shot('/work/out/5-here.png'); print(window('chat'), ours())
settings(rules=R(visible_pixels=40, side='right', shortcut='<Super>j')); key('Super_L', 'j'); time.sleep(1); shot('/work/out/6-strip.png'); print(window('chat'), ours())
