import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import {Extension, InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Bar} from './bar.js';
import {Edges} from './edges.js';
import {call, Link} from './link.js';
import {Previews} from './previews.js';
import {Slide} from './slide.js';

// A hidden window is a minimized one. If this extension or its service ever stops, the dock and Alt+Tab
// still bring every window back.
export default class WindowShelf extends Extension {
    enable() {
        this._windows = new Map();  // id -> {window, signals, title timer}
        this._slides = new Map();   // Meta.Window -> Slide
        this._clear = new Set();    // windows whose actor is transparent while the copy comes in
        this._quiet = new Set();    // windows whose GNOME animation is skipped
        this._keys = new Map();     // accelerator -> name
        this._above = new Set();
        this._bars = new Map();     // id -> Bar
        this._look = {motion: 'smooth', accent: 'Cyan', glow: true, glow_style: 'Around'};
        this._edges = new Edges(event => {
            const wanted = event.type === 'edge_left' || (Main.actionMode === Shell.ActionMode.NORMAL && !event.fullscreen);
            if (wanted)
                this._link.send(event);
            return wanted;
        });

        const quiet = this._quiet;
        this._injections = new InjectionManager();
        this._injections.overrideMethod(Object.getPrototypeOf(Main.wm), '_shouldAnimateActor', original => function (actor, types) {
            return !quiet.has(actor.meta_window) && original.call(this, actor, types);
        });

        for (const actor of global.get_window_actors())
            this._track(actor.meta_window);
        global.display.connectObject(
            'window-created', (_d, window) => this._track(window),
            'window-entered-monitor', (_d, _m, window) => this._changed(window),
            'notify::focus-window', () => this._link.send({type: 'focus', id: this._focus()}),
            'accelerator-activated', (_d, action) => {
                const name = this._keys.get(action);
                if (name)
                    this._link.send({type: 'shortcut', name});
            }, this);
        Main.layoutManager.connectObject('monitors-changed', () => {
            this._dropSlides();
            this._dropBars();
            this._link.send({type: 'monitors', monitors: this._monitors(), primary: Main.layoutManager.primaryIndex});
        }, this);

        this._link = new Link(() => this._hello(), actions => actions.forEach(a => this._act(a)));
    }

    disable() {
        this._link.close();
        global.display.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        for (const entry of [...this._windows.values()])
            this._untrack(entry);
        this._previews?.close();
        this._dropBars();
        this._dropSlides();
        this._edges.clear();
        this._setKeys([]);
        for (const window of this._above)
            window.unmake_above();
        this._injections.clear();
        this._link = this._edges = this._injections = this._previews = null;
        this._bars = this._windows = this._slides = this._quiet = this._keys = this._above = this._clear = null;
    }

    _hello() {
        this._link.send({
            type: 'hello',
            monitors: this._monitors(),
            primary: Main.layoutManager.primaryIndex,
            windows: [...this._windows.values()].map(e => this._describe(e.window)),
            focus: this._focus(),
        });
    }

    _monitors() {
        return Main.layoutManager.monitors.map(({x, y, width, height}) => ({x, y, width, height}));
    }

    // A dialog counts as its app window.
    _focus() {
        const window = global.display.focus_window?.find_root_ancestor();
        return window && this._windows.has(window.get_id()) ? window.get_id() : null;
    }

    _describe(window) {
        const app = Shell.WindowTracker.get_default().get_window_app(window);
        return {
            id: window.get_id(),
            app: app && !app.is_window_backed() ? app.get_id() : '',
            class: window.get_wm_class() ?? '',
            title: window.get_title() ?? '',
            monitor: Math.max(0, window.get_monitor()),
            minimized: window.minimized,
        };
    }

    _track(window) {
        if (window.get_window_type() !== Meta.WindowType.NORMAL || window.is_skip_taskbar() || window.is_override_redirect())
            return;
        const id = window.get_id();
        if (this._windows.has(id))
            return;
        const entry = {id, window, signals: [], timer: 0};
        const on = (signal, handler) => entry.signals.push(window.connect(signal, handler));
        // Titles can change many times a second.
        for (const property of ['title', 'wm-class', 'gtk-application-id'])
            on(`notify::${property}`, () => this._changed(window));
        on('notify::minimized', () => this._minimized(entry));
        on('unmanaged', () => {
            this._untrack(entry);
            this._link?.send({type: 'closed', id});
        });
        this._windows.set(id, entry);
        this._link?.send({type: 'window', window: this._describe(window)});
        this._changed(window);
    }

    _changed(window) {
        const entry = this._windows.get(window.get_id());
        if (!entry || entry.timer)
            return;
        entry.timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 250, () => {
            entry.timer = 0;
            this._link.send({type: 'window', window: this._describe(window)});
            return GLib.SOURCE_REMOVE;
        });
    }

    _untrack(entry) {
        if (entry.timer)
            GLib.source_remove(entry.timer);
        entry.signals.forEach(id => entry.window.disconnect(id));
        this._windows.delete(entry.id);
        this._quiet.delete(entry.window);
        this._above.delete(entry.window);
    }

    _minimized(entry) {
        const {window} = entry, {minimized} = window, plan = entry.plan;
        entry.plan = null;
        if (plan) {
            this._move(window, minimized, plan);
        } else if (this._look.slide_minimize && this._onScreen(window)) {
            this._move(window, minimized, {side: 'bottom', ms: this._look.animation_ms});
        } else {
            // GNOME animates this one, so nothing of ours stays in its way.
            this._slides.get(window)?.destroy();
        }
        this._link.send({type: minimized ? 'minimized' : 'restored', id: entry.id});
    }

    _onScreen(window) {
        return window.located_on_workspace(global.workspace_manager.get_active_workspace()) && !Main.overview.visible;
    }

    _move(window, hidden, plan) {
        const actor = window.get_compositor_private();
        if (!actor)
            return;
        this._quiet.add(window);
        let slide = this._slides.get(window);
        if (!slide) {
            slide = new Slide(window, this._look, (which, resting) => this._arrived(which, resting));
            this._slides.set(window, slide);
        }
        // GNOME may still be animating it. Stopping that lets GNOME put the actor back as it was.
        actor.remove_all_transitions();
        if (hidden) {
            this._opaque(window);
        } else {
            this._clear.add(window);
            actor.opacity = 0;
        }
        slide.go(hidden, {...plan, from: hidden ? 0 : 1, onPick: () => this._link.send({type: 'pick', id: window.get_id()})});
    }

    _arrived(slide, resting) {
        const {window} = slide;
        if (this._slides?.get(window) !== slide)
            return;
        this._opaque(window);
        if (resting)
            return;
        this._slides.delete(window);
        // GNOME starts its own animation just before the next frame, so with no motion of ours this has to wait for it.
        const quiet = this._quiet;
        global.compositor.get_laters().add(Meta.LaterType.IDLE, () => {
            if (!this._slides?.has(window))
                quiet.delete(window);
            return false;
        });
    }

    _opaque(window) {
        const actor = window.get_compositor_private();
        if (this._clear.delete(window) && actor)
            actor.opacity = 255;
    }

    _dropSlides() {
        for (const slide of [...this._slides.values()])
            slide.destroy();
    }

    _dropBars() {
        for (const bar of this._bars.values())
            bar.destroy();
        this._bars.clear();
    }

    // Only the bars that changed are made again.
    _setBars(bars) {
        const look = JSON.stringify([this._look.accent, this._look.glow, this._look.glow_style, this._look.motion]);
        const key = bar => JSON.stringify(bar) + look;
        for (const [id, bar] of [...this._bars]) {
            if (!bars.some(b => b.id === id && key(b) === bar.key)) {
                bar.destroy();
                this._bars.delete(id);
            }
        }
        for (const options of bars) {
            if (this._bars.has(options.id))
                continue;
            const bar = new Bar(options, this._look, this.path, event => this._link?.send(event), (id, index) => this._removeItem(id, index));
            bar.key = key(options);
            this._bars.set(options.id, bar);
        }
    }

    async _removeItem(id, index) {
        try {
            const settings = JSON.parse(await call('GetSettings'));
            settings.bars.find(b => b.id === id)?.items.splice(index, 1);
            await call('SetSettings', JSON.stringify(settings));
        } catch (e) {
            console.warn(`Window Shelf: ${e.message}`);
        }
    }

    _act(action) {
        const entry = this._windows.get(action.id), window = entry?.window;
        switch (action.type) {
        case 'configure':
            this._look = action;
            this._edges.set(action.edges);
            this._setKeys(action.shortcuts);
            this._setBars(action.bars);
            break;
        case 'show_bar':
            this._bars.get(action.id)?.show(action.animation_ms, action.keyboard);
            break;
        case 'hide_bar':
            this._bars.get(action.id)?.hide(action.animation_ms);
            break;
        case 'hide':
            if (!window || window.minimized)
                break;
            if (this._above.delete(window))
                window.unmake_above();
            if (window.can_minimize()) {
                entry.plan = {side: action.side, ms: action.animation_ms, visiblePixels: action.visible_pixels};
                window.minimize();
            } else {
                // It has to be known as visible, or its edge would try to bring it.
                this._link.send({type: 'restored', id: action.id});
            }
            break;
        case 'show':
            if (window)
                this._show(entry, action);
            break;
        case 'rest':
            if (window?.minimized && !this._slides.has(window) && action.visible_pixels > 0)
                this._move(window, true, {side: action.side, ms: 0, visiblePixels: action.visible_pixels});
            else if (action.visible_pixels === 0 && this._slides.get(window)?.resting)
                this._slides.get(window).destroy();
            break;
        case 'raise':
            window?.activate(global.display.get_current_time_roundtrip());
            break;
        case 'light':
            this._edges.light(action.monitor, action.side, action.ms, this._look);
            break;
        case 'light_off':
            this._edges.lightOff();
            break;
        case 'previews': {
            const windows = action.ids.map(id => this._windows.get(id)?.window).filter(w => w?.get_compositor_private());
            this._previews?.close();
            if (windows.length) {
                this._previews = new Previews(action.monitor, action.side, windows,
                    w => this._link.send({type: 'pick', id: w.get_id()}), () => (this._previews = null));
            }
            break;
        }
        }
    }

    _show(entry, {side, animation_ms, activate, above}) {
        const {window} = entry, workspace = global.workspace_manager.get_active_workspace();
        if (!window.located_on_workspace(workspace))
            window.change_workspace(workspace);
        if (window.minimized) {
            entry.plan = {side, ms: animation_ms};
            window.unminimize();
        }
        if (above && !window.is_above()) {
            window.make_above();
            this._above.add(window);
        }
        if (activate)
            window.activate(global.display.get_current_time_roundtrip());
        else
            window.raise();
    }

    _setKeys(shortcuts) {
        for (const action of this._keys.keys()) {
            Main.wm.allowKeybinding(Meta.external_binding_name_for_action(action), Shell.ActionMode.NONE);
            global.display.ungrab_accelerator(action);
        }
        this._keys.clear();
        const taken = [];
        for (const {name, keys} of shortcuts) {
            const action = global.display.grab_accelerator(keys, Meta.KeyBindingFlags.NONE);
            if (action === Meta.KeyBindingAction.NONE) {
                taken.push(keys);
                continue;
            }
            Main.wm.allowKeybinding(Meta.external_binding_name_for_action(action), Shell.ActionMode.NORMAL);
            this._keys.set(action, name);
        }
        if (shortcuts.length)
            this._link.send({type: 'taken', keys: taken});
    }
}
