// Prints the text of the clipboard. Wayland gives it only to a window with the focus.
import Gtk from 'gi://Gtk?version=4.0';
import GLib from 'gi://GLib';
Gtk.init();
const loop = new GLib.MainLoop(null, false), window = new Gtk.Window({title: 'paste'});
window.connect('notify::is-active', () => GLib.timeout_add(0, 700, () => void window.get_clipboard().read_text_async(null, (c, r) => {
    try {
        print(c.read_text_finish(r));
    } catch (e) {
        printerr(e.message);
    }
    loop.quit();
})));
window.present();
loop.run();
