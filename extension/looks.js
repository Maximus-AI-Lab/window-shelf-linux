// The looks of the Windows app (Services/ThemeService.cs) as colors for GTK.
// Accent; then page, fields, cards, header, text and lines; then the background it brings.
export const LOOKS = {
    'Black and gold': ['Gold', '050505 0B0A07 0F0D09 000000 F7EFDC 3B2E14', 'Plain'],
    'Carbon gold': ['Gold', '15181C 101215 1E2226 0E1012 F3F7FA 3A3F45', 'Carbon fiber'],
    'Midnight blue': ['Cyan', '060B1A 0A1228 0D1730 030612 EAF1FF 21325C', 'Plain'],
    'Neon violet': ['Magenta', '0C0714 130B20 180E28 06030C F6EEFF 3A2460', 'Plain'],
    'Deep emerald': ['Lime', '04100D 071813 0A1E18 020806 E9FBF4 1B4236', 'Plain'],
    'Red alert': ['Red', '0E0607 160A0B 1B0D0F 070203 FFF0F0 4A2024', 'Plain'],
    'Glacier': ['Ice', '080B10 0B0F15 121821 040609 F2F8FF 33455A', 'Side glow'],
    'Carbon silver': ['Silver', '0B0C0E 101214 1B1D20 060708 F2F8FF 4A4F56', 'Carbon fiber'],
    'Carbon red': ['Coral', '0B090A 110E0F 1C1819 060405 F8F2F2 543A3A', 'Carbon fiber'],
    'Violet aurora': ['Lavender', '0C0914 120E1D 1C172A 07050D F4F0FF 4E426C', 'Aurora'],
    'Ember': ['Peach', '0E0A08 14100D 201A16 080504 FBF4EE 5C4636', 'Horizon'],
    'Studio mint': ['Mint', '07080A 0B0D0E 101113 040506 F2F8FF 44484D', 'Side glow'],
};

const hex = v => [0, 2, 4].map(i => parseInt(v.slice(i, i + 2), 16));

function luminance(rgb) {
    const [r, g, b] = rgb.map(v => (v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a, b) {
    const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y);
    return (high + 0.05) / (low + 0.05);
}

// The lights of backdrop.js, which draws the same ones for the bars. x, y, width and height are parts of the page.
function lights(kind, accent, turn) {
    const light = (x, y, rx, ry, rgb, alpha) => `radial-gradient(ellipse ${rx * 100}% ${ry * 100}% at ${x * 100}% ${y * 100}%, rgba(${rgb},${alpha}) 0%, rgba(${rgb},${alpha * 0.42}) 45%, rgba(${rgb},0) 100%)`;
    switch (kind) {
    case 'Carbon fiber':
    case 'Brushed metal':
        return [light(0.5, 1.12, 0.75, 0.6, accent, 0.13), 'linear-gradient(135deg, rgba(255,255,255,0) 20%, rgba(255,255,255,0.09) 45%, rgba(255,255,255,0) 70%)'];
    case 'Side glow':
        return [light(0.84, 0.42, 0.72, 0.95, accent, 0.3)];
    case 'Horizon':
        return [light(0.5, 1.18, 1.05, 0.95, accent, 0.38), light(0.5, 1.05, 0.5, 0.3, accent, 0.14)];
    case 'Aurora':
        return [light(0.12, 0.02, 0.62, 0.95, accent, 0.3), light(0.92, 0.2, 0.55, 0.95, turn(accent, 70), 0.3), light(0.55, 1.08, 0.75, 0.8, turn(accent, -55), 0.28)];
    case 'Spotlight':
        return [light(0.36, -0.1, 0.6, 1.2, [255, 255, 255], 0.2), light(0.36, 1.02, 0.5, 0.4, accent, 0.22)];
    default:
        return [];
    }
}

// The style sheet for a window with the class window-shelf-look. Empty when it follows the desktop.
export function styleOf({look, background, accent}, folder, turn, named) {
    if (!LOOKS[look])
        return '';
    const [page, field, card, header, text, line] = LOOKS[look][1].split(' ').map(hex), kind = background === 'Auto' ? LOOKS[look][2] : background;
    const on = contrast(accent, [0, 0, 0]) >= contrast(accent, [255, 255, 255]) ? '#000000' : '#ffffff';
    // On its own as a text color the accent has to read well over a card.
    let strong = accent;
    while (contrast(strong, card) < 4.5)
        strong = strong.map(v => v + (255 - v) * 0.08);
    const rgb = v => `rgb(${v.map(Math.round)})`, tile = {'Carbon fiber': 'carbon', 'Brushed metal': 'metal'}[kind];
    const pictures = [...lights(kind, accent, turn), ...tile ? [`url("file://${encodeURI(folder)}/tiles/${tile}.png")`] : []];
    const sizes = pictures.map((_p, i) => tile && i === pictures.length - 1 ? 'auto' : '100% 100%'), repeats = pictures.map((_p, i) => tile && i === pictures.length - 1 ? 'repeat' : 'no-repeat');
    const values = {
        'window-bg-color': rgb(page), 'window-fg-color': rgb(text), 'view-bg-color': rgb(field), 'view-fg-color': rgb(text),
        'headerbar-bg-color': rgb(header), 'headerbar-fg-color': rgb(text), 'headerbar-backdrop-color': rgb(header), 'headerbar-border-color': rgb(line),
        'card-bg-color': rgb(card), 'card-fg-color': rgb(text), 'card-shade-color': rgb(line), 'dialog-bg-color': rgb(page), 'dialog-fg-color': rgb(text),
        'popover-bg-color': rgb(card), 'popover-fg-color': rgb(text), 'accent-bg-color': rgb(accent), 'accent-fg-color': on, 'accent-color': rgb(strong),
    };
    // GTK before 4.16 (Ubuntu 24.04) only knows these as colors with a name.
    return `${named ? Object.entries(values).map(([k, v]) => `@define-color ${k.replaceAll('-', '_')} ${v};\n`).join('') : ''}.window-shelf-look { ${named ? '' : Object.entries(values).map(([k, v]) => `--${k}: ${v};`).join(' ')} background-color: ${rgb(page)}; color: ${rgb(text)};${pictures.length
        ? ` background-image: ${pictures.join(', ')}; background-size: ${sizes.join(', ')}; background-repeat: ${repeats.join(', ')};` : ''} }
.window-shelf-look navigation-view, .window-shelf-look navigation-view > *, .window-shelf-look toolbarview, .window-shelf-look preferencespage, .window-shelf-look scrolledwindow { background: none; }
.window-shelf-look dialog scrolledwindow, .window-shelf-look popover scrolledwindow { background-color: inherit; }
.window-shelf-look switch:checked > slider { background-color: ${on === '#000000' ? rgb(page) : on}; }
.window-shelf-look list.boxed-list { border: 1px solid ${rgb(line)}; }`;
}
