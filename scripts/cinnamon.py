#!/usr/bin/env python3
"""cinnamon.py <folder>: the extension for Cinnamon (Linux Mint), made from the one for GNOME. What differs is in cinnamon/shell.js.
Cinnamon loads files in ways of its own instead of import, and its toolkit is an older branch of the same one."""
import os, re, shutil, sys

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
FILES = ['backdrop', 'bar', 'color', 'compat', 'edges', 'extension', 'link', 'motion', 'previews', 'slide', 'wave']
# (what, by what, in which file or None for any, how many times at least)
CHANGES = [
    (r'(\S+)\.connectObject\(', r'connectObject(\1, ', None, 0),
    (r'(\S+)\.disconnectObject\(this\)', r'disconnectObject(\1, this)', None, 0),
    (r'St\.Settings\.get\(\)', 'themeSettings', None, 0),
    (r'St\.SystemColorScheme\.PREFER_LIGHT', "'prefer-light'", 'bar', 1),
    (r'St\.PolicyType\.EXTERNAL', 'St.PolicyType.NEVER', 'bar', 2),
    (r'this\._back\.get_resource_scale\(\)', 'scaleOf(this._back)', 'bar', 1),
    (r'this\._scroll\.vadjustment', 'adjustment(this._scroll, true)', 'bar', 2),
    (r'this\._scroll\.hadjustment', 'adjustment(this._scroll, false)', 'bar', 2),
    (r'this\._scroll\.child = (.+);', r'this._scroll.add_actor(\1);', 'bar', 1),
    (r'Timeline\(\{actor: [\w.]+, ', 'Timeline({', None, 0),
    (r'\.app_info\b', '.get_app_info()', 'bar', 3),
    # While something is modal its events go through the stage, not to it.
    (r"actor\.connect\('captured-event'", "global.stage.connect('captured-event'", 'compat', 1),
    (r'actor\.disconnect\(id\)', 'global.stage.disconnect(id)', 'compat', 1),
    (r'global\.stage\.get_event_actor\(event\)', 'event.get_source()', 'compat', 1),
    # Turned off and on, its files are read again, and a name can only be given once.
    (r"GTypeName: 'WindowShelfLight'", "GTypeName: `WindowShelfLight${Date.now()}`", 'wave', 2),
    # Here the color is multiplied by its alpha once more when it is drawn.
    (r'cogl_color_out = light;', 'cogl_color_out = vec4(light.rgb / max(light.a, 0.004), light.a);', 'wave', 1),
    (r'backend: global\.backend', 'display: global.display', 'edges', 1),
    (r"'_shouldAnimateActor'", "'_shouldAnimate'", 'extension', 1),
    # Cinnamon lets every shortcut through, so what GNOME does with a list is done here when it is pressed.
    (r'\n *Main\.wm\.allowKeybinding\(.+\);', '', 'extension', 2),
    (r'(const name = )(this\._keys\.get\(action\))', r'\1Main.actionMode === Shell.ActionMode.NORMAL && \2', 'extension', 1),
    (r'global\.compositor\.get_laters\(\)\.add\(Meta\.LaterType\.IDLE, ', 'later(', 'extension', 1),
]

def convert(name, text):
    for what, by, where, least in CHANGES:
        if where in (None, name):
            text, n = re.subn(what, by, text)
            if n < least:
                sys.exit(f'{name}.js no longer has {what}: look at scripts/cinnamon.py')
    used = set()
    def imported(m):
        what, source = m[1], m[2]
        if source.startswith('gi://'):
            lib = source[5:]
            if lib == 'Shell':
                used.add('Shell')
                return ''
            return f'const {what} = imports.gi.{lib};\n'
        if source == 'cairo':
            return 'const Cairo = imports.cairo;\n'
        if source.startswith('./'):
            return f"const {what} = load('{source[2:-3]}');\n"
        used.update(re.findall(r'\w+', what.replace('* as', '')))
        return ''
    text = re.sub(r"^import (.+?) from '(.+?)';\n", imported, text, flags=re.M)
    def exported(m):
        # Seen from the other files only when it is a var or a function.
        return {'class': f'var {m[3]} = class {m[3]}', 'const': f'var {m[3]}'}.get(m[2], f'{m[2]} {m[3]}')
    text = re.sub(r'^export (default )?((?:async )?(?:class|const|function)) (\w+)', exported, text, flags=re.M)
    if re.search(r'^(import|export)\b', text, re.M):
        sys.exit(f'{name}.js has an import or export that is not understood')
    used.update(n for n in ('adjustment', 'connectObject', 'disconnectObject', 'later', 'scaleOf', 'themeSettings') if re.search(rf'\b{n}\b', text))
    if name == 'extension':
        text += START
    head = LOAD if used or 'load(' in text else ''
    if used:
        head += f"const {{{', '.join(sorted(used))}}} = load('shell');\n"
    return f'// Made by scripts/cinnamon.py from extension/{name}.js.\n{head}{text}'

# Cinnamon 6.8 has one way and the ones before it another.
LOAD = '''const around = imports.ui.extension.getCurrentExtension?.()?.imports, load = name => around ? around[name] : require(`./${name}`);
'''
START = '''
let running = null;
function init(meta) {
    running = new WindowShelf(meta);
}
function enable() {
    running.enable();
}
function disable() {
    running.disable();
}
function shelf() {
    return running;
}
'''

out = sys.argv[1]
os.makedirs(out + '/tiles', exist_ok=True)
for name in FILES:
    with open(f'{HERE}/extension/{name}.js', encoding='utf-8') as f:
        made = convert(name, f.read())
    with open(f'{out}/{name}.js', 'w', encoding='utf-8', newline='\n') as f:
        f.write(made)
for name in ('shell.js', 'metadata.json'):
    shutil.copyfile(f'{HERE}/cinnamon/{name}', f'{out}/{name}')
for name in os.listdir(f'{HERE}/extension/tiles'):
    shutil.copyfile(f'{HERE}/extension/tiles/{name}', f'{out}/tiles/{name}')
