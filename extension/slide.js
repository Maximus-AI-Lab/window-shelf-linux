import Clutter from 'gi://Clutter';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {COLORS, Spring, travel, tune} from './motion.js';
import {Wave, glowStyle} from './wave.js';

const still = () => {
    const settings = St.Settings.get();
    return !settings.enable_animations;
};

// A live copy of a window that moves in place of it, cut at the edges of its monitor.
// The real window is only transparent while the copy is on its way in.
export class Slide {
    constructor(window, look, done) {
        this.window = window;
        this._actor = window.get_compositor_private();
        this._look = look;
        this._done = done;
        this._spring = new Spring(0);
        this._box = new Clutter.Actor({clip_to_allocation: true});
        if (look.glow && glowStyle(look) === 'Around') {
            const rgb = COLORS[look.accent] ?? COLORS.Cyan;
            this._glow = new St.Widget({
                style: `border-radius: 14px; border: 2px solid rgba(${rgb},0.9); background-color: rgba(${rgb},0.05); box-shadow: 0 0 40px 8px rgba(${rgb},0.75);`,
                opacity: 0,
            });
            this._box.add_child(this._glow);
        }
        this._clone = new Clutter.Clone({source: this._actor});
        this._box.add_child(this._clone);
        Main.layoutManager.uiGroup.insert_child_above(this._box, global.window_group);
        this._sourceGone = this._actor.connect('destroy', () => this.destroy());
    }

    get resting() {
        return !this._timeline && this._hidden;
    }

    _measure(side, visiblePixels) {
        this._monitor = Main.layoutManager.monitors[this.window.get_monitor()] ?? Main.layoutManager.primaryMonitor;
        this._frame = this.window.get_frame_rect();
        const buffer = this.window.get_buffer_rect();
        this._buffer = buffer;
        this._travel = travel(side, this._monitor, this._frame, buffer, visiblePixels);
        this._box.set_position(this._monitor.x, this._monitor.y);
        this._box.set_size(this._monitor.width, this._monitor.height);
        this._clone.set_size(buffer.width, buffer.height);
        this._glow?.set_size(this._frame.width, this._frame.height);
    }

    // hidden: where it goes. from: where it starts when it is not already moving (0 in place, 1 hidden).
    go(hidden, {side, ms, visiblePixels = 0, from, onPick}) {
        const fresh = this._hidden === undefined;
        this._hidden = hidden;
        this._keep = hidden && visiblePixels > 0;
        // Coming back uses the way it left, so a turn half way does not jump.
        if (fresh || hidden)
            this._measure(side, visiblePixels);
        if (fresh)
            this._spring.value = from;
        this._spring.target = hidden ? 1 : 0;
        this._tuning = tune(ms, this._look.motion);
        this._setPick(this._keep ? onPick : null);
        this._place();
        this._lightUp(side, ms);
        this._stopClock();
        if (ms === 0 || still()) {
            this._finish();
            return;
        }
        // The spring ends it; the length of the clock is only the limit that forces the end.
        this._timeline = new Clutter.Timeline({actor: this._box, duration: Math.max(1500, ms * 4)});
        let last = 0;
        this._timeline.connect('new-frame', (_t, elapsed) => {
            this._spring.step(Math.max(0, elapsed - last) / 1000, ...this._tuning);
            last = elapsed;
            this._place();
            const pixels = Math.abs(this._travel[0] + this._travel[1]) || 1;
            if (this._spring.settled(0.5 / pixels, 20 / pixels))
                this._finish();
        });
        this._timeline.connect('completed', () => this._finish());
        this._timeline.start();
    }

    // The light runs inside the window, from the pointer, and may outlast the slide.
    _lightUp(side, ms) {
        const wave = this._wave;
        this._wave = null;
        wave?.destroy();
        if (!this._look.glow || this._glow || !ms || still())
            return;
        // Seen from where the window rests, as the pointer does not move with it.
        const f = this._frame, [px, py] = global.get_pointer(), pointer = [px - f.x, py - f.y];
        this._wave = new Wave(this._box, {
            style: this._look.glow_style, accent: this._look.accent, side, ms: this._hidden ? Math.max(450, ms * 2) : Math.max(700, ms + 350),
            box: [f.x - this._monitor.x, f.y - this._monitor.y, f.width, f.height], pointer, done: () => {
                this._wave = null;
                if (this._lingers)
                    this.destroy();
            },
        });
        this._place();
    }

    _setPick(onPick) {
        if (this._pickId)
            this._clone.disconnect(this._pickId);
        this._pickId = onPick ? this._clone.connect('button-press-event', () => {
            onPick();
            return Clutter.EVENT_STOP;
        }) : 0;
        this._clone.reactive = !!onPick;
    }

    _place() {
        const at = this._spring.value;
        const x = this._travel[0] * at - this._monitor.x, y = this._travel[1] * at - this._monitor.y;
        this._clone.set_position(Math.round(this._buffer.x + x), Math.round(this._buffer.y + y));
        this._wave?.place(Math.round(this._frame.x + x), Math.round(this._frame.y + y));
        if (this._glow) {
            this._glow.set_position(Math.round(this._frame.x + x), Math.round(this._frame.y + y));
            this._glow.opacity = Math.round(255 * Math.sin(Math.PI * Math.min(1, Math.max(0, 0.15 + at * 0.7))));
        }
    }

    _stopClock() {
        this._timeline?.stop();
        this._timeline = null;
    }

    _finish() {
        this._stopClock();
        this._spring.value = this._spring.target;
        this._spring.velocity = 0;
        this._place();
        if (this._keep) {
            this._glow?.set_opacity(0);
            this._done(this, true);
            return;
        }
        this._done(this, false);
        if (this._wave && !this._hidden && !this._gone) {
            this._clone.hide();
            this._lingers = true;
            return;
        }
        const glow = this._hidden ? null : this._glow;
        if (!glow || still()) {
            this.destroy();
            return;
        }
        // The light goes out around the window that has just arrived. The copy stays over the light, or it would tint the window.
        glow.ease({opacity: 0, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_QUAD, onStopped: () => this.destroy()});
    }

    destroy() {
        if (this._gone)
            return;
        this._gone = true;
        this._stopClock();
        this._wave?.destroy();
        this._actor.disconnect(this._sourceGone);
        this._done(this, false);
        this._box.destroy();
    }
}
