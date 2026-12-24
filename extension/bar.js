import Atk from 'gi://Atk';
import Cairo from 'cairo';
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {Wave, glowStyle} from './wave.js';
import {boxLayout, onClickOutside, onRightClick} from './compat.js';
import {barColors, paintBackdrop} from './backdrop.js';
import {COLORS, Spring, tune} from './motion.js';

// X11 does not always say that the pointer left for a window, so there it is looked at while something waits for it.
const X11 = Meta.is_wayland_compositor?.() === false;
const holds = actor => {
    const [x, y] = global.get_pointer(), [ax, ay] = actor.get_transformed_position(), [w, h] = actor.get_transformed_size();
    return actor.mapped && x >= ax && y >= ay && x < ax + w && y < ay + h;
};
const still = () => !St.Settings.get().enable_animations;

function openFile(target, context) {
    const uri = target.startsWith('/') ? GLib.filename_to_uri(target, null) : target;
    Gio.AppInfo.launch_default_for_uri_async(uri, context, null, (_o, result) => {
        try {
            Gio.AppInfo.launch_default_for_uri_finish(result);
        } catch (e) {
            Main.notifyError('Window Shelf', `It could not be opened: ${e.message}`);
        }
    });
}

function styled(actor) {
    actor.ensure_style?.();
    actor.get_children().forEach(styled);
}

// One Shelf Bar. The service says when it comes and goes; here it is drawn, moved and clicked.
export class Bar {
    constructor(options, look, folder, tell, remove) {
        Object.assign(this, {options, _look: look, _folder: folder, _tell: tell, _remove: remove});
        this._vertical = options.side === 'left' || options.side === 'right';
        this._accent = (COLORS[options.gold ? 'Gold' : look.accent] ?? COLORS.Cyan).split(',').map(Number);
        this._away = new Spring(1);
        this.shown = false;

        // It moves inside a box cut at its edge, so it comes out from behind the dock or the panel when they share the side.
        this._box = new Clutter.Actor({clip_to_allocation: true, visible: false});
        this._panel = new St.Widget({
            layout_manager: new Clutter.BinLayout(), reactive: true, track_hover: true,
            accessible_role: Atk.Role.TOOL_BAR, accessible_name: options.name,
        });
        this._panel.connect('notify::hover', () => this._hover());
        this._back = new St.DrawingArea({x_expand: true, y_expand: true});
        this._back.connect('repaint', () => this._paint());
        this._panel.add_child(this._back);
        this._scroll = new St.ScrollView({
            hscrollbar_policy: St.PolicyType.EXTERNAL, vscrollbar_policy: St.PolicyType.EXTERNAL,
            style: `padding: ${options.spacing}px;`, x_expand: true, y_expand: true,
        });
        this._panel.add_child(this._scroll);
        // The gap between the edge and the bar counts as the bar.
        this._gap = new St.Widget({reactive: true, track_hover: true});
        this._gap.connect('notify::hover', () => this._hover());
        this._box.add_child(this._gap);
        this._box.add_child(this._panel);
        this._colors();
        this._fill();
        this._panel.connect('scroll-event', (_a, event) => this._wheel(event));
        this._panel.connect('key-press-event', (_a, event) => this._key(event.get_key_symbol()));
        // Below the menus and the previews, above the windows.
        Main.layoutManager.addTopChrome(this._box, {trackFullscreen: !options.auto_hide});
        this._place();
        St.Settings.get().connectObject('notify::color-scheme', () => {
            this._colors();
            this._fill();
            this._back.queue_repaint();
        }, this);
        if (!options.reserve)
            global.display.connectObject('workareas-changed', () => this._place(), this);
        Shell.AppSystem.get_default().connectObject('app-state-changed', () => this._marks(), 'installed-changed', () => {
            this._fill();
            this._place();
        }, this);
    }

    _colors() {
        const light = St.Settings.get().color_scheme === St.SystemColorScheme.PREFER_LIGHT;
        this._paintWith = barColors(this.options, light, this._accent);
    }

    _paint() {
        const cr = this._back.get_context(), [w, h] = this._back.get_surface_size(), c = this._paintWith, o = this.options;
        const r = Math.min(o.radius, w / 2, h / 2), a = o.opacity / 100;
        cr.newSubPath();
        for (const [x, y, from] of [[w - r - 0.5, r + 0.5, -90], [w - r - 0.5, h - r - 0.5, 0], [r + 0.5, h - r - 0.5, 90], [r + 0.5, r + 0.5, 180]])
            cr.arc(x, y, r, from * Math.PI / 180, (from + 90) * Math.PI / 180);
        cr.closePath();
        const path = cr.copyPath(), fill = new Cairo.LinearGradient(0, 0, this._vertical ? w : w * 0.35, this._vertical ? h * 0.35 : h);
        fill.addColorStopRGBA(0, ...c.top.map(v => v / 255), a);
        fill.addColorStopRGBA(1, ...c.bottom.map(v => v / 255), a);
        cr.setSource(fill);
        cr.fillPreserve();
        cr.save();
        cr.clip();
        paintBackdrop(cr, this._folder, o.background, w, h, this._back.get_resource_scale(), this._accent);
        cr.restore();
        cr.newPath();
        cr.appendPath(path);
        cr.setSourceRGBA(...c.rim.map(v => v / 255), c.rimAlpha);
        cr.setLineWidth(1);
        cr.stroke();
        cr.$dispose();
    }

    _fill() {
        const o = this.options, tracks = [];
        this._buttons = [];
        const strip = boxLayout(!this._vertical, {
            x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER, x_expand: true, y_expand: true, style: `spacing: ${o.spacing}px;`,
        });
        for (let i = 0; i < o.tracks; i++) {
            tracks.push(boxLayout(this._vertical, {style: `spacing: ${o.spacing}px;`}));
            strip.add_child(tracks[i]);
        }
        let at = 0;
        o.items.forEach((item, index) => {
            const actor = this._item(item, index);
            if (actor)
                tracks[at++ % o.tracks].add_child(actor);
        });
        if (!at) {
            strip.add_child(new St.Label({text: 'Add apps in the settings', style: `color: ${this._paintWith.text}; padding: 8px;`}));
        }
        this._scroll.child?.destroy();
        this._scroll.child = new St.Viewport({layout_manager: new Clutter.BinLayout()});
        this._scroll.child.add_child(strip);
        this._marks();
    }

    _item(item, index) {
        const o = this.options, size = o.icon_size;
        if (item.kind === 'separator') {
            const rgb = this._paintWith.rim.join(',');
            return new St.Widget({
                style: `background-color: rgba(${rgb},0.35);`, x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER,
                width: this._vertical ? size : 1, height: this._vertical ? 1 : size,
            });
        }
        if (item.kind === 'spacer')
            return new St.Widget({width: this._vertical ? 1 : size / 2, height: this._vertical ? size / 2 : 1});
        let name = item.name, icon, app = null;
        if (item.kind === 'app') {
            // One that was uninstalled comes back by itself if it is installed again.
            app = Shell.AppSystem.get_default().lookup_app(item.target.endsWith('.desktop') ? item.target : `${item.target}.desktop`);
            if (!app)
                return null;
            name ||= app.get_name();
            icon = app.create_icon_texture(size);
        } else {
            const web = item.target.startsWith('http'), file = web ? null : item.target.startsWith('/') ? Gio.File.new_for_path(item.target) : Gio.File.new_for_uri(item.target);
            name ||= web ? item.target.replace(/^https?:\/\//, '') : file.get_basename();
            icon = new St.Icon({gicon: Gio.ThemedIcon.new(web ? 'web-browser' : 'text-x-generic'), icon_size: size});
            // Asked without waiting: the folder may be on a slow disk.
            file?.query_info_async('standard::icon', Gio.FileQueryInfoFlags.NONE, GLib.PRIORITY_LOW, null, (f, result) => {
                try {
                    const found = f.query_info_finish(result).get_icon();
                    if (found && button.get_stage())
                        icon.gicon = found;
                } catch {}
            });
        }
        const [r, g, b] = this._paintWith.hover, key = o.three_d
            ? `background-gradient-direction: vertical; background-gradient-start: rgba(${r},${g},${b},0.26); background-gradient-end: rgba(${r},${g},${b},0.07); box-shadow: 0 3px 5px 0 rgba(0,0,0,0.45); border-top: 1px solid rgba(${r},${g},${b},0.5);` : '';
        const plain = `border-radius: 8px; padding: 6px; ${key}`, lit = `${plain} background-color: rgba(${r},${g},${b},0.16);`;
        const content = boxLayout(o.labels !== 'beside', {style: `spacing: ${o.labels === 'beside' ? 9 : 4}px;`});
        const holder = new St.Widget({layout_manager: new Clutter.BinLayout(), x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER});
        icon.set_pivot_point(0.5, 0.5);
        holder.add_child(icon);
        const mark = new St.Widget({
            style: `background-color: rgb(${this._accent.join(',')}); border-radius: 2px;`, width: 8, height: 3, translation_y: 5,
            x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.END, x_expand: true, y_expand: true, opacity: 0,
        });
        holder.add_child(mark);
        content.add_child(holder);
        if (o.labels !== 'none') {
            const label = new St.Label({
                text: name, y_align: Clutter.ActorAlign.CENTER, x_align: o.labels === 'below' ? Clutter.ActorAlign.CENTER : Clutter.ActorAlign.START,
                style: `color: ${this._paintWith.text}; font-size: 11.5px; ${o.labels === 'below' ? `max-width: ${size + 40}px;` : 'width: 130px;'}`,
            });
            content.add_child(label);
        }
        const button = new St.Button({child: content, style: plain, can_focus: true, track_hover: true, accessible_name: name, button_mask: (St.ButtonMask.PRIMARY ?? St.ButtonMask.ONE) | (St.ButtonMask.MIDDLE ?? St.ButtonMask.TWO)});
        button.set_pivot_point(0.5, 0.5);
        Object.assign(button, {item, app, icon, mark, name, index});
        const glow = () => {
            const on = button.hover || button.has_key_focus();
            button.style = on ? lit + (button.has_key_focus() ? ` border: 2px solid rgb(${this._accent.join(',')}); padding: 4px;` : '') : plain;
            const scale = on ? o.three_d ? 1.24 : 1.14 : 1;
            icon.ease({scale_x: scale, scale_y: scale, duration: 160, mode: on ? Clutter.AnimationMode.EASE_OUT_BACK : Clutter.AnimationMode.EASE_OUT_QUAD});
            if (!on && o.three_d)
                button.ease({rotation_angle_x: 0, rotation_angle_y: 0, duration: 200, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
            this._tip(on && o.labels === 'none' ? button : null);
        };
        button.connect('notify::hover', glow);
        button.connect('key-focus-in', () => {
            glow();
            this._reveal(button);
        });
        button.connect('key-focus-out', glow);
        if (o.three_d) {
            // The key under the pointer leans towards it.
            button.connect('motion-event', (_a, event) => {
                const [x, y] = event.get_coords(), [bx, by] = button.get_transformed_position(), [w, h] = button.get_transformed_size();
                if (still() || !(w > 0))
                    return Clutter.EVENT_PROPAGATE;
                button.remove_transition('rotation-angle-x');
                button.remove_transition('rotation-angle-y');
                button.rotation_angle_y = Math.max(-1, Math.min(1, (x - bx) / w * 2 - 1)) * 20;
                button.rotation_angle_x = -Math.max(-1, Math.min(1, (y - by) / h * 2 - 1)) * 20;
                return Clutter.EVENT_PROPAGATE;
            });
        }
        button.connect('clicked', (_b, which) => this._open(button, which === 2 || (global.get_pointer()[2] & Clutter.ModifierType.CONTROL_MASK) !== 0));
        onRightClick(button, () => this._menu(button));
        this._buttons.push(button);
        return button;
    }

    _marks() {
        for (const {app, mark} of this._buttons)
            mark.opacity = app && app.state !== Shell.AppState.STOPPED ? 230 : 0;
    }

    _open(button, another) {
        const {item, app, icon} = button;
        this._release();
        if (!still()) {
            icon.ease({scale_x: 0.82, scale_y: 0.82, duration: 70, mode: Clutter.AnimationMode.EASE_OUT_QUAD, onComplete: () =>
                icon.ease({scale_x: 1, scale_y: 1, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_BACK})});
        }
        if (app && another && app.can_open_new_window())
            app.open_new_window(-1);
        else if (app)
            app.activate();
        else
            openFile(item.target, global.create_app_launch_context(0, -1));
        this._tell({type: 'bar_done', id: this.options.id});
    }

    _menu(button) {
        const {app, name, index} = button;
        this._closeMenu();
        this._tip(null);
        const side = {left: St.Side.LEFT, right: St.Side.RIGHT, top: St.Side.TOP, bottom: St.Side.BOTTOM}[this.options.side];
        const menu = new PopupMenu.PopupMenu(button, 0.5, side);
        menu.addAction(`Open ${name}`, () => this._open(button, false));
        if (app?.can_open_new_window())
            menu.addAction('New window', () => this._open(button, true));
        for (const action of app?.app_info?.list_actions() ?? []) {
            if (action !== 'new-window')
                menu.addAction(app.app_info.get_action_name(action), () => app.app_info.launch_action(action, global.create_app_launch_context(0, -1)));
        }
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        menu.addAction('Remove from this bar', () => this._remove(this.options.id, index));
        menu.addAction('Settings', () => Shell.AppSystem.get_default().lookup_app('window-shelf.desktop')?.activate());
        Main.uiGroup.add_child(menu.actor);
        this._popup = menu;
        this._popups ??= new PopupMenu.PopupMenuManager(this._panel);
        this._popups.addMenu(menu);
        // The bar stays while its menu is open.
        this._hover();
        menu.connect('open-state-changed', (_m, open) => {
            if (open || this._popup !== menu)
                return;
            this._popup = null;
            this._hover();
            GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                menu.destroy();
                return GLib.SOURCE_REMOVE;
            });
        });
        menu.open();
    }

    _closeMenu() {
        const menu = this._popup;
        this._popup = null;
        menu?.destroy();
    }

    // The name of what is under the pointer, when the bar has no labels.
    _tip(button) {
        this._name?.destroy();
        this._name = null;
        if (!button || this._popup || !this.shown)
            return;
        const tip = this._name = new St.Label({text: button.name, style_class: 'dash-label'});
        Main.layoutManager.uiGroup.add_child(tip);
        const [bx, by] = button.get_transformed_position(), [w, h] = button.get_transformed_size(), [, , tw, th] = tip.get_preferred_size(), gap = this.options.spacing + 8;
        const m = this._monitor, [x, y] = {
            left: [bx + w + gap, by + (h - th) / 2], right: [bx - tw - gap, by + (h - th) / 2],
            top: [bx + (w - tw) / 2, by + h + gap], bottom: [bx + (w - tw) / 2, by - th - gap],
        }[this.options.side];
        tip.set_position(Math.round(Math.max(m.x + 4, Math.min(m.x + m.width - tw - 4, x))), Math.round(y));
        tip.opacity = 0;
        tip.ease({opacity: 255, delay: 350, duration: 120, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
    }

    _place() {
        const o = this.options, index = o.on, m = Main.layoutManager.monitors[index];
        if (!m)
            return;
        this._monitor = m;
        const area = this._free(m, Main.layoutManager.getWorkAreaForMonitor(index)), room = this._vertical ? area.height : area.width;
        const longest = room - 2 * o.margin, glow = 28;
        this._panel.set_size(-1, -1);
        // While hidden nothing has its style yet, and without it every size is wrong.
        styled(this._panel);
        const [, , w, h] = this._scroll.child.get_first_child().get_preferred_size(), pad = 2 * o.spacing;
        const width = Math.ceil(Math.min(this._vertical ? area.width * 0.8 : longest, w + pad)), height = Math.ceil(Math.min(this._vertical ? longest : area.height * 0.8, h + pad));
        this._panel.set_size(width, height);
        // The box goes from the edge inwards, with room for the light on the inner side.
        const x = this._vertical ? o.side === 'left' ? area.x : area.x + area.width - width - o.margin - glow : area.x + Math.round((area.width - width) / 2) - glow;
        const y = this._vertical ? area.y + Math.round((area.height - height) / 2) - glow : o.side === 'top' ? area.y : area.y + area.height - height - o.margin - glow;
        this._box.set_position(x, y);
        this._box.set_size(width + (this._vertical ? o.margin + glow : 2 * glow), height + (this._vertical ? 2 * glow : o.margin + glow));
        this._home = [o.side === 'left' ? o.margin : glow, o.side === 'top' ? o.margin : glow];
        this._far = {left: [-(width + o.margin + glow), 0], right: [width + o.margin + glow, 0], top: [0, -(height + o.margin + glow)], bottom: [0, height + o.margin + glow]}[o.side];
        const {margin} = o;
        this._gap.set_position(o.side === 'right' ? glow + width : this._vertical ? 0 : glow, o.side === 'bottom' ? glow + height : this._vertical ? glow : 0);
        this._gap.set_size(this._vertical ? margin : width, this._vertical ? height : margin);
        this._move();
        this._reserve(m, area, width, height);
    }

    // The work area without the room this bar itself keeps, or the bar would step away from its own edge. What was taken
    // before is only ever lowered: two bars on one side would otherwise push each other further in, forever.
    _free(m, work) {
        const area = {x: work.x, y: work.y, width: work.width, height: work.height};
        if (!this.options.reserve)
            return area;
        const {side} = this.options, right = m.x + m.width, bottom = m.y + m.height;
        const taken = {left: area.x - m.x, right: right - area.x - area.width, top: area.y - m.y, bottom: bottom - area.y - area.height}[side];
        this._taken = Math.min(this._taken ?? taken, taken);
        const extra = taken - this._taken;
        area[this._vertical ? 'width' : 'height'] += extra;
        if (side === 'left')
            area.x -= extra;
        else if (side === 'top')
            area.y -= extra;
        return area;
    }

    // Asks for the room with an actor of its own, exactly from the edge of the monitor to the end of the bar.
    _reserve(m, area, width, height) {
        if (!this.options.reserve)
            return;
        const {side, margin} = this.options, right = m.x + m.width, bottom = m.y + m.height;
        const deep = {left: area.x - m.x + margin + width, right: right - area.x - area.width + margin + width, top: area.y - m.y + margin + height, bottom: bottom - area.y - area.height + margin + height}[side];
        const box = this._vertical
            ? [side === 'left' ? m.x : right - deep, area.y, deep, area.height]
            : [area.x, side === 'top' ? m.y : bottom - deep, area.width, deep];
        // Setting the same box again would announce new work areas, which leads back here.
        if (this._strut && box.every((n, i) => n === this._room[i]))
            return;
        this._room = box;
        const strut = this._strut ?? new Clutter.Actor();
        strut.set_position(box[0], box[1]);
        strut.set_size(box[2], box[3]);
        if (!this._strut) {
            this._strut = strut;
            Main.layoutManager.addChrome(strut, {affectsStruts: true, trackFullscreen: true});
        }
    }

    _move() {
        const at = this._away.value, fold = Math.max(0, Math.min(1, at));
        if (this.options.three_d) {
            // Hinged on its edge, like a door.
            const {side} = this.options;
            this._panel.set_pivot_point(side === 'left' ? 0 : side === 'right' ? 1 : 0.5, side === 'top' ? 0 : side === 'bottom' ? 1 : 0.5);
            this._panel[this._vertical ? 'rotation_angle_y' : 'rotation_angle_x'] = at * 86 * (side === 'left' || side === 'bottom' ? -1 : 1);
            this._panel.set_position(...this._home);
            this._panel.opacity = Math.round(255 * Math.min(1, (1 - fold) * 3));
            return;
        }
        const x = Math.round(this._home[0] + this._far[0] * at), y = Math.round(this._home[1] + this._far[1] * at);
        this._panel.set_position(x, y);
        this._wave?.place(x, y);
    }

    show(ms, keyboard) {
        const moving = this._go(0, this.options.three_d && ms ? Math.max(420, ms) : ms);
        this.shown = true;
        // Told again after a hide: the service starts over with each showing.
        this._over = false;
        this._hover();
        if (this._look.glow && moving && glowStyle(this._look) !== 'Around') {
            const [x, y] = this._home, [px, py] = global.get_pointer();
            this._wave?.destroy();
            if (ms && !still())
                this._wave = new Wave(this._box, {style: this._look.glow_style, accent: this._look.accent, side: this.options.side, ms: Math.max(700, ms + 350),
                    radius: this.options.radius, box: [x, y, this._panel.width, this._panel.height], pointer: [px - this._box.x - x, py - this._box.y - y], done: () => (this._wave = null)});
        } else if (this._look.glow && moving) {
            const rgb = this._accent.join(',');
            this._panel.style = `border-radius: ${this.options.radius}px; box-shadow: 0 0 22px 2px rgba(${rgb},0.8);`;
            this._lit = true;
        }
        if (keyboard)
            this._grab();
    }

    hide(ms) {
        this._release();
        this._closeMenu();
        this._tip(null);
        this.shown = false;
        this._go(1, this.options.three_d && ms ? Math.max(420, ms) : ms);
    }

    // False when it was already there.
    _go(target, ms) {
        const there = this._away.target === target && !this._clock && this._away.value === target;
        this._away.target = target;
        if (target === 0)
            this._box.show();
        this._stop();
        if (there)
            return false;
        if (!ms || still()) {
            this._end();
            return true;
        }
        const tuning = tune(ms, this._look.motion), pixels = Math.abs(this._far[0] + this._far[1]) || 1;
        let last = 0;
        this._clock = new Clutter.Timeline({actor: this._box, duration: Math.max(1500, ms * 4)});
        this._clock.connect('new-frame', (_t, elapsed) => {
            this._away.step(Math.max(0, elapsed - last) / 1000, ...tuning);
            last = elapsed;
            this._move();
            if (this._away.settled(0.5 / pixels, 20 / pixels))
                this._end();
        });
        this._clock.connect('completed', () => this._end());
        this._clock.start();
        return true;
    }

    _stop() {
        this._clock?.stop();
        this._clock = null;
    }

    _end() {
        this._stop();
        this._away.value = this._away.target;
        this._away.velocity = 0;
        this._move();
        this._box.visible = this.shown || this._away.target === 0;
        if (this._lit) {
            this._lit = false;
            this._panel.style = null;
        }
    }

    // Told once the pointer has settled: going from the gap to the bar is not leaving.
    _hover() {
        this._told ||= GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            this._told = 0;
            const over = !!this._popup || [this._panel, this._gap].some(a => a.hover && (!X11 || holds(a)));
            if (over !== this._over) {
                this._over = over;
                this._tell({type: over ? 'bar_enter' : 'bar_leave', id: this.options.id});
            }
            if (over && X11) {
                this._check ||= GLib.timeout_add(GLib.PRIORITY_DEFAULT, 300, () => {
                    this._hover();
                    if (this._over || this.shown && (this._panel.hover || this._gap.hover))
                        return GLib.SOURCE_CONTINUE;
                    this._check = 0;
                    return GLib.SOURCE_REMOVE;
                });
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    _reveal(button) {
        const bar = this._vertical ? this._scroll.vadjustment : this._scroll.hadjustment, box = button.get_allocation_box();
        const [from, to] = this._vertical ? [box.y1, box.y2] : [box.x1, box.x2];
        if (from < bar.value)
            bar.value = from;
        else if (to > bar.value + bar.page_size)
            bar.value = to - bar.page_size;
    }

    _wheel(event) {
        const bar = this._vertical ? this._scroll.vadjustment : this._scroll.hadjustment, step = this.options.icon_size;
        let by = {[Clutter.ScrollDirection.UP]: -step, [Clutter.ScrollDirection.LEFT]: -step, [Clutter.ScrollDirection.DOWN]: step, [Clutter.ScrollDirection.RIGHT]: step}[event.get_scroll_direction()] ?? 0;
        if (event.get_scroll_direction() === Clutter.ScrollDirection.SMOOTH) {
            const [dx, dy] = event.get_scroll_delta();
            by = (dx + dy) * step;
        }
        bar.value += by;
        return Clutter.EVENT_STOP;
    }

    // With the shortcut: arrows, Enter and Esc, and a click anywhere else ends it.
    _grab() {
        if (this._modal || !this._buttons.length)
            return;
        this._modal = Main.pushModal(this._panel, {actionMode: Shell.ActionMode.POPUP});
        // Everything goes to the bar meanwhile, also a click somewhere else.
        this._outside = onClickOutside(this._panel, () => this._tell({type: 'bar_done', id: this.options.id}));
        this._buttons[0].grab_key_focus();
    }

    _release() {
        if (!this._modal)
            return;
        this._outside();
        this._outside = null;
        const grab = this._modal;
        this._modal = null;
        Main.popModal(grab);
    }

    _key(symbol) {
        const now = this._buttons.findIndex(b => b.has_key_focus()), count = this._buttons.length;
        const step = {
            [Clutter.KEY_Right]: 1, [Clutter.KEY_Down]: 1, [Clutter.KEY_Tab]: 1, [Clutter.KEY_Left]: -1, [Clutter.KEY_Up]: -1, [Clutter.KEY_ISO_Left_Tab]: -1,
        }[symbol];
        if (symbol === Clutter.KEY_Escape) {
            this._release();
            this._tell({type: 'bar_done', id: this.options.id});
        } else if (step && count) {
            this._buttons[(now + step + count) % count].grab_key_focus();
        } else if (symbol === Clutter.KEY_Home || symbol === Clutter.KEY_End) {
            this._buttons.at(symbol === Clutter.KEY_Home ? 0 : -1)?.grab_key_focus();
        } else {
            return Clutter.EVENT_PROPAGATE;
        }
        return Clutter.EVENT_STOP;
    }

    destroy() {
        this._release();
        this._closeMenu();
        this._stop();
        if (this._told)
            GLib.source_remove(this._told);
        if (this._check)
            GLib.source_remove(this._check);
        this._name?.destroy();
        this._name = null;
        St.Settings.get().disconnectObject(this);
        global.display.disconnectObject(this);
        Shell.AppSystem.get_default().disconnectObject(this);
        this._strut?.destroy();
        this._box.destroy();
    }
}
