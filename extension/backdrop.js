// The pictures behind a Shelf Bar, drawn once with Cairo for a size and a color. The same ones as in the Windows app.
import Cairo from 'cairo';
import {turn} from './color.js';

const tiles = new Map();
function tile(folder, name) {
    if (!tiles.has(name))
        tiles.set(name, Cairo.ImageSurface.createFromPNG(`${folder}/tiles/${name}.png`));
    return tiles.get(name);
}

export function paintBackdrop(cr, folder, kind, w, h, scale, accent) {
    const light = (x, y, rx, ry, [r, g, b], alpha) => {
        cr.save();
        cr.translate(x * w, y * h);
        cr.scale(rx * w, ry * h);
        const fade = new Cairo.RadialGradient(0, 0, 0, 0, 0, 1);
        for (const [at, part] of [[0, 1], [0.45, 0.42], [1, 0]])
            fade.addColorStopRGBA(at, r / 255, g / 255, b / 255, alpha * part);
        cr.setSource(fade);
        cr.paint();
        cr.restore();
    };
    switch (kind) {
    case 'Carbon fiber':
    case 'Brushed metal': {
        const big = scale > 1.4, picture = tile(folder, kind === 'Brushed metal' ? 'metal' : big ? 'carbon2' : 'carbon');
        const pattern = new Cairo.SurfacePattern(picture);
        pattern.setExtend(Cairo.Extend.REPEAT);
        cr.save();
        if (big && kind === 'Carbon fiber')
            cr.scale(0.5, 0.5);
        cr.setSource(pattern);
        cr.paint();
        cr.restore();
        // One soft reflection across.
        const shine = new Cairo.LinearGradient(0, 0, w, h);
        for (const [at, alpha] of [[0.2, 0], [0.45, 0.09], [0.7, 0]])
            shine.addColorStopRGBA(at, 1, 1, 1, alpha);
        cr.setSource(shine);
        cr.paint();
        light(0.5, 1.12, 0.75, 0.6, accent, 0.13);
        break;
    }
    case 'Side glow':
        light(0.84, 0.42, 0.72, 0.95, accent, 0.3);
        break;
    case 'Horizon':
        light(0.5, 1.18, 1.05, 0.95, accent, 0.38);
        light(0.5, 1.05, 0.5, 0.3, accent, 0.14);
        break;
    case 'Aurora':
        light(0.12, 0.02, 0.62, 0.95, accent, 0.3);
        light(0.92, 0.2, 0.55, 0.95, turn(accent, 70), 0.3);
        light(0.55, 1.08, 0.75, 0.8, turn(accent, -55), 0.28);
        break;
    case 'Spotlight':
        light(0.36, -0.1, 0.6, 1.2, [255, 255, 255], 0.2);
        light(0.36, 1.02, 0.5, 0.4, accent, 0.22);
        break;
    }
}

// Top, bottom, rim, text, hover and how strong the rim is. As ColorsOf in native/Engine/Bar.h.
export function barColors({gold, background}, light, accent) {
    const weave = background === 'Carbon fiber' || background === 'Brushed metal';
    if (background !== 'Plain') {
        const [top, bottom] = gold ? weave ? [[38, 34, 26], [20, 18, 13]] : [[22, 19, 12], [7, 6, 5]]
            : weave ? [[35, 39, 44], [20, 23, 26]] : [[23, 27, 32], [11, 13, 16]];
        return {top, bottom, rim: accent, rimAlpha: gold ? 0.55 : 0.34, text: gold ? '#f5e9cb' : '#f3f7fa', hover: gold ? [232, 184, 74] : accent};
    }
    if (gold)
        return {top: [22, 19, 12], bottom: [5, 5, 5], rim: [217, 164, 65], rimAlpha: 0.55, text: '#f5e9cb', hover: [232, 184, 74]};
    if (light)
        return {top: [249, 249, 249], bottom: [243, 243, 243], rim: [0, 0, 0], rimAlpha: 0.14, text: '#111418', hover: accent};
    return {top: [30, 30, 30], bottom: [24, 24, 24], rim: [255, 255, 255], rimAlpha: 0.12, text: '#f2f6fa', hover: accent};
}
