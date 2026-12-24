"""KDE with the real package: what the session starts, the icon, and a window that goes and comes back."""
from kdekit import *
def t_starts_with_the_session():
    text = open('/etc/xdg/autostart/window-shelf.desktop').read(); assert 'KDE;' in text and 'Exec=/usr/bin/window-shelf daemon' in text
    assert open(f"/proc/{dbus('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'GetConnectionUnixProcessID', GLib.Variant('(s)', (ME,)))[0]}/cmdline").read().startswith('window-shelf')
def t_the_icon_opens_the_settings():
    children['settings'] = subprocess.Popen(['/usr/bin/window-shelf', 'settings'], env=dict(os.environ, GDK_BACKEND='wayland'))
    assert until(lambda: any('Window Shelf' in t for t in listed()), 20), listed(); time.sleep(1.5)
    try: Picture().save(TAG + '-settings')
    except GLib.Error: pass
    assert children['settings'].poll() is None
def t_hides_and_comes_back():
    opened('red'); settings(rules=[rule('red', 'left')]); hide(); edge(); assert until(lambda: not hidden('red'), 4)
run(globals())
