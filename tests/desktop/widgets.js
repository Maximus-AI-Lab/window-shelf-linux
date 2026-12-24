// Opens the real settings window in a program of its own and gives a test its widgets by name.
import Adw from 'gi://Adw?version=1';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk?version=4.0';
import {Settings} from '../../extension/settings.js';

export const wait = ms => new Promise(done => GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => (done(), GLib.SOURCE_REMOVE)));
export function* all(widget) {
    yield widget;
    for (let c = widget.get_first_child(); c; c = c.get_next_sibling())
        yield* all(c);
}
export const say = (step, value = null) => print(`STEP ${JSON.stringify([step, value])}`);

export function run(steps) {
    const app = new Adw.Application({application_id: 'test.Settings'});
    app.connect('activate', async () => {
        const window = new Adw.PreferencesWindow({application: app, title: 'Settings', default_width: 720, default_height: 760});
        const find = (test, what) => {
            for (const root of [window.visible_dialog, window].filter(Boolean)) {
                const w = [...all(root)].find(x => x.get_mapped() && test(x));
                if (w)
                    return w;
            }
            throw new Error(`not there: ${what}`);
        };
        const row = title => find(x => x instanceof Adw.PreferencesRow && x.title === title, title);
        const press = name => find(x => x instanceof Gtk.Button && (x.label === name || x.tooltip_text === name) && x.is_sensitive(), name).emit('clicked');
        const pressIn = (title, name) => [...all(row(title))].find(x => x instanceof Gtk.Button && x.tooltip_text === name).emit('clicked');
        const page = async title => {
            window.visible_page = [...all(window)].find(x => x instanceof Adw.PreferencesPage && x.title === title);
            await wait(400);
        };
        try {
            await new Settings().fill(window);
            window.present();
            await wait(800);
            await steps({window, find, row, press, pressIn, page});
            say('end');
        } catch (e) {
            say('error', `${e.message} ${e.stack}`);
        }
        app.quit();
    });
    app.run([]);
}
