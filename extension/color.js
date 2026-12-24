// A neighbor of the accent on the color wheel, so the lights belong together.
export function turn([r, g, b], degrees) {
    const high = Math.max(r, g, b), range = high - Math.min(r, g, b);
    let hue = range === 0 ? 210 : high === r ? 60 * ((g - b) / range) : high === g ? 60 * ((b - r) / range + 2) : 60 * ((r - g) / range + 4);
    hue = ((hue + degrees) % 360 + 360) % 360;
    const strength = Math.max(high === 0 ? 0 : range / high, 0.45);
    return [5, 3, 1].map(n => {
        const k = (n + hue / 60) % 6;
        return Math.round(high - high * strength * Math.min(1, Math.max(0, Math.min(k, 4 - k))));
    });
}
