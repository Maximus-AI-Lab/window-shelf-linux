// Every look on the settings window, the colors as GTK ends up drawing them, and what the service kept.
import Gtk from 'gi://Gtk?version=4.0';
import {call} from '../../extension/link.js';
import {LOOKS, contrast} from '../../extension/looks.js';
import {run, say, wait} from './widgets.js';

run(async ({window, find, row, press, page}) => {
    say('first', window.visible_page.title);
    await page('Apps');
    find(x => x instanceof Gtk.Button && x.tooltip_text === 'Opens ko-fi.com in your browser', 'support').emit('clicked');
    await wait(900);
    say('support');
    await wait(400);
    await page('Look');
    const names = Object.keys(LOOKS), kept = async () => JSON.parse(await call('GetSettings'));
    const rgb = c => [c.red, c.green, c.blue].map(v => v * 255);
    say('light', window.has_css_class('window-shelf-look'));
    const shown = {};
    for (const [i, name] of names.entries()) {
        row('Look').selected = i + 1;
        await wait(260);
        const text = rgb(row('Look').get_color());
        shown[name] = Math.min(...LOOKS[name][1].split(' ').slice(0, 4).map(c => contrast(text, [0, 2, 4].map(n => parseInt(c.slice(n, n + 2), 16)))));
        // Python takes the picture while it waits.
        say(`look ${name}`);
        await wait(500);
    }
    await page('Shelf Bar');
    press('Add a bar');
    await wait(900);
    say('look bar page');
    await wait(500);
    press('Add an app');
    await wait(700);
    say('look chooser');
    await wait(500);
    window.visible_dialog.close();
    await wait(400);
    window.pop_subpage();
    await wait(500);
    await page('Look');
    say('contrast', shown);
    say('kept', await kept());
    row('Background').selected = 7;
    row('Light').selected = 8;
    row('Color').selected = 4;
    row('Light at the edge').active = false;
    row('Light on moving windows').active = false;
    await wait(800);
    say('changed', [await kept(), row('Light').sensitive]);
    row('Look').selected = 0;
    await wait(800);
    say('back', [(await kept()).look, window.has_css_class('window-shelf-look'), row('Background').sensitive]);
});
