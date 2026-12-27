// What is behind the icons of a Shelf Bar, drawn once for a size and a color. As extension/backdrop.js.
import QtQuick

Canvas {
    id: back
    property var options
    property var look: colors(options, light, tint)
    property bool light: false
    property color tint
    readonly property string weave: options.background === "Carbon fiber" ? "tiles/carbon.png" : options.background === "Brushed metal" ? "tiles/metal.png" : ""
    readonly property bool vertical: options.side === "left" || options.side === "right"
    onLookChanged: requestPaint()
    onImageLoaded: requestPaint()
    Component.onCompleted: if (weave) loadImage(Qt.resolvedUrl(weave))

    // Top, bottom, rim, text, hover and how strong the rim is.
    function colors({gold, background}, light, tint) {
        const accent = [tint.r * 255, tint.g * 255, tint.b * 255], weave = background === "Carbon fiber" || background === "Brushed metal";
        if (background !== "Plain") {
            const [top, bottom] = gold ? weave ? [[38, 34, 26], [20, 18, 13]] : [[22, 19, 12], [7, 6, 5]]
                : weave ? [[35, 39, 44], [20, 23, 26]] : [[23, 27, 32], [11, 13, 16]];
            return {top, bottom, rim: accent, rimAlpha: gold ? 0.55 : 0.34, text: gold ? "#f5e9cb" : "#f3f7fa", hover: gold ? [232, 184, 74] : accent};
        }
        if (gold)
            return {top: [22, 19, 12], bottom: [5, 5, 5], rim: [217, 164, 65], rimAlpha: 0.55, text: "#f5e9cb", hover: [232, 184, 74]};
        if (light)
            return {top: [249, 249, 249], bottom: [243, 243, 243], rim: [0, 0, 0], rimAlpha: 0.14, text: "#111418", hover: accent};
        return {top: [30, 30, 30], bottom: [24, 24, 24], rim: [255, 255, 255], rimAlpha: 0.12, text: "#f2f6fa", hover: accent};
    }
    function rgba(c, alpha) {
        return `rgba(${Math.round(c[0])},${Math.round(c[1])},${Math.round(c[2])},${alpha})`;
    }
    // As turn() in extension/color.js.
    function turn([r, g, b], degrees) {
        const high = Math.max(r, g, b), range = high - Math.min(r, g, b);
        let hue = range === 0 ? 210 : high === r ? 60 * ((g - b) / range) : high === g ? 60 * ((b - r) / range + 2) : 60 * ((r - g) / range + 4);
        hue = ((hue + degrees) % 360 + 360) % 360;
        const strength = Math.max(high === 0 ? 0 : range / high, 0.45);
        return [5, 3, 1].map(n => {
            const k = (n + hue / 60) % 6;
            return high - high * strength * Math.min(1, Math.max(0, Math.min(k, 4 - k)));
        });
    }

    onPaint: {
        const cr = getContext("2d"), w = width, h = height, c = look, o = options, r = Math.min(o.radius, w / 2, h / 2), a = o.opacity / 100;
        const accent = [tint.r * 255, tint.g * 255, tint.b * 255];
        const shape = () => {
            cr.beginPath();
            cr.roundedRect(0.5, 0.5, w - 1, h - 1, r, r);
        };
        const lamp = (x, y, rx, ry, color, alpha) => {
            cr.save();
            cr.translate(x * w, y * h);
            cr.scale(rx * w, ry * h);
            const fade = cr.createRadialGradient(0, 0, 0, 0, 0, 1);
            for (const [at, part] of [[0, 1], [0.45, 0.42], [1, 0]])
                fade.addColorStop(at, rgba(color, alpha * part));
            cr.fillStyle = fade;
            cr.fillRect(-1, -1, 2, 2);
            cr.restore();
        };
        cr.reset();
        shape();
        const fill = cr.createLinearGradient(0, 0, vertical ? w : w * 0.35, vertical ? h * 0.35 : h);
        fill.addColorStop(0, rgba(c.top, a));
        fill.addColorStop(1, rgba(c.bottom, a));
        cr.fillStyle = fill;
        cr.fill();
        cr.save();
        shape();
        cr.clip();
        switch (o.background) {
        case "Carbon fiber":
        case "Brushed metal": {
            if (isImageLoaded(Qt.resolvedUrl(weave))) {
                cr.fillStyle = cr.createPattern(Qt.resolvedUrl(weave), "repeat");
                cr.fillRect(0, 0, w, h);
            }
            // One soft reflection across.
            const shine = cr.createLinearGradient(0, 0, w, h);
            for (const [at, alpha] of [[0.2, 0], [0.45, 0.09], [0.7, 0]])
                shine.addColorStop(at, rgba([255, 255, 255], alpha));
            cr.fillStyle = shine;
            cr.fillRect(0, 0, w, h);
            lamp(0.5, 1.12, 0.75, 0.6, accent, 0.13);
            break;
        }
        case "Side glow":
            lamp(0.84, 0.42, 0.72, 0.95, accent, 0.3);
            break;
        case "Horizon":
            lamp(0.5, 1.18, 1.05, 0.95, accent, 0.38);
            lamp(0.5, 1.05, 0.5, 0.3, accent, 0.14);
            break;
        case "Aurora":
            lamp(0.12, 0.02, 0.62, 0.95, accent, 0.3);
            lamp(0.92, 0.2, 0.55, 0.95, turn(accent, 70), 0.3);
            lamp(0.55, 1.08, 0.75, 0.8, turn(accent, -55), 0.28);
            break;
        case "Spotlight":
            lamp(0.36, -0.1, 0.6, 1.2, [255, 255, 255], 0.2);
            lamp(0.36, 1.02, 0.5, 0.4, accent, 0.22);
            break;
        }
        cr.restore();
        shape();
        cr.strokeStyle = rgba(c.rim, c.rimAlpha);
        cr.lineWidth = 1;
        cr.stroke();
    }
}
