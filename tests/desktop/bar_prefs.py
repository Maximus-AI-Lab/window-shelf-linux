"""The Shelf Bar pages of the settings: real buttons, and what the service keeps."""
from checks import *
start(); until(lambda: ours()['state'] == 1); settings(bars=[])
until(lambda: js('!!imports.gi.Shell.AppSystem.get_default().lookup_app("test.code.desktop")'))
p = subprocess.Popen(['gjs', '-m', '/work/tests/desktop/bar_prefs.js'], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
steps = {}
for line in p.stdout:
    if line.startswith('STEP '):
        name, value = json.loads(line[5:]); steps[name] = value; shot(f'/work/out/{TAG}-{name.replace(" ", "-")}.png')
warnings = [l for l in p.stderr.read().splitlines() if 'WARNING' in l or 'CRITICAL' in l or 'Error' in l]
names = lambda step: [i['target'].removeprefix('test.').removesuffix('.desktop') or i['kind'] for i in steps[step][0]['items']]

@check
def finishes(): assert 'end' in steps, steps.get('error', steps.keys())
@check
def adds_a_bar(): assert len(steps['added']) == 1 and steps['added'][0]['name'] == 'Shelf Bar' and steps['added'][0]['items'] == [], steps['added']
@check
def adds_and_searches_apps(): assert names('items') == ['mail', 'notes', 'photos', 'separator'], names('items')
@check
def orders_and_removes(): assert names('ordered') == ['photos', 'notes', 'separator'], names('ordered')
@check
def keeps_the_look():
    b = steps['look'][0]; want = dict(name='Dock <b>& me', side='left', background='Carbon fiber', gold=True, labels='below', icon_size=48, auto_hide=False, reserve=True); assert {k: b[k] for k in want} == want, b
@check
def a_bar_that_hides_keeps_no_room(): assert steps['hides'][0]['auto_hide'] and not steps['hides'][0]['reserve']
@check
def does_not_bring_back_what_was_removed_on_the_bar(): b = steps['removed elsewhere'][0]; assert names('removed elsewhere') == ['notes', 'separator'] and b['icon_size'] == 52, b
@check
def removes_the_bar(): assert steps['gone'] == []
@check
def without_warnings(): assert not [w for w in warnings if 'GITypeInfo' not in w and 'portal' not in w], warnings[:6]

finish()
