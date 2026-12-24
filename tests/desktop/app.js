// A plain window with a known app id and color: gjs -m app.js <app id> <color> [width height]
import Gtk from 'gi://Gtk?version=4.0';
import Gdk from 'gi://Gdk?version=4.0';
import GLib from 'gi://GLib';
const [id, color, width = '600', height = '400'] = ARGV;
// What X11 knows the app by.
GLib.set_prgname(id);
const app = new Gtk.Application({application_id: id});
app.connect('activate', () => {
    const css = new Gtk.CssProvider();
    css.load_from_string(`window { background: ${color}; }`);
    Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), css, 800);
    const window = new Gtk.ApplicationWindow({application: app, title: id.split('.').pop(), default_width: +width, default_height: +height});
    window.present();
});
app.run([]);
