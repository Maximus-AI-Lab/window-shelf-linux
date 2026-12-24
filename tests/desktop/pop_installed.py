"""From the real package on Pop!_OS: what the login starts, and what the icon opens."""
import popkit, configparser
from popkit import *
def t_the_login_starts_it():
    popkit.daemon.kill(); popkit.daemon.wait()
    c = configparser.ConfigParser(interpolation=None); c.optionxform = str; c.read('/etc/xdg/autostart/window-shelf.desktop'); d = c['Desktop Entry']
    assert 'COSMIC' in d['OnlyShowIn'].split(';')
    popkit.daemon = subprocess.Popen(d['Exec'].split(), env=ENV); assert until(running, 10)
    assert popkit.daemon.poll() is None
def t_it_works():
    settings(rules=[rule('red', 'left')]); opened('red'); hide(); edge(); assert until(lambda: seen('red'), 4)
def t_the_icon_opens_the_settings():
    c = configparser.ConfigParser(interpolation=None); c.optionxform = str; c.read('/usr/share/applications/window-shelf.desktop')
    children['prefs'] = subprocess.Popen(c['Desktop Entry']['Exec'].split(), env=ENV); assert until(lambda: 'Window Shelf' in listed(), 20)
    time.sleep(1); shot(f'/work/out/{TAG}-installed.png')
def t_the_icon_also_starts_it():
    children['prefs'].kill(); popkit.daemon.kill(); popkit.daemon.wait(); assert until(lambda: not running(), 5)
    children['again'] = subprocess.Popen(['/usr/bin/window-shelf', 'settings'], env=ENV); assert until(running, 10)
    assert until(lambda: 'red' in listed() and 'Window Shelf' in listed(), 20); hide(); edge(); assert until(lambda: seen('red'), 4)
run(globals())
