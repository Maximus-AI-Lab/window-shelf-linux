#!/usr/bin/env python3
"""kde/wave.frag from the light of extension/wave.js, so both desktops draw the same. With a second argument it also runs qsb
(Qt's shader tool; the oldest supported Qt, 6.8 of Debian 13) and leaves kde/wave.frag.qsb, which is what KDE loads."""
import os, re, subprocess, sys
here = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
text = open(here + '/extension/wave.js', encoding='utf-8').read()
part = lambda name: re.search(r'const ' + name + r' = `\n(.*?)`;', text, re.S).group(1)
names = re.findall(r'^uniform vec4 (\w+);', part('HEAD'), re.M)
assert names == ['ws_box', 'ws_go', 'ws_tint', 'ws_far', 'ws_tip'], names
head = re.sub(r'^uniform .*\n', '', part('HEAD'), flags=re.M)
code = part('CODE').replace('cogl_tex_coord_in[0].xy', 'qt_TexCoord0').replace('cogl_color_out = light;', 'fragColor = light * qt_Opacity;')
assert 'cogl' not in head + code
out = f"""#version 440
// Made by scripts/shader.py from extension/wave.js. Change it there.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {{ mat4 qt_Matrix; float qt_Opacity; {' '.join(f'vec4 {n};' for n in names)} }};
{head}
void main() {{
{code}}}
"""
if '--check' in sys.argv:
    sys.exit(open(here + '/kde/wave.frag', encoding='utf-8').read() != out and 'kde/wave.frag is older than extension/wave.js: run scripts/shader.py')
open(here + '/kde/wave.frag', 'w', encoding='utf-8', newline='\n').write(out)
if len(sys.argv) > 1:
    subprocess.run([sys.argv[1], '--glsl', '100 es,120,150,300 es', '-o', here + '/kde/wave.frag.qsb', here + '/kde/wave.frag'], check=True)
