# Pictures for the product page, with invented windows. MONITORS="--virtual-monitor 1920x1080"
from shell import *
start(); until(lambda: ours()['state'] == 1)
for k, v in (('picture-uri', ''), ('picture-uri-dark', ''), ('picture-options', 'none'), ('color-shading-type', 'vertical'), ('primary-color', '#1b2740'), ('secondary-color', '#5b3a63')):
    subprocess.run(['gsettings', 'set', 'org.gnome.desktop.background', k, v])
subprocess.run(['gsettings', 'set', 'org.gnome.desktop.interface', 'color-scheme', 'prefer-dark'])
S = 'Main.extensionManager.lookup("window-shelf@maxthemiracle.github.io").stateObj'
def place(title, x, y):
    assert until(lambda: js(f'!!global.t_win("{title}")'), 25), title
    time.sleep(.5); js(f'global.t_win("{title}").move_frame(true, {x}, {y}); 1')
def freeze(p):
    return js(f'(() => {{ const s = [...{S}._slides.values()][0]; if (!s?._timeline) return false; s._timeline.pause(); s._spring.value = {p}; s._place(); return true; }})()')
for kind, title, x, y in (('notes', 'Notes', 1010, 120), ('music', 'Music', 1130, 500), ('chat', 'Team chat', 60, 190)):
    subprocess.Popen(['gjs', '-m', HERE + '/store_app.js', kind]); place(title, x, y)
items = [dict(kind='app', target=f'test.{n}.desktop') for n in ('mail', 'notes', 'music', 'photos', 'code')]
bar = dict(id='b', name='Bar', side='bottom', background='Carbon fiber', three_d=True, hide_ms=60000, items=items)
settings(bars=[bar], accent='Gold', glow_style='Neon'); time.sleep(1)
js(f'{S}._bars.get("b").show(200); 1'); time.sleep(1.2); move(978, 1056); time.sleep(1.2); shot(f"/work/out/{os.environ['TAG']}-1.png")
settings(bars=[], rules=[dict(id='c', app='store.chat', side='left', shortcut='<Super>j')], accent='Gold', glow_style='Around', animation_ms=1500)
move(700, 900); key('Super_L', 'j'); print('froze', until(lambda: freeze(.4), 3, .01)); time.sleep(.4); shot(f"/work/out/{os.environ['TAG']}-2.png")
js(f'[...{S}._slides.values()].forEach(s => s._timeline?.start()); 1'); time.sleep(2)
settings(accent='Gold', look='Carbon gold')
subprocess.Popen(['gjs', '-m', '/work/extension/window.js'], env=dict(os.environ, XDG_CURRENT_DESKTOP='ubuntu:GNOME'))
place('Window Shelf', 180, 130); time.sleep(1); w = window('Window Shelf'); print(w)
move(w['x'] + w['w'] * 544 // 720, w['y'] + 24); click(); time.sleep(1); move(w['x'] + 30, w['y'] + w['h'] - 30); time.sleep(.5); shot(f"/work/out/{os.environ['TAG']}-3.png")
