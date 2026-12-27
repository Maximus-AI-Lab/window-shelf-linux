// Light that starts at the pointer and spreads inside a window or a bar until it is gone. The picture is wave.frag, made from
// extension/wave.js. It draws only while the light lasts.
import QtQuick

ShaderEffect {
    id: wave
    property string style
    property color tint
    property string side
    property int ms
    property real corner: 12
    property point pointer          // inside this item
    signal done()

    readonly property var from: [Math.min(width, Math.max(0, pointer.x)), Math.min(height, Math.max(0, pointer.y))]
    // On something long and thin the light would cross it in a blink, so there it stays around the pointer, and stronger.
    readonly property bool strip: Math.min(width, height) < 120 && Math.max(width, height) > 1400
    readonly property real limit: strip ? 1300 : 1e9
    readonly property real start: borderNear(from[0], from[1], width, height)
    readonly property real half: Math.min(limit, width + height)
    property real t: 0
    readonly property real spread: 1 - Math.pow(1 - t, 2.2)
    readonly property var tip: onBorder(start + half * 2 * spread, width, height)

    property vector4d ws_box: Qt.vector4d(width, height, from[0], from[1])
    property vector4d ws_go: Qt.vector4d(spread, Math.pow(1 - t, 1.3) * Math.min(1, t * 14 + 0.15), t,
        ["Around", "Ripple", "Border", "Scan", "Sparks", "Dots", "Soft", "Comet", "Neon", "Aurora"].indexOf(style))
    property vector4d ws_tint: Qt.vector4d(tint.r, tint.g, tint.b, ["left", "right", "top", "bottom"].indexOf(side))
    property vector4d ws_far: Qt.vector4d(Math.min(limit, Math.hypot(Math.max(from[0], width - from[0]), Math.max(from[1], height - from[1]))), half,
        strip ? 1.8 : 1, Math.min(corner, width / 2, height / 2))
    property vector4d ws_tip: Qt.vector4d(tip[0], tip[1], start, 0)
    fragmentShader: "wave.frag.qsb"

    // Along the border from the top left corner, clockwise, and back.
    function borderNear(x, y, w, h) {
        const least = Math.min(x, w - x, y, h - y);
        return least === y ? x : least === w - x ? w + y : least === h - y ? 2 * w + h - x : 2 * (w + h) - y;
    }
    function onBorder(at, w, h) {
        const around = Math.max(1, 2 * (w + h));
        at = (at % around + around) % around;
        return at < w ? [at, 0] : at < w + h ? [w, at - w] : at < 2 * w + h ? [2 * w + h - at, h] : [0, around - at];
    }

    // Some are told how long only once they exist, and an animation without a length would end at once.
    function run() {
        if (ms <= 0 || clock.running)
            return;
        clock.duration = ms;
        clock.start();
    }
    onMsChanged: run()
    Component.onCompleted: run()
    NumberAnimation on t {
        id: clock
        running: false
        from: 0; to: 1
        onFinished: wave.done()
    }
}
