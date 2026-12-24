"""The settings window on Pop!_OS, used with the mouse."""
import popkit
from popkit import *
saved = lambda: json.loads(service('GetSettings')[0])

data = os.environ['XDG_DATA_HOME'] + '/applications'
open(data + '/test.browser.desktop', 'w').write('[Desktop Entry]\nType=Application\nName=Browser\nExec=sh -c "echo $1 >> /tmp/opened" sh %u\nMimeType=x-scheme-handler/https;\n')
open(os.environ['XDG_CONFIG_HOME'] + '/mimeapps.list', 'w').write('[Default Applications]\nx-scheme-handler/https=test.browser.desktop\n')

def t_opens_and_shows_the_app():
    settings(accent='Lime', rules=[rule('red', 'left', name="Red <b>& 'co")]); opened('red')
    children['prefs'] = subprocess.Popen(['gjs', '-m', os.environ.get('PREFS', '/work/extension/window.js')], env=ENV)
    assert until(lambda: 'Window Shelf' in listed(), 20), listed(); time.sleep(2); shot(f'/work/out/{TAG}-prefs1.png')
def t_does_not_offer_itself():
    assert listed()['Window Shelf']['app'].lower() == 'io.github.maxthemiracle.windowshelf.settings'
def t_support_opens_the_page():
    move(640, 384); click()
    assert until(lambda: os.path.exists('/tmp/opened'), 6) and open('/tmp/opened').read().split() == ['https://ko-fi.com/maxthemiracle']
def t_the_shortcut_command_is_copied():
    move(640, 316); click(); time.sleep(1.2); shot(f'/work/out/{TAG}-prefs2.png')
    move(640, 316 + 55 * 3); click(); time.sleep(.8); shot(f'/work/out/{TAG}-prefs5.png')
    r = subprocess.run(['gjs', '-m', shell.HERE + '/paste.js'], env=ENV, capture_output=True, text=True, timeout=15); text = r.stdout.strip(); print('  ', r.stderr[-300:])
    assert text == "window-shelf toggle 'Red <b>& '\\''co'", text
    # It was covered by this window: the first time it comes to the front, the second it hides.
    for _ in range(2):
        assert subprocess.run(['bash', '-c', text.replace('window-shelf', '/work/bin/window-shelf', 1)], env=ENV).returncode == 0; time.sleep(.7)
    assert listed()['red']['minimized']
def t_a_switch_is_saved():
    move(640, 170); click(); time.sleep(1); shot(f'/work/out/{TAG}-prefs3.png'); move(750, 170); click(); time.sleep(1); shot(f'/work/out/{TAG}-prefs4.png')
    assert saved()['edge_light']; move(867, 298); click(); assert until(lambda: not saved()['edge_light'], 4)
run(globals())
