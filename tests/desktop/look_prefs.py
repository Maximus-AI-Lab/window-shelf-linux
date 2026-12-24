"""The looks of the settings window, one by one."""
from checks import *
start(); until(lambda: ours()['state'] == 1); settings()
# A browser that writes down what it was asked to open.
data = os.environ['XDG_DATA_HOME'] + '/applications'
open(data + '/test.browser.desktop', 'w').write('[Desktop Entry]\nType=Application\nName=Browser\nExec=sh -c "echo $1 >> /tmp/opened" sh %u\nMimeType=x-scheme-handler/https;\n')
open(os.environ['XDG_CONFIG_HOME'] + '/mimeapps.list', 'w').write('[Default Applications]\nx-scheme-handler/https=test.browser.desktop\n')
p = subprocess.Popen(['gjs', '-m', '/work/tests/desktop/look_prefs.js'], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
steps = {}
for line in p.stdout:
    if line.startswith('STEP '):
        name, value = json.loads(line[5:]); steps[name] = value
        if name.startswith('look ') or name in ('changed', 'back', 'support'): shot(f'/work/out/{TAG}-{name.replace(" ", "-")}.png')
errors = [l for l in p.stderr.read().splitlines() if ('WARNING' in l or 'CRITICAL' in l or 'Error' in l) and 'GITypeInfo' not in l and 'portal' not in l]

@check
def finishes(): assert 'end' in steps, steps.get('error', list(steps))
@check
def opens_on_the_apps(): assert steps['first'] == 'Apps', steps['first']
@check
def support_opens_the_page(): assert open('/tmp/opened').read().split() == ['https://ko-fi.com/maxthemiracle']
@check
def follows_the_desktop_at_first(): assert steps['light'] is False
@check
def all_twelve_read_well(): assert len(steps['contrast']) == 12 and min(steps['contrast'].values()) >= 4.5, steps['contrast']
@check
def a_look_brings_its_color(): assert (steps['kept']['look'], steps['kept']['accent'], steps['kept']['look_background']) == ('Studio mint', 'Mint', 'Auto'), steps['kept']
@check
def every_choice_is_saved():
    s, on = steps['changed']; assert (s['look_background'], s['glow_style'], s['accent'], s['edge_light'], s['glow'], on) == ('Spotlight', 'Neon', 'Orange', False, False, False), s
@check
def goes_back_to_the_desktop(): assert steps['back'] == ['System', False, False], steps['back']
@check
def without_warnings(): assert not errors, errors[:6]

finish()
