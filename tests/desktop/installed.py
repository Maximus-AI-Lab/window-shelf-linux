"""From the real package, as a person would: installed, log in, press the icon."""
from checks import *
launch = lambda: subprocess.run(['/usr/bin/window-shelf', 'settings'], capture_output=True, text=True, timeout=40)
start()

@check
def before_logging_in_again_it_says_so():
    if os.path.exists('/usr/share/gnome-shell/extensions/window-shelf@maxthemiracle.github.io'): return
    r = subprocess.run(['/work/bin/window-shelf', 'settings'], capture_output=True, text=True, timeout=40); assert r.returncode == 1 and ('missing' if CINNAMON else 'Log out') in r.stderr, r

@check
def the_icon_turns_it_on_and_it_works():
    if not os.path.exists('/usr/bin/window-shelf'): return
    assert ours()['state'] != 1, 'it was already on'
    if CINNAMON: children = subprocess.Popen(['/usr/bin/window-shelf', 'settings'])  # it becomes the window
    else: r = launch(); assert r.returncode == 0, r.stderr
    assert until(lambda: ours()['state'] == 1)
    assert until(lambda: js('global.get_window_actors().length') > 0, 30); time.sleep(1); shot(f'/work/out/{TAG}-installed.png')
    app('chat', '#d02020'); settings(rules=[dict(id='c', app='test.chat', side='left', shortcut='<Super>j')]); front('chat'); key('Super_L', 'j')
    assert until(lambda: window('chat')['minimized']); move(4, 400); push(-9, 0); assert until(lambda: not window('chat')['minimized'])
    assert open(f'/proc/{service_pid()}/cmdline').read().startswith('/usr/bin/window-shelf')

finish()
