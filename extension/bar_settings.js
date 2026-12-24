import Adw from 'gi://Adw';
import Gdk from 'gi://Gdk';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk';
import {call} from './link.js';

const SIDES = [['bottom', 'Bottom'], ['top', 'Top'], ['left', 'Left'], ['right', 'Right']];
const TOUCHES = [['hover', 'Touch the edge'], ['click', 'Click the edge'], ['off', 'Only with the shortcut']];
const LABELS = [['none', 'Hidden'], ['below', 'Below the icons'], ['beside', 'Beside the icons']];
const BACKGROUNDS = ['Plain', 'Carbon fiber', 'Brushed metal', 'Side glow', 'Horizon', 'Aurora', 'Spotlight'];
const MAX_BARS = 16, MAX_ITEMS = 200;

// Libadwaita before 1.6 (Ubuntu 24.04) has no row that is a button.
export function buttonRow(title) {
    if (Adw.ButtonRow)
        return new Adw.ButtonRow({title, css_classes: ['destructive-action']});
    const row = new Adw.ActionRow({title, activatable: true});
    row.child = new Gtk.Label({label: title, css_classes: ['error', 'heading'], margin_top: 14, margin_bottom: 14});
    return row;
}

function appInfo(id) {
    return Gio.AppInfo.get_all().find(a => a.get_id() === id) ?? null;
}

function fileOf(target) {
    return target.startsWith('/') ? Gio.File.new_for_path(target) : Gio.File.new_for_uri(target);
}

function describe(item) {
    if (item.kind === 'separator')
        return ['Line', '', new Gio.ThemedIcon({name: 'view-more-symbolic'})];
    if (item.kind === 'spacer')
        return ['Empty space', '', new Gio.ThemedIcon({name: 'view-more-horizontal-symbolic'})];
    if (item.kind === 'app') {
        const info = appInfo(item.target);
        return [item.name || info?.get_display_name() || item.target, info ? '' : 'Not installed, so the bar leaves it out',
            info?.get_icon() ?? new Gio.ThemedIcon({name: 'application-x-executable'})];
    }
    const file = fileOf(item.target);
    let icon = new Gio.ThemedIcon({name: item.target.startsWith('http') ? 'web-browser' : 'text-x-generic'});
    if (file.is_native()) {
        try {
            icon = file.query_info('standard::icon', Gio.FileQueryInfoFlags.NONE, null).get_icon() ?? icon;
        } catch {
            // Gone or on a disk that is not there: the plain icon will do.
        }
    }
    return [item.name || file.get_basename() || item.target, item.target, icon];
}

// The Shelf Bar page, and one page for each bar.
export class BarSettings {
    constructor(host) {
        this._host = host;
        this._settings = host._settings;
        this._settings.bars ??= [];
        this.stored(this._settings);
    }

    page() {
        const page = new Adw.PreferencesPage({title: 'Shelf Bar', icon_name: 'view-app-grid-symbolic'});
        this._add = new Gtk.Button({label: 'Add a bar', css_classes: ['suggested-action'], valign: Gtk.Align.CENTER});
        this._add.connect('clicked', () => {
            const names = new Set(this._settings.bars.map(b => b.name));
            let n = 1;
            while (names.has(n === 1 ? 'Shelf Bar' : `Shelf Bar ${n}`))
                n++;
            const bar = {id: GLib.uuid_string_random(), name: n === 1 ? 'Shelf Bar' : `Shelf Bar ${n}`, side: 'bottom', monitor: 0, items: [], shortcut: '',
                touch: 'hover', auto_hide: true, reserve: false, hold_ms: 0, animation_ms: 0, hide_ms: 1200, icon_size: 40, tracks: 1, spacing: 8,
                margin: 8, radius: 12, opacity: 94, labels: 'none', three_d: false, gold: false, background: 'Plain'};
            this._settings.bars.push(bar);
            this._host._changed();
            this._refresh();
            this._open(bar);
        });
        this._group = new Adw.PreferencesGroup({
            title: 'Bars', description: 'A bar with your apps, files and folders that waits at an edge of the screen.', header_suffix: this._add,
        });
        page.add(this._group);
        this._rows = [];
        this._refresh();
        return page;
    }

    _refresh() {
        this._rows.forEach(row => this._group.remove(row));
        this._rows = this._settings.bars.map(bar => {
            const n = bar.items.filter(i => i.target).length, side = SIDES.find(s => s[0] === bar.side)[1];
            const row = new Adw.ActionRow({use_markup: false, subtitle: `${side} edge, ${n === 1 ? '1 item' : `${n} items`}`, activatable: true});
            row.title = bar.name;
            row.add_suffix(new Gtk.Image({icon_name: 'go-next-symbolic'}));
            row.connect('activated', () => this._open(bar));
            return row;
        });
        if (!this._rows.length)
            this._rows = [new Adw.ActionRow({title: 'No bars yet', subtitle: 'Choose Add a bar to start with an empty one.'})];
        this._rows.forEach(row => this._group.add(row));
        this._add.sensitive = this._settings.bars.length < MAX_BARS;
    }

    // What the service has, which is not always what is on this window.
    stored(settings) {
        this._known = new Map(settings.bars.map(b => [b.id, JSON.stringify(b.items)]));
    }

    // An icon can also be removed from the bar itself. Asked before saving, so that saving something else does not bring it
    // back, and when coming back to this window. What was changed here and not saved yet wins.
    async reload() {
        let changed = false;
        for (const now of JSON.parse(await call('GetSettings')).bars) {
            const bar = this._settings.bars.find(b => b.id === now.id), known = this._known.get(now.id), items = JSON.stringify(now.items);
            this._known.set(now.id, items);
            if (!bar || items === known || JSON.stringify(bar.items) !== known)
                continue;
            bar.items = now.items;
            changed = true;
            if (bar === this._bar)
                this._list();
        }
        if (changed)
            this._refresh();
    }

    _open(bar) {
        const h = this._host, view = new Adw.ToolbarView(), header = new Adw.HeaderBar(), page = new Adw.PreferencesPage();
        view.add_top_bar(header);
        view.content = page;
        const sub = new Adw.NavigationPage({title: bar.name, child: view});
        this._bar = bar;
        sub.connect('hidden', () => {
            if (this._bar === bar)
                this._bar = null;
            this._refresh();
        });
        const group = (title, rows, description = '') => {
            const g = new Adw.PreferencesGroup({title, description});
            rows.forEach(r => g.add(r));
            page.add(g);
            return g;
        };

        const menu = new Gtk.Box({spacing: 6, valign: Gtk.Align.CENTER});
        const button = (label, icon, run) => {
            const b = new Gtk.Button({icon_name: icon, tooltip_text: label, valign: Gtk.Align.CENTER});
            b.update_property([Gtk.AccessibleProperty.LABEL], [label]);
            b.connect('clicked', run);
            menu.append(b);
        };
        button('Add an app', 'list-add-symbolic', () => this._pickApp(bar));
        button('Add a file', 'document-new-symbolic', () => this._pickFile(bar, false));
        button('Add a folder', 'folder-new-symbolic', () => this._pickFile(bar, true));
        button('Add a line between icons', 'view-more-symbolic', () => this._put(bar, {kind: 'separator', name: '', target: ''}));
        this._itemRows = [];
        this._items = group('What is on the bar', []);
        this._items.header_suffix = menu;
        this._list();

        const name = new Adw.EntryRow({title: 'Name', text: bar.name});
        name.connect('changed', () => {
            bar.name = sub.title = name.text;
            h._changed();
        });
        const count = Gdk.Display.get_default()?.get_monitors().get_n_items() ?? 1;
        const monitors = [[0, 'Main monitor'], ...Array.from({length: Math.max(count, bar.monitor)}, (_x, i) => [i + 1, i < count ? `Monitor ${i + 1}` : `Monitor ${i + 1}, not connected`])];
        group('Where it goes', [name, h._choice(bar, 'side', 'Edge of the screen', SIDES), h._choice(bar, 'monitor', 'Monitor', monitors)]);

        const reserve = h._switch(bar, 'reserve', 'Keep windows out of its place', 'Only for a bar that stays in sight');
        const hide = h._switch(bar, 'auto_hide', 'Hide when I am not using it', 'Touch the edge of the screen to bring it back');
        const waits = [h._choice(bar, 'touch', 'Bring back with', TOUCHES),
            h._number(bar, 'hold_ms', 'Hold at the edge', 'Milliseconds. 0 uses the general value', 10000, {step: 50}),
            h._number(bar, 'hide_ms', 'Wait before hiding', 'Milliseconds', 60000, {step: 100, min: 100})];
        const follow = () => {
            reserve.sensitive = !hide.active;
            if (hide.active)
                reserve.active = false;
            waits.forEach(w => (w.sensitive = hide.active));
        };
        hide.connect('notify::active', follow);
        follow();
        group('When it shows', [hide, ...waits, reserve, h._shortcut(bar, 'shortcut', 'Shortcut to use it with the keyboard')],
            'After the shortcut, the arrow keys choose, Enter opens and Esc closes.');

        group('How it looks', [
            h._switch(bar, 'gold', 'Black and gold'),
            h._choice(bar, 'background', 'Background', BACKGROUNDS.map(b => [b, b])),
            h._switch(bar, 'three_d', '3D mode', 'Raised icons that tilt to the pointer, and a bar that opens like a door'),
            h._number(bar, 'icon_size', 'Icon size', 'Pixels', 96, {min: 16, step: 4}),
            h._choice(bar, 'labels', 'Names', LABELS),
        ], 'Its motion, color and light come from Look.');

        const more = new Adw.ExpanderRow({title: 'Exact size and speed', subtitle: 'Most people never need these'});
        [h._number(bar, 'tracks', 'Rows or columns', '', 4, {min: 1}), h._number(bar, 'spacing', 'Space between icons', 'Pixels', 32),
            h._number(bar, 'margin', 'Gap from the edge', 'Pixels', 200), h._number(bar, 'radius', 'Round corners', 'Pixels', 40),
            h._number(bar, 'opacity', 'Background opacity', 'Percent', 100, {min: 20, step: 5}),
            h._number(bar, 'animation_ms', 'Duration', 'Milliseconds. 0 uses the general value', 2000, {step: 20})].forEach(r => more.add_row(r));
        const remove = buttonRow('Remove this bar');
        remove.connect('activated', () => {
            this._settings.bars.splice(this._settings.bars.indexOf(bar), 1);
            h._changed();
            h._window.pop_subpage();
        });
        group('More options', [more]);
        group('', [remove]);
        h._window.push_subpage(sub);
    }

    _put(bar, item) {
        if (bar.items.length >= MAX_ITEMS) {
            this._host._say('This bar is full');
            return;
        }
        bar.items.push(item);
        this._host._changed();
        this._list();
    }

    _list() {
        const {_bar: bar, _items: group} = this;
        this._itemRows.forEach(row => group.remove(row));
        this._itemRows = bar.items.map((item, i) => {
            const [title, subtitle, icon] = describe(item);
            const row = new Adw.ActionRow({use_markup: false, title_lines: 1, subtitle_lines: 1});
            row.title = title;
            row.subtitle = subtitle;
            row.add_prefix(new Gtk.Image({gicon: icon, pixel_size: 24}));
            const button = (name, label, on, run) => {
                const b = new Gtk.Button({icon_name: name, tooltip_text: label, valign: Gtk.Align.CENTER, css_classes: ['flat'], sensitive: on});
                b.update_property([Gtk.AccessibleProperty.LABEL], [`${label}: ${title}`]);
                b.connect('clicked', () => {
                    run();
                    this._host._changed();
                    this._list();
                });
                row.add_suffix(b);
            };
            const swap = to => ([bar.items[i], bar.items[to]] = [bar.items[to], bar.items[i]]);
            button('go-up-symbolic', 'Move earlier', i > 0, () => swap(i - 1));
            button('go-down-symbolic', 'Move later', i < bar.items.length - 1, () => swap(i + 1));
            button('user-trash-symbolic', 'Remove', true, () => bar.items.splice(i, 1));
            return row;
        });
        if (!this._itemRows.length)
            this._itemRows = [new Adw.ActionRow({title: 'This bar is empty', subtitle: 'Use the buttons above to add apps, files and folders.'})];
        this._itemRows.forEach(row => group.add(row));
    }

    _pickApp(bar) {
        const search = new Gtk.SearchEntry({placeholder_text: 'Search apps', hexpand: true});
        const list = new Gtk.ListBox({css_classes: ['boxed-list'], selection_mode: Gtk.SelectionMode.NONE, valign: Gtk.Align.START, margin_top: 12, margin_bottom: 12, margin_start: 12, margin_end: 12});
        const dialog = new Adw.Dialog({title: 'Choose an app', content_width: 460, content_height: 560});
        const there = new Set(bar.items.map(i => i.target));
        const apps = Gio.AppInfo.get_all().filter(a => a.should_show() && a.get_id() && !there.has(a.get_id()))
            .sort((a, b) => a.get_display_name().localeCompare(b.get_display_name()));
        for (const app of apps) {
            const row = new Adw.ActionRow({use_markup: false, title_lines: 1, activatable: true});
            row.title = app.get_display_name();
            row.add_prefix(new Gtk.Image({gicon: app.get_icon() ?? new Gio.ThemedIcon({name: 'application-x-executable'}), pixel_size: 32}));
            row.connect('activated', () => {
                this._put(bar, {kind: 'app', name: '', target: app.get_id()});
                dialog.close();
            });
            list.append(row);
        }
        list.set_placeholder(new Adw.ActionRow({title: 'No app with that name'}));
        list.set_filter_func(row => (row.title ?? '').toLowerCase().includes(search.text.trim().toLowerCase()));
        search.connect('search-changed', () => list.invalidate_filter());
        search.connect('activate', () => {
            for (let i = 0, row; (row = list.get_row_at_index(i)); i++) {
                if (row.get_child_visible()) {
                    row.emit('activated');
                    return;
                }
            }
        });
        const view = new Adw.ToolbarView({content: new Gtk.ScrolledWindow({child: list, hscrollbar_policy: Gtk.PolicyType.NEVER})});
        view.add_top_bar(new Adw.HeaderBar({title_widget: search}));
        dialog.child = view;
        dialog.focus_widget = search;
        dialog.present(this._host._window);
    }

    _pickFile(bar, folder) {
        const dialog = new Gtk.FileDialog({title: folder ? 'Choose a folder' : 'Choose a file'});
        dialog[folder ? 'select_folder' : 'open'](this._host._window, null, (_d, result) => {
            let file;
            try {
                file = folder ? dialog.select_folder_finish(result) : dialog.open_finish(result);
            } catch {
                return; // Cancelled.
            }
            if (file.get_path())
                this._put(bar, {kind: 'file', name: '', target: file.get_path()});
            else
                this._host._say('Only files on this computer can go on the bar');
        });
    }
}
