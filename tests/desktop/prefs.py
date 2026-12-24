"""Opens the settings window from the program's own launcher command, uses it, and takes pictures."""
from checks import *
start(); until(lambda: ours()['state'] == 1); app('chat', '#d02020')
settings(rules=[dict(id='c', app='test.chat', name='Chat <b>& co', side='left', shortcut='<Super>j')])
W = 'global.get_window_actors().map(a => a.meta_window).find(w => (w.get_wm_class() ?? "").includes("Extensions") || (w.get_title() ?? "") === "Window Shelf")'
def tab(n): key('Tab') if n == 1 else [key('Tab') for _ in range(n)]

@check
def opens_from_the_launcher():
    r = subprocess.run(['/work/bin/window-shelf', 'settings'], capture_output=True, text=True, timeout=30); assert r.returncode == 0, r.stderr
    assert until(lambda: js(f'!!({W})'), 30); time.sleep(1.5); js(f'{W}.move_resize_frame(true, 280, 40, 720, 740); 1'); time.sleep(1.5); shot(f'/work/out/{TAG}-prefs1.png')

@check
def adding_an_app():
    app('mail', '#20a040'); js(f'{W}.activate(global.display.get_current_time_roundtrip()); 1'); time.sleep(.5)
    move(450, 62); time.sleep(.2); click(); time.sleep(.8); move(862, 140); time.sleep(.2); click(); time.sleep(1.2); shot(f'/work/out/{TAG}-prefs5.png')
    move(640, 300); time.sleep(.2); click(); found = until(lambda: [r for r in json.loads(service('GetSettings')[0])['rules'] if 'mail' in r['app']]); time.sleep(1); shot(f'/work/out/{TAG}-prefs6.png'); assert found, service('GetSettings')

finish()
