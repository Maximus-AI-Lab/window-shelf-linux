// The settings window on its own, for a desktop without GNOME's Extensions app: gjs -m window.js
import Adw from 'gi://Adw?version=1';
import 'gi://Gtk?version=4.0';
import {Settings} from './settings.js';

const app = new Adw.Application({application_id: 'io.github.MaxTheMiracle.WindowShelf.Settings'});
app.connect('activate', () => {
    if (app.active_window) {
        app.active_window.present();
        return;
    }
    const window = new Adw.PreferencesWindow({application: app, title: 'Window Shelf', default_width: 720, default_height: 760});
    window.icon_name = 'window-shelf';
    new Settings().fill(window).catch(e => console.error(e)).finally(() => window.present());
});
app.run([]);
