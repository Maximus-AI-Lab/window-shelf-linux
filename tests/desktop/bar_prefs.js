// Presses the buttons of the Shelf Bar pages and prints what the service kept after each step.
import Gtk from 'gi://Gtk?version=4.0';
import {call} from '../../extension/link.js';
import {run, say, wait} from './widgets.js';

const saved = async () => {
    await wait(700);
    return JSON.parse(await call('GetSettings')).bars;
};
const tell = async step => {
    say(step, await saved());
    await wait(900);
};
run(async ({window, find, row, press, pressIn, page}) => {
    await page('Shelf Bar');
    press('Add a bar'); await tell('added');
    for (const name of ['mail app', 'notes app', 'photos app']) {
        press('Add an app'); await wait(500);
        const search = find(x => x instanceof Gtk.SearchEntry, 'search');
        search.text = name.slice(0, 4).toUpperCase(); await wait(400);
        if (name === 'photos app') { say('picker'); await wait(900); }
        search.emit('activate'); await wait(500);
    }
    press('Add a line between icons'); await tell('items');
    pressIn('photos app', 'Move earlier'); await wait(100); pressIn('mail app', 'Remove'); await tell('ordered');
    row('Name').text = 'Dock <b>& me'; row('Edge of the screen').selected = 2; row('Background').selected = 1;
    row('Black and gold').active = true; row('Names').selected = 1; row('Icon size').value = 48; row('Hide when I am not using it').active = false;
    await wait(100); row('Keep windows out of its place').active = true; await tell('look');
    row('Hide when I am not using it').active = true; await tell('hides');
    const now = JSON.parse(await call('GetSettings')); now.bars[0].items.shift(); await call('SetSettings', JSON.stringify(now));
    row('Icon size').value = 52; await tell('removed elsewhere');
    window.pop_subpage(); await wait(700); say('list'); await wait(900); row('Dock <b>& me').emit('activated'); await wait(600);
    row('Remove this bar').emit('activated'); await tell('gone');
    row('No bars yet');
});
