// Invented windows for the pictures of the product page: gjs -m store_app.js <chat|notes|music>
import Gdk from 'gi://Gdk?version=4.0';
import Gtk from 'gi://Gtk?version=4.0';
const [kind] = ARGV;
const text = (label, ...css) => new Gtk.Label({label, css_classes: css, xalign: 0, wrap: true});
const box = (css, spacing, vertical, ...children) => {
    const b = new Gtk.Box({css_classes: css, spacing, orientation: vertical ? 1 : 0});
    children.forEach(c => b.append(c));
    return b;
};
const said = (words, mine) => {
    const b = text(words, 'said', mine ? 'mine' : 'theirs');
    b.halign = mine ? Gtk.Align.END : Gtk.Align.START;
    b.max_width_chars = 34;
    return b;
};
const person = (name, last, here) => box(['person', here ? 'here' : 'x'], 10, false, box(['face', name], 0, false), box([], 2, true, text(name, 'name'), text(last, 'dim')));
const views = {
    chat: ['Team chat', 860, 600, () => box([], 0, false,
        box(['side'], 4, true, person('Nora', 'See you at six', true), person('Theo', 'Sent a picture'), person('Iris', 'The build is ready'), person('Leo', 'Thanks!')),
        (() => {
            const talk = box(['talk'], 12, true, said('Did you get the new monitor?'), said('Yes, and it is already full of windows', true), said('Hide the chat at the edge. Touch it and it slides back.'),
                said('That is what I am doing now', true), said('See you at six'));
            talk.hexpand = true;
            return talk;
        })())],
    notes: ['Notes', 760, 560, () => box(['paper'], 14, true, text('Weekend trip', 'big'), text('Leave on Friday after work. Two bags, not three.', 'line'), text('•  Book the cabin', 'line'), text('•  Charge the camera', 'line'),
        text('•  Print the map, there is no signal up there', 'line'), text('•  Coffee', 'line'))],
    music: ['Music', 640, 460, () => box(['music'], 26, false, box(['cover'], 0, false), box([], 10, true, text('Night Drive', 'big'), text('The Paper Lanterns', 'dim'), box(['track'], 0, false, box(['played'], 0, false)), text('1:42  /  4:05', 'dim')))],
};
const css = `window { background: #1d2027; color: #e9ecf2; } headerbar { background: #15181e; color: #e9ecf2; box-shadow: none; }
.side { background: #171a20; padding: 12px; min-width: 230px; } .person { padding: 9px; border-radius: 10px; } .here { background: #2a2f3a; }
.face { min-width: 38px; min-height: 38px; border-radius: 19px; } .Nora { background: #e8b04a; } .Theo { background: #4aa3e8; } .Iris { background: #b06ae8; } .Leo { background: #55c08a; }
.name { font-weight: bold; } .dim { opacity: .65; } .talk { padding: 26px; } .said { padding: 11px 15px; border-radius: 15px; font-size: 15px; } .theirs { background: #2a2f3a; } .mine { background: #b9892f; color: #14100a; }
.paper { padding: 34px 40px; background: #24262b; } .big { font-size: 27px; font-weight: bold; } .line { font-size: 17px; }
.music { padding: 40px; } .cover { min-width: 230px; min-height: 230px; border-radius: 14px; background: linear-gradient(140deg, #f0b84d, #b0367c 55%, #28307a); }
.track { min-width: 260px; min-height: 5px; border-radius: 3px; background: #3a3f4b; margin-top: 60px; } .played { min-width: 108px; min-height: 5px; border-radius: 3px; background: #f0b84d; }`;
const app = new Gtk.Application({application_id: 'store.' + kind});
app.connect('activate', () => {
    const sheet = new Gtk.CssProvider();
    sheet.load_from_string(css);
    Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), sheet, 800);
    const [title, default_width, default_height, make] = views[kind];
    const window = new Gtk.ApplicationWindow({application: app, title, default_width, default_height});
    window.set_child(make());
    window.present();
});
app.run([]);
