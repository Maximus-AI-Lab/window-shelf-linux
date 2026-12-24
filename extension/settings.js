import Adw from 'gi://Adw';
import Gdk from 'gi://Gdk';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk';
import {call, property} from './link.js';
import {BarSettings, buttonRow} from './bar_settings.js';
import {turn} from './color.js';
import {LOOKS, styleOf} from './looks.js';
import {COLORS} from './motion.js';

const SUPPORT = 'https://ko-fi.com/maxthemiracle';
const SIDES = [['left', 'Left edge'], ['right', 'Right edge'], ['top', 'Top edge'], ['bottom', 'Bottom edge']];
const TOUCHES = [['hover', 'Touch the edge'], ['click', 'Click the edge'], ['off', 'Only with the shortcut']];
const LIGHTS = ['Around', 'Ripple', 'Border', 'Scan', 'Sparks', 'Dots', 'Soft', 'Comet', 'Neon', 'Aurora'];
const BACKGROUNDS = ['Plain', 'Carbon fiber', 'Brushed metal', 'Side glow', 'Horizon', 'Aurora', 'Spotlight'];
const MOTIONS = [['smooth', 'Smooth'], ['snappy', 'Snappy'], ['bounce', 'Bounce']];

function shortcutText(keys) {
    const [ok, key, mods] = Gtk.accelerator_parse(keys);
    return keys && ok ? Gtk.accelerator_get_label(key, mods) : 'None';
}

// The pages of the settings, the same in GNOME's Extensions window and in our own window on the other desktops.
export class Settings {
    async fill(window) {
        window.search_enabled = true;
        this._window = window;
        // GNOME 46 does not wait for this function: a window with no page yet would be taken for a broken one.
        const waiting = new Adw.PreferencesPage();
        window.add(waiting);
        try {
            this._settings = JSON.parse(await call('GetSettings'));
            const desktop = await property('Desktop');
            this._cosmic = desktop === 'cosmic';
            this._kde = desktop === 'kde';
            // These two have windows that hide, but no bars, previews or other lights.
            this._basic = this._cosmic || this._kde;
        } catch (e) {
            const page = new Adw.PreferencesPage();
            const group = new Adw.PreferencesGroup();
            group.add(new Adw.StatusPage({
                icon_name: 'dialog-warning-symbolic', title: 'Window Shelf is not running',
                description: GLib.markup_escape_text(`Install it again, then log out and back in. (${e.message})`, -1),
            }));
            page.add(group);
            window.add(page);
            window.remove(waiting);
            return;
        }
        const apps = this._apps();
        window.add(apps);
        window.visible_page = apps;
        window.remove(waiting);
        if (!this._basic) {
            const bars = this._bars = new BarSettings(this);
            window.add(bars.page());
            window.connect('notify::is-active', () => {
                if (window.is_active && !this._timer && !this._saving)
                    bars.reload().catch(() => {});
            });
        }
        window.add(this._behavior());
        window.add(this._look());
        this._dress();
        // Nothing typed at the last moment is lost.
        window.connect('close-request', () => {
            if (this._timer) {
                GLib.source_remove(this._timer);
                this._save();
            }
            this._undress();
            return false;
        });
    }

    _changed() {
        if (this._timer)
            GLib.source_remove(this._timer);
        this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 400, () => {
            this._save();
            return GLib.SOURCE_REMOVE;
        });
    }

    _save() {
        this._timer = 0;
        this._saving = true;
        (this._bars?.reload() ?? Promise.resolve()).catch(() => {}).then(async () => {
            const json = JSON.stringify(this._settings);
            await call('SetSettings', json);
            this._bars?.stored(JSON.parse(json));
        }).catch(e => this._say(`Not saved: ${e.message}`)).finally(() => (this._saving = false));
        // The desktop answers in a moment which shortcuts it could not take.
        if (this._ask)
            GLib.source_remove(this._ask);
        this._ask = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 500, () => {
            this._ask = 0;
            call('TakenShortcuts').then(json => {
                const taken = JSON.parse(json).map(shortcutText);
                if (taken.length)
                    this._say(`Already used by the system: ${taken.join(', ')}`);
            }).catch(() => {});
            return GLib.SOURCE_REMOVE;
        });
    }

    _support() {
        const group = new Adw.PreferencesGroup();
        const button = new Gtk.Button({
            label: '\u2665\ufe0e  Support MaxTheMiracle', css_classes: ['flat', 'dim-label'], halign: Gtk.Align.CENTER,
            tooltip_text: 'Opens ko-fi.com in your browser',
        });
        button.connect('clicked', () => {
            const link = new Gtk.UriLauncher({uri: SUPPORT});
            link.launch(this._window, null, (_, result) => {
                try {
                    link.launch_finish(result);
                    return;
                } catch {
                    // Without a working portal the browser is asked directly.
                }
                try {
                    Gio.AppInfo.launch_default_for_uri(SUPPORT, null);
                } catch (e) {
                    console.warn(`Window Shelf: no browser: ${e.message}`);
                    this._say(`No browser opened. The address is ${SUPPORT}`);
                }
            });
        });
        group.add(button);
        return group;
    }

    _say(text) {
        this._window.add_toast(new Adw.Toast({title: GLib.markup_escape_text(text, -1)}));
    }

    _switch(target, key, title, subtitle = '') {
        const row = new Adw.SwitchRow({title, subtitle, active: target[key]});
        row.connect('notify::active', () => {
            target[key] = row.active;
            this._changed();
        });
        return row;
    }

    _number(target, key, title, subtitle, max, {step = 1, scale = 1, digits = 0, min = 0} = {}) {
        const row = new Adw.SpinRow({
            title, subtitle, digits,
            adjustment: new Gtk.Adjustment({lower: min, upper: max, step_increment: step, page_increment: step * 10, value: target[key] / scale}),
        });
        row.connect('notify::value', () => {
            target[key] = Math.round(row.value * scale);
            this._changed();
        });
        return row;
    }

    _choice(target, key, title, options, after) {
        const row = new Adw.ComboRow({
            title, model: Gtk.StringList.new(options.map(o => o[1])),
            selected: Math.max(0, options.findIndex(o => o[0] === target[key])),
        });
        row.connect('notify::selected', () => {
            target[key] = options[row.selected][0];
            after?.();
            this._changed();
        });
        return row;
    }

    _shortcut(target, key, title) {
        const row = new Adw.ActionRow({title, activatable: true});
        const label = new Gtk.Label({label: shortcutText(target[key]), css_classes: ['dim-label']});
        const clear = new Gtk.Button({icon_name: 'edit-clear-symbolic', valign: Gtk.Align.CENTER, tooltip_text: 'Remove the shortcut', css_classes: ['flat']});
        const set = value => {
            target[key] = value;
            label.label = shortcutText(value);
            clear.sensitive = value !== '';
            this._changed();
        };
        clear.sensitive = target[key] !== '';
        clear.connect('clicked', () => set(''));
        row.add_suffix(label);
        row.add_suffix(clear);
        row.connect('activated', () => {
            const dialog = new Adw.AlertDialog({heading: title, body: 'Press the keys together, for example Super and J.\nEsc cancels.'});
            dialog.add_response('cancel', 'Cancel');
            const keys = new Gtk.EventControllerKey({propagation_phase: Gtk.PropagationPhase.CAPTURE});
            keys.connect('key-pressed', (_k, value, _code, state) => {
                const mods = state & Gtk.accelerator_get_default_mod_mask();
                if (!Gtk.accelerator_valid(value, mods))
                    return true;
                const name = Gtk.accelerator_name(value, mods);
                const strong = /<(Control|Primary|Alt|Super)>/.test(name) || /^(<Shift>)?F\d+$/.test(name);
                if (strong)
                    set(name);
                else if (!name.endsWith('Escape')) {
                    dialog.body = 'Add Ctrl, Alt or Super, so that typing keeps working.\nEsc cancels.';
                    return true;
                }
                dialog.close();
                return true;
            });
            dialog.add_controller(keys);
            dialog.present(this._window);
        });
        return row;
    }

    // COSMIC gives shortcuts only to its own settings, so a shortcut there runs this command.
    _command(title, target) {
        const text = () => `window-shelf toggle ${GLib.shell_quote(target())}`;
        const row = new Adw.ActionRow({title, subtitle: 'Copies a command for COSMIC Settings, Keyboard, Custom shortcuts', activatable: true});
        row.add_suffix(new Gtk.Image({icon_name: 'edit-copy-symbolic'}));
        row.connect('activated', () => {
            this._window.get_clipboard().set(text());
            this._window.add_toast(new Adw.Toast({title: GLib.markup_escape_text(`Copied: ${text()}`, -1)}));
        });
        return row;
    }

    _apps() {
        const page = new Adw.PreferencesPage({title: 'Apps', icon_name: 'view-grid-symbolic'});
        const add = new Gtk.Button({label: 'Add an app', css_classes: ['suggested-action'], valign: Gtk.Align.CENTER});
        add.connect('clicked', () => this._pickApp(add).catch(e => console.warn(e.message)));
        this._group = new Adw.PreferencesGroup({
            title: 'Apps that hide', description: 'Each one waits at its edge of the screen and comes back when you touch it.', header_suffix: add,
        });
        this._empty = new Adw.ActionRow({title: 'No apps yet', subtitle: 'Open the app you want to hide, then choose Add an app.'});
        this._group.add(this._empty);
        this._settings.rules.forEach(rule => this._addRule(rule));
        this._empty.visible = !this._settings.rules.length;
        page.add(this._group);
        page.add(this._support());
        return page;
    }

    _addRule(rule, open = false) {
        const side = () => SIDES.find(s => s[0] === rule.side)[1];
        // Names come from other apps, so they are shown as plain text.
        const row = new Adw.ExpanderRow({use_markup: false, subtitle: side(), expanded: open});
        row.title = rule.name;
        const name = new Adw.EntryRow({title: 'Name', text: rule.name});
        name.connect('changed', () => {
            rule.name = row.title = name.text;
            this._changed();
        });
        const title = new Adw.EntryRow({title: 'Only windows whose title contains', text: rule.title});
        title.connect('changed', () => {
            rule.title = title.text;
            this._changed();
        });
        const remove = buttonRow('Remove');
        remove.connect('activated', () => {
            this._settings.rules.splice(this._settings.rules.indexOf(rule), 1);
            this._group.remove(row);
            this._empty.visible = !this._settings.rules.length;
            this._changed();
        });
        for (const child of [
            this._choice(rule, 'side', 'Hide at', SIDES, () => (row.subtitle = side())),
            this._choice(rule, 'touch', 'Bring back with', TOUCHES),
            this._cosmic ? this._command('Shortcut to show or hide', () => rule.name || rule.id) : this._shortcut(rule, 'shortcut', 'Shortcut to show or hide'),
            this._basic ? null : this._number(rule, 'visible_pixels', 'Leave visible', 'Pixels that stay in sight while hidden', 400),
            this._number(rule, 'idle_seconds', 'Hide after', 'Seconds without using it. 0 uses the general value', 86400),
            this._number(rule, 'hold_ms', 'Hold at the edge', 'Milliseconds. 0 uses the general value', 10000, {step: 50}),
            this._cosmic ? null : this._switch(rule, 'always_on_top', 'Keep on top while visible'),
            this._switch(rule, 'inner_edges', 'Also hide between two monitors', 'Otherwise it uses an edge with nothing beside it'),
            this._switch(rule, 'paused', 'Do not hide by itself', 'The shortcut still works'),
            name, title, remove,
        ].filter(Boolean))
            row.add_row(child);
        this._group.add(row);
    }

    async _pickApp(button) {
        // This very window: GNOME's Extensions app, or our own on the other desktops.
        const seen = new Set(['org.gnome.shell.extensions.desktop', 'io.github.maxthemiracle.windowshelf.settings', ...this._settings.rules.map(r => r.app.toLowerCase())]);
        const found = [];
        for (const w of JSON.parse(await call('ListWindows'))) {
            const app = w.app || w.class;
            if (app && !seen.has(app.toLowerCase())) {
                seen.add(app.toLowerCase());
                found.push({app, title: w.title});
            }
        }
        const {default: Gio} = await import('gi://Gio');
        const {default: GioUnix} = await import('gi://GioUnix').catch(() => ({default: Gio}));
        const list = new Gtk.ListBox({css_classes: ['boxed-list'], selection_mode: Gtk.SelectionMode.NONE, margin_top: 12, margin_bottom: 12, margin_start: 12, margin_end: 12});
        const dialog = new Adw.Dialog({title: 'Choose an open app', content_width: 460, content_height: 420});
        for (const {app, title} of found) {
            const info = (GioUnix.DesktopAppInfo ?? Gio.DesktopAppInfo).new(app.endsWith('.desktop') ? app : `${app}.desktop`);
            const name = info?.get_display_name() ?? app;
            const row = new Adw.ActionRow({use_markup: false, subtitle_lines: 1, activatable: true});
            row.title = name;
            row.subtitle = title;
            row.add_prefix(new Gtk.Image({gicon: info?.get_icon() ?? Gio.ThemedIcon.new('application-x-executable'), pixel_size: 32}));
            row.connect('activated', () => {
                const rule = {id: GLib.uuid_string_random(), name, app, title: '', side: 'left', visible_pixels: 0, shortcut: '', touch: 'hover',
                    idle_seconds: 0, hold_ms: 0, animation_ms: 0, always_on_top: false, inner_edges: false, paused: false};
                this._settings.rules.push(rule);
                this._addRule(rule, true);
                this._empty.visible = false;
                this._changed();
                dialog.close();
            });
            list.append(row);
        }
        const view = new Adw.ToolbarView({content: found.length
            ? new Gtk.ScrolledWindow({child: list, hscrollbar_policy: Gtk.PolicyType.NEVER})
            : new Adw.StatusPage({icon_name: 'window-new-symbolic', title: 'Nothing to add', description: 'Open the app first, then come back here.'})});
        view.add_top_bar(new Adw.HeaderBar());
        dialog.child = view;
        dialog.present(button);
    }

    _behavior() {
        const s = this._settings, page = new Adw.PreferencesPage({title: 'Behavior', icon_name: 'preferences-system-symbolic'});
        const time = new Adw.PreferencesGroup({title: 'Timing'});
        time.add(this._number(s, 'idle_seconds', 'Hide after', 'Seconds without using the window', 86400, {min: 1}));
        time.add(this._number(s, 'hold_ms', 'Hold at the edge', 'Milliseconds before the window comes out', 10000, {step: 50}));
        const edge = new Adw.PreferencesGroup({title: 'Edges'});
        edge.add(this._switch(s, 'raise_on_edge', 'Bring a covered window to the front', 'Touching its edge again raises it instead of doing nothing'));
        if (!this._basic)
            edge.add(this._switch(s, 'previews', 'Show previews', 'When several windows hide at the same edge, choose from live pictures'));
        edge.add(this._cosmic ? this._command('Shortcut to show or hide all', () => 'all') : this._shortcut(s, 'show_all_shortcut', 'Shortcut to show or hide all'));
        page.add(time);
        page.add(edge);
        return page;
    }

    // The colors of the chosen look, for this window only.
    _dress() {
        const s = this._settings, display = Gdk.Display.get_default(), accent = (COLORS[s.accent] ?? COLORS.Cyan).split(',').map(Number);
        this._undress();
        const css = styleOf({look: s.look, background: s.look_background, accent}, GLib.path_get_dirname(GLib.filename_from_uri(import.meta.url)[0]), turn, Gtk.get_minor_version() < 16);
        if (!css)
            return;
        this._style = new Gtk.CssProvider();
        this._style.load_from_string(css);
        Gtk.StyleContext.add_provider_for_display(display, this._style, Gtk.STYLE_PROVIDER_PRIORITY_USER + 1);
        this._window.add_css_class('window-shelf-look');
        // Every look is dark, also on a light desktop.
        Adw.StyleManager.get_default().color_scheme = Adw.ColorScheme.FORCE_DARK;
    }

    _undress() {
        if (!this._style)
            return;
        Gtk.StyleContext.remove_provider_for_display(Gdk.Display.get_default(), this._style);
        this._style = null;
        this._window.remove_css_class('window-shelf-look');
        Adw.StyleManager.get_default().color_scheme = Adw.ColorScheme.DEFAULT;
    }

    _look() {
        const s = this._settings, page = new Adw.PreferencesPage({title: 'Look', icon_name: 'applications-graphics-symbolic'});
        const motion = new Adw.PreferencesGroup({title: 'Motion'});
        motion.add(this._choice(s, 'motion', 'Style', MOTIONS));
        motion.add(this._number(s, 'animation_ms', 'Duration', 'Milliseconds. 0 turns the slide off', 2000, {step: 20}));
        if (!this._kde)
            motion.add(this._switch(s, 'slide_minimize', 'Slide every window when minimizing', 'Also the ones that are not in the list'));
        const glow = new Adw.PreferencesGroup({title: this._cosmic ? 'Light' : 'Glow', description: this._cosmic ? 'COSMIC slides the windows itself, with its own speed.' : ''});
        if (!this._cosmic) {
            const style = this._choice(s, 'glow_style', 'Light', LIGHTS.map(l => [l, l === 'Around' ? 'Around the window' : l]));
            const on = this._switch(s, 'glow', 'Light on moving windows', this._kde ? '' : 'The bars use it too');
            on.connect('notify::active', () => (style.sensitive = on.active));
            style.sensitive = on.active;
            glow.add(on);
            if (!this._kde)
                glow.add(style);
        }
        glow.add(this._switch(s, 'edge_light', 'Light at the edge', 'Shows that the edge felt the pointer'));
        const accent = this._choice(s, 'accent', 'Color', Object.keys(COLORS).map(c => [c, c]), () => this._dress());
        glow.add(accent);
        const app = new Adw.PreferencesGroup({title: 'This window'});
        const back = this._choice(s, 'look_background', 'Background', [['Auto', 'From the look'], ...BACKGROUNDS.map(b => [b, b])], () => this._dress());
        const follow = () => (back.sensitive = !!LOOKS[s.look]);
        app.add(this._choice(s, 'look', 'Look', [['System', 'Same as the desktop'], ...Object.keys(LOOKS).map(l => [l, l])], () => {
            // Each look comes with its color, which can be changed afterwards.
            if (LOOKS[s.look])
                accent.selected = Object.keys(COLORS).indexOf(LOOKS[s.look][0]);
            follow();
            this._dress();
        }));
        app.add(back);
        follow();
        if (!this._cosmic)
            page.add(motion);
        page.add(glow);
        page.add(app);
        return page;
    }
}
