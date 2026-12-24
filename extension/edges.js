import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {COLORS} from './motion.js';

const X11 = Meta.is_wayland_compositor?.() === false;

function line(side, m) {
    const right = m.x + m.width, bottom = m.y + m.height;
    switch (side) {
    case 'left': return {x1: m.x, x2: m.x, y1: m.y, y2: bottom, directions: Meta.BarrierDirection.POSITIVE_X};
    case 'right': return {x1: right, x2: right, y1: m.y, y2: bottom, directions: Meta.BarrierDirection.NEGATIVE_X};
    case 'top': return {x1: m.x, x2: right, y1: m.y, y2: m.y, directions: Meta.BarrierDirection.POSITIVE_Y};
    default: return {x1: m.x, x2: right, y1: bottom, y2: bottom, directions: Meta.BarrierDirection.NEGATIVE_Y};
    }
}

function strip(side, m, depth) {
    switch (side) {
    case 'left': return [m.x, m.y, depth, m.height];
    case 'right': return [m.x + m.width - depth, m.y, depth, m.height];
    case 'top': return [m.x, m.y, m.width, depth];
    default: return [m.x, m.y + m.height - depth, m.width, depth];
    }
}

// Tells when the pointer touches an edge. Mutter does the watching: nothing here runs while the mouse just moves.
export class Edges {
    // report says whether the event was wanted at that moment.
    constructor(report) {
        this._report = report;
        this._parts = [];
        this._watching = new Set();
    }

    set(watches) {
        this.clear();
        for (const {monitor, side, click, inner} of watches) {
            const m = Main.layoutManager.monitors[monitor];
            if (!m)
                continue;
            const send = type => this._report({type, monitor, side,
                ...type === 'edge_left' ? {} : {fullscreen: global.display.get_monitor_in_fullscreen(monitor)}});
            if (!click && !inner) {
                // On an outer edge a barrier feels the push and leaves every click to the app below.
                const barrier = new Meta.Barrier({backend: global.backend, ...line(side, m)});
                // Every movement along the edge is a hit; one report is enough.
                let touching = false;
                barrier.connect('hit', () => {
                    if (touching)
                        return;
                    touching = send('edge');
                    if (touching && X11)
                        this._watch(side, m, () => touching, () => {
                            touching = false;
                            send('edge_left');
                        });
                });
                barrier.connect('left', () => {
                    if (touching)
                        send('edge_left');
                    touching = false;
                });
                this._parts.push(barrier);
                continue;
            }
            // Wide enough to stop on when the pointer can go on to the next monitor.
            const [x, y, width, height] = strip(side, m, inner ? 3 : 1);
            const area = new Clutter.Actor({reactive: true, x, y, width, height});
            area.connect(click ? 'button-press-event' : 'enter-event', () => {
                send(click ? 'edge_click' : 'edge');
                return click ? Clutter.EVENT_STOP : Clutter.EVENT_PROPAGATE;
            });
            if (!click)
                area.connect('leave-event', () => send('edge_left'));
            Main.layoutManager.addTopChrome(area);
            this._parts.push(area);
        }
    }

    // X11 may keep to itself that the pointer left, so there it is looked at while it is at the edge.
    _watch(side, m, touching, left) {
        const id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 200, () => {
            const [x, y] = global.get_pointer();
            const away = {left: x - m.x, right: m.x + m.width - 1 - x, top: y - m.y, bottom: m.y + m.height - 1 - y}[side];
            if (touching() && away < 12)
                return GLib.SOURCE_CONTINUE;
            this._watching.delete(id);
            if (touching())
                left();
            return GLib.SOURCE_REMOVE;
        });
        this._watching.add(id);
    }

    light(monitor, side, ms, look) {
        this.lightOff();
        const m = Main.layoutManager.monitors[monitor];
        if (!m)
            return;
        const rgb = COLORS[look.accent] ?? COLORS.Cyan, across = side === 'left' || side === 'right';
        const [px, py] = global.get_pointer(), length = 280, depth = 18;
        const [x, y] = strip(side, m, depth);
        const towards = side === 'left' || side === 'top';
        const [start, end] = towards ? ['0.85', '0'] : ['0', '0.85'];
        const round = {left: '0 140px 140px 0', right: '140px 0 0 140px', top: '0 0 140px 140px', bottom: '140px 140px 0 0'}[side];
        const light = new St.Widget({
            style: `background-gradient-direction: ${across ? 'horizontal' : 'vertical'}; background-gradient-start: rgba(${rgb},${start}); background-gradient-end: rgba(${rgb},${end}); border-radius: ${round};`,
            x: across ? x : Math.max(m.x, Math.min(m.x + m.width - length, px - length / 2)),
            y: across ? Math.max(m.y, Math.min(m.y + m.height - length, py - length / 2)) : y,
            width: across ? depth : length,
            height: across ? length : depth,
            opacity: 0,
        });
        light.set_pivot_point(0.5, 0.5);
        light[across ? 'scale_y' : 'scale_x'] = 0.2;
        Main.layoutManager.uiGroup.add_child(light);
        light.ease({opacity: 255, scale_x: 1, scale_y: 1, duration: ms, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        this._light = light;
    }

    lightOff() {
        const light = this._light;
        this._light = null;
        light?.ease({opacity: 0, duration: 160, mode: Clutter.AnimationMode.EASE_OUT_QUAD, onStopped: () => light.destroy()});
    }

    clear() {
        for (const part of this._parts)
            part.destroy();
        this._parts = [];
        this._watching.forEach(id => GLib.source_remove(id));
        this._watching.clear();
        this._light?.destroy();
        this._light = null;
    }
}
