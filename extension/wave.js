// Light that starts at the pointer and spreads inside a window until it is gone: the styles of native/Engine/Wave.h in the
// Windows app, as one small program for the graphics card. It draws only while the light lasts.
import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import GObject from 'gi://GObject';
import Shell from 'gi://Shell';
import St from 'gi://St';
import {COLORS} from './motion.js';

export const STYLES = ['Around', 'Ripple', 'Border', 'Scan', 'Sparks', 'Dots', 'Soft', 'Comet', 'Neon', 'Aurora'];

const HEAD = `
uniform vec4 ws_box;   // width, height, where the pointer is
uniform vec4 ws_go;    // spread, strength, time, style
uniform vec4 ws_tint;  // color, side
uniform vec4 ws_far;   // farthest corner, longest way along the border, boost, corner radius
uniform vec4 ws_tip;   // head of the comet, where the pointer is along the border

float ws_line(float d, float width) { return clamp(width * 0.5 + 0.5 - abs(d), 0.0, 1.0); }
float ws_over(float a, float b) { return a + b * (1.0 - a); }
float ws_rand(float n) { return fract(sin(n * 12.9898) * 43758.5453); }
vec3 ws_turn(vec3 c, float degrees) {
  float a = radians(degrees), k = cos(a), s = sin(a);
  return clamp(vec3(
    dot(c, vec3(.213 + k * .787 - s * .213, .715 - k * .715 - s * .715, .072 - k * .072 + s * .928)),
    dot(c, vec3(.213 - k * .213 + s * .143, .715 + k * .285 + s * .140, .072 - k * .072 - s * .283)),
    dot(c, vec3(.213 - k * .213 - s * .787, .715 - k * .715 + s * .715, .072 + k * .928 + s * .072))), 0.0, 1.0);
}
float ws_ring(float d, float r, float alpha) {
  float e = d - r, a = 0.07 * ws_line(e, 14.0);
  a = ws_over(a, 0.14 * ws_line(e, 7.0));
  a = ws_over(a, 0.3 * ws_line(e, 3.5));
  return alpha * ws_over(a, ws_line(e, 1.4));
}
float ws_soft(float d, float r, float reach, float alpha, float within) {
  float outer = r + reach, m = r / outer, x = d / outer;
  if (x >= 1.0) return 0.0;
  if (x > m) return alpha * (1.0 - x) / (1.0 - m);
  if (x > 0.55 * m) return mix(within, alpha, (x / m - 0.55) / 0.45);
  return within * x / max(0.0001, 0.55 * m);
}
vec4 ws_mix(vec4 under, vec3 c, float a) { return vec4(c * a, a) + under * (1.0 - a); }
`;

const CODE = `
vec2 size = ws_box.xy, from = ws_box.zw, p = cogl_tex_coord_in[0].xy * size;
float spread = ws_go.x, alpha = ws_go.y, t = ws_go.z, kind = ws_go.w;
vec3 tint = ws_tint.rgb;
float far = ws_far.x, radius = max(1.0, far * spread), d = distance(p, from);
float l = p.x, r = size.x - p.x, u = p.y, b = size.y - p.y, edge = min(min(l, r), min(u, b)), around = 2.0 * (size.x + size.y);
float s = edge == u ? p.x : edge == r ? size.x + p.y : edge == b ? 2.0 * size.x + size.y - p.x : around - p.y;
float ahead = mod(s - ws_tip.z + around, around);
vec4 light = vec4(0.0);
if (kind < 1.5) {
  light = ws_mix(light, tint, ws_ring(d, radius, alpha));
  light = ws_mix(light, tint, ws_ring(d, radius * 0.86, alpha * 0.3));
} else if (kind < 2.5) {
  float behind = ws_far.y * spread - min(ahead, around - ahead), tail = ws_far.y * 0.3;
  if (behind >= 0.0 && behind < tail) {
    float a = (1.0 - behind / tail) * min(1.0, alpha * 2.0);
    light = ws_mix(light, tint, a * ws_over(0.22 * ws_line(edge, 11.0), ws_line(edge, 3.0)));
  }
} else if (kind < 3.5) {
  float side = ws_tint.w, length_ = side < 1.5 ? size.x : size.y, x = side < 1.5 ? p.x : p.y;
  if (side == 1.0 || side == 3.0) x = length_ - x;
  float behind = length_ * spread - x, trail = min(260.0, length_ * 0.35);
  if (behind >= 0.0 && behind < trail) light = ws_mix(light, tint, 0.3 * alpha * (1.0 - behind / trail));
  light = ws_mix(light, tint, min(1.0, alpha * 1.4) * ws_line(behind, 1.6));
} else if (kind < 4.5) {
  // One spark for each slice of the circle, so a pixel only looks at its own slice and the two beside it.
  float reach = min(far, 900.0);
  vec2 q = p - from - vec2(0.0, 90.0 * t * t);
  float slice = floor((atan(q.y, q.x) / 6.2831853 + 1.0) * 70.0), a = 0.0;
  for (int i = -1; i <= 1; i++) {
    float n = mod(slice + float(i), 70.0), angle = (n + ws_rand(n + 1.0)) / 70.0 * 6.2831853, speed = 0.25 + 0.75 * ws_rand(n + 101.0);
    float life = max(0.0, 1.0 - t / (0.55 + 0.45 * ws_rand(n + 201.0)));
    vec2 way = vec2(cos(angle), sin(angle));
    float at = clamp(dot(q, way), reach * speed * max(0.0, spread - 0.05), reach * speed * spread), e = distance(q, way * at);
    a = ws_over(a, life * ws_over(0.25 * ws_line(e, 6.0), ws_line(e, 1.8)));
  }
  light = ws_mix(light, tint, a);
} else if (kind < 5.5) {
  float pitch = max(min(26.0, min(size.x, size.y) / 3.0), sqrt(size.x * size.y / 9000.0));
  vec2 dot_ = (floor(p / pitch) + 0.5) * pitch, e = abs(p - dot_);
  float a = 1.0 - abs(distance(dot_, from) - radius) / 130.0;
  if (a > 0.0) light = ws_mix(light, tint, alpha * a * a * clamp(0.8 + 1.8 * a + 0.5 - max(e.x, e.y), 0.0, 1.0));
} else if (kind < 6.5) {
  light = ws_mix(light, tint, min(1.0, ws_soft(d, radius, 160.0, 0.42 * alpha, 0.04 * alpha) * ws_far.z));
} else if (kind < 7.5) {
  float way = min(around, ws_far.y * 2.0), behind = way * spread - ahead, tail = way * 0.28, strong = min(1.0, alpha * 2.4);
  if (behind >= 0.0 && behind < tail) {
    float part = 1.0 - behind / tail;
    light = ws_mix(light, ws_turn(tint, -50.0 * (1.0 - part)), part * part * strong * ws_over(0.2 * ws_line(edge, 16.0), ws_line(edge, 3.4)));
  }
  light = ws_mix(light, tint, 0.5 * strong * max(0.0, 1.0 - distance(p, ws_tip.xy) / 70.0));
} else if (kind < 8.5) {
  if (min(ahead, around - ahead) < ws_far.y * min(1.0, spread * 1.5)) {
    float strong = min(1.0, alpha * 2.6) * (t > 0.42 && t < 0.5 ? 0.55 : 1.0), a = 0.0;
    for (int i = 0; i < 12; i++) {
      float width = 64.0 - 5.0 * float(i);
      a = ws_over(a, strong * (0.012 + 0.07 * (1.0 - width / 64.0)) * ws_line(edge, width));
    }
    light = ws_mix(light, tint, ws_over(a, strong * ws_line(edge, 3.0)));
    light = ws_mix(light, vec3(1.0), strong * 0.65 * ws_line(edge, 1.2));
  }
} else {
  for (int i = 0; i < 3; i++) {
    float n = float(i), late = clamp((spread - 0.13 * n) / (1.0 - 0.13 * n), 0.0, 1.0), a = (0.36 - 0.07 * n) * alpha * ws_far.z;
    if (late > 0.0) light = ws_mix(light, ws_turn(tint, i == 0 ? 0.0 : i == 1 ? 45.0 : -55.0), min(1.0, ws_soft(d, far * late, 210.0, a, 0.1 * a)));
  }
}
// Everything stays inside the rounded shape of the window.
vec2 corner = abs(p - size * 0.5) - size * 0.5 + ws_far.w;
light *= clamp(0.5 - (length(max(corner, 0.0)) + min(max(corner.x, corner.y), 0.0) - ws_far.w), 0.0, 1.0);
cogl_color_out = light;
`;

// GNOME 46 and 50 have these programs in Shell and GNOME 51 in Clutter, with other names. Without them the light is the plain glow:
// it is an ornament, and must never keep the rest from loading.
function makeLight() {
    if (Shell.GLSLEffect) {
        return GObject.registerClass({GTypeName: 'WindowShelfLight'}, class extends Shell.GLSLEffect {
            vfunc_build_pipeline() {
                this.add_glsl_snippet((Shell.SnippetHook ?? Cogl.SnippetHook).FRAGMENT, HEAD, CODE, true);
            }

            tell(name, values) {
                this.set_uniform_float((this._at ??= {})[name] ??= this.get_uniform_location(name), 4, values);
            }
        });
    }
    return GObject.registerClass({GTypeName: 'WindowShelfLight'}, class extends Clutter.ShaderEffect {
        vfunc_get_static_snippet() {
            const snippet = Cogl.Snippet.new(Cogl.SnippetHook.FRAGMENT, HEAD, null);
            snippet.set_replace(CODE);
            return snippet;
        }

        tell(name, values) {
            this.set_uniform_float(name, 4, values);
        }
    });
}

let Light = null;
try {
    Light = makeLight();
} catch (e) {
    console.warn(`Window Shelf: only the plain glow works here: ${e.message}`);
}

export function glowStyle(look) {
    return Light && STYLES.includes(look.glow_style) ? look.glow_style : 'Around';
}

const clamp = (v, low, high) => Math.min(high, Math.max(low, v));

// Along the border from the top left corner, clockwise, and back.
export function borderNear(x, y, w, h) {
    const least = Math.min(x, w - x, y, h - y);
    return least === y ? x : least === w - x ? w + y : least === h - y ? 2 * w + h - x : 2 * (w + h) - y;
}

export function onBorder(at, w, h) {
    const around = 2 * (w + h);
    at = (at % around + around) % around;
    return at < w ? [at, 0] : at < w + h ? [w, at - w] : at < 2 * w + h ? [2 * w + h - at, h] : [0, around - at];
}

export class Wave {
    // box: where it is now, in the coordinates of the parent. pointer: relative to that box.
    constructor(parent, {style, accent, side, ms, radius = 12, box, pointer, done}) {
        const [x, y, w, h] = box, from = [clamp(pointer[0], 0, w), clamp(pointer[1], 0, h)];
        this._done = done;
        this.actor = new St.Widget({style: 'background-color: white;', reactive: false, x, y, width: w, height: h});
        const light = new Light(), tint = (COLORS[accent] ?? COLORS.Cyan).split(',').map(v => v / 255);
        // On something long and thin the light would cross it in a blink, so there it stays around the pointer, and stronger.
        const strip = Math.min(w, h) < 120 && Math.max(w, h) > 1400, limit = strip ? 1300 : Infinity;
        const start = borderNear(...from, w, h), half = Math.min(limit, w + h);
        light.tell('ws_box', [w, h, ...from]);
        light.tell('ws_tint', [...tint, ['left', 'right', 'top', 'bottom'].indexOf(side)]);
        light.tell('ws_far', [Math.min(limit, Math.hypot(Math.max(from[0], w - from[0]), Math.max(from[1], h - from[1]))), half, strip ? 1.8 : 1, Math.min(radius, w / 2, h / 2)]);
        const paint = t => {
            const spread = 1 - (1 - t) ** 2.2, alpha = (1 - t) ** 1.3 * Math.min(1, t * 14 + 0.15);
            light.tell('ws_go', [spread, alpha, t, STYLES.indexOf(style)]);
            light.tell('ws_tip', [...onBorder(start + half * 2 * spread, w, h), start, 0]);
        };
        paint(0);
        this.actor.add_effect(light);
        parent.add_child(this.actor);
        this._clock = new Clutter.Timeline({actor: this.actor, duration: ms});
        this._clock.connect('new-frame', () => {
            paint(this._clock.get_progress());
            light.queue_repaint();
        });
        this._clock.connect('completed', () => {
            // Told only once the light is out of its box: whoever listens may destroy the box, and doing that from inside
            // the destruction of one of its children ends the whole desktop.
            this.destroy();
            this._done?.();
        });
        this._clock.start();
        // Its box may go first.
        this.actor.connect('destroy', () => {
            this._clock.stop();
            this.actor = null;
        });
    }

    place(x, y) {
        this.actor?.set_position(x, y);
    }

    destroy() {
        this.actor?.destroy();
    }
}
