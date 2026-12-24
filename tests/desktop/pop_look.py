import glob, os, time, subprocess
from shell import *
start()
until(lambda: js('global.get_window_actors().length') > 0, 15)
print(js('global.get_window_actors().map(a => { const f = a.meta_window.get_frame_rect(); return [a.meta_window.get_title(), a.meta_window.get_wm_class(), f.x, f.y, f.width, f.height]; })'))
print(os.listdir(os.environ['XDG_RUNTIME_DIR']))
time.sleep(3); shot('/work/out/' + os.environ['TAG'] + '.png')
print(open(f"/work/out/comp-{os.environ['TAG']}.log").read()[-3000:])
