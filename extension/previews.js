import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const SIZE = 240;

// Several windows hidden at the same edge: live copies to choose from.
export class Previews {
    constructor(monitorIndex, side, windows, pick, closed) {
        const m = Main.layoutManager.monitors[monitorIndex], across = side === 'left' || side === 'right';
        this._closed = closed;
        this._box = new St.BoxLayout({
            style: 'background-color: rgba(20,20,24,0.92); border-radius: 16px; padding: 12px; spacing: 12px;',
            orientation: across ? Clutter.Orientation.VERTICAL : Clutter.Orientation.HORIZONTAL,
            reactive: true, track_hover: true,
        });
        // As many as fit; the size shrinks before any is left out.
        const room = ((across ? m.height : m.width) - 48) / windows.length - 12;
        const size = Math.max(90, Math.min(SIZE, across ? (room - 34) * 1.6 : room - 16));
        for (const window of windows) {
            const frame = window.get_buffer_rect();
            const scale = Math.min(size / Math.max(1, frame.width), size * 0.62 / Math.max(1, frame.height), 1);
            const clone = new Clutter.Clone({
                source: window.get_compositor_private(),
                width: frame.width * scale, height: frame.height * scale,
                x_align: Clutter.ActorAlign.CENTER, x_expand: true,
            });
            const title = window.get_title() ?? '';
            const content = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, style: 'spacing: 6px;', width: size});
            content.add_child(clone);
            content.add_child(new St.Label({text: title, x_align: Clutter.ActorAlign.CENTER, style: 'font-size: 11px; color: white;'}));
            const button = new St.Button({child: content, style_class: 'button', can_focus: true, accessible_name: title});
            button.connect('clicked', () => {
                this.close();
                pick(window);
            });
            this._box.add_child(button);
        }
        Main.layoutManager.addTopChrome(this._box);
        const [, , width, height] = this._box.get_preferred_size();
        const center = [m.x + (m.width - width) / 2, m.y + (m.height - height) / 2];
        this._box.set_position(...{
            left: [m.x + 8, center[1]], right: [m.x + m.width - width - 8, center[1]],
            top: [center[0], m.y + 8], bottom: [center[0], m.y + m.height - height - 8],
        }[side].map(Math.round));
        this._box.connect('notify::hover', () => this._wait(this._box.hover ? 0 : 500));
        this._wait(4000);
    }

    _wait(ms) {
        if (this._timer)
            GLib.source_remove(this._timer);
        this._timer = ms ? GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            this._timer = 0;
            this.close();
            return GLib.SOURCE_REMOVE;
        }) : 0;
    }

    close() {
        if (!this._box)
            return;
        this._wait(0);
        const box = this._box;
        this._box = null;
        box.destroy();
        this._closed();
    }
}
