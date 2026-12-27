// One Shelf Bar on KDE. The program says when it comes and goes; here it is drawn, moved and clicked. It is a window of KWin itself, as big
// as the bar and the gap to its edge, so all around it the clicks stay with the apps.
import QtQuick
import org.kde.kirigami as Kirigami
import org.kde.kwin as KWinParts

QtObject {
    id: bar
    required property var host      // main.qml
    required property var options
    required property string mark   // how the motion effect knows it
    property string key
    readonly property bool vertical: options.side === "left" || options.side === "right"
    readonly property color tint: host.colors[options.gold ? "Gold" : host.look.accent] ?? host.colors.Cyan
    property bool shown: false
    property bool over: false
    property bool keyboard: false
    property int chosen: -1
    property var popup: null
    property real taken: -1         // what others keep of its side, without its own room
    property bool covered: false    // a full screen app keeps the whole of its screen

    // ---- What is in it

    // [{item, index, info, app}], without the apps that are not installed. One that is installed again comes back by itself.
    readonly property var rows: options.items.map((item, index) => ({item, index, info: host.found[item.kind + ":" + item.target]}))
        .filter(({item, info}) => !info?.gone)
        .map(row => Object.assign(row, {name: row.item.name || row.info?.name || row.item.target.replace(/\.desktop$/, ""), app: row.item.kind === "app"}))
    readonly property var choices: rows.filter(({item}) => item.kind === "app" || item.kind === "file")

    function open(row, another) {
        release();
        host.open(row.item, row.info, another, "");
        host.send({type: "bar_done", id: options.id});
    }
    function choose(at) {
        chosen = at;
        const cell = panel.cellOf(at);
        if (cell)
            panel.reveal(cell);
    }
    function pressed(name) {
        const count = choices.length, step = {Right: 1, Down: 1, Tab: 1, Left: -1, Up: -1, BackTab: -1}[name];
        if (popup)
            return popup.pressed(name);
        if (name === "Escape") {
            release();
            host.send({type: "bar_done", id: options.id});
        } else if (step && count)
            choose((chosen + step + count) % count);
        else if (name === "Home" || name === "End")
            choose(name === "Home" ? 0 : count - 1);
        else if ((name === "Return" || name === "Space") && choices[chosen])
            open(choices[chosen], false);
        else if (name === "Menu" && choices[chosen])
            menu(choices[chosen], panel.cellOf(chosen));
    }
    function grab() {
        if (keyboard || !choices.length)
            return;
        keyboard = true;
        host.listen(bar);
        choose(0);
    }
    function release() {
        if (!keyboard)
            return;
        keyboard = false;
        chosen = -1;
        host.listen(null);
    }
    function menu(row, cell) {
        closeMenu();
        const lines = [{text: `Open ${row.name}`, run: () => bar.open(row, false)}], more = row.info?.actions ?? [];
        if (row.app)
            lines.push({text: "New window", run: () => bar.open(row, true)});
        for (const action of more) {
            if (action.id !== "new-window")
                lines.push({text: action.name, run: () => {
                    host.open(row.item, row.info, true, action.id);
                    host.send({type: "bar_done", id: options.id});
                }});
        }
        lines.push({}, {text: "Remove from this bar", run: () => host.removeItem(options.id, row.index)}, {text: "Settings", run: () => host.openSettings()});
        const p = cell.mapToGlobal(0, 0);
        popup = menuWindow.createObject(host.owner, {bar, lines, side: options.side, cell: Qt.rect(p.x, p.y, cell.width, cell.height), area: monitor});
        // The bar stays while its menu is open.
        hovered();
    }
    function closeMenu() {
        const old = popup;
        popup = null;
        old?.leave();
        hovered();
    }
    property Component menuWindow: Menu {}

    // Asked from KWin, because a bar that comes out under a pointer that does not move is not told that it is there.
    function hovered() {
        settle.restart();
    }
    property Connections pointer: Connections {
        target: KWinParts.Workspace
        enabled: bar.shown && bar.options.auto_hide
        function onCursorPosChanged() {
            if (bar.contains(bar.host.cursor()) !== bar.over)
                bar.hovered();
        }
    }
    function contains(p) {
        return !!popup || shown && window.visible && p.x >= home.x && p.x < home.x + home.width && p.y >= home.y && p.y < home.y + home.height;
    }
    property Timer settle: Timer {
        interval: 0
        onTriggered: {
            const now = bar.contains(bar.host.cursor());
            if (now !== bar.over) {
                bar.over = now;
                bar.host.send({type: now ? "bar_enter" : "bar_leave", id: bar.options.id});
            }
        }
    }

    // ---- Where it is

    property rect monitor
    property rect home
    function place() {
        const m = host.monitors()[options.on];
        if (!m)
            return;
        monitor = Qt.rect(m.x, m.y, m.width, m.height);
        const o = options, area = free(m, host.workArea(o.on)), pad = 2 * o.spacing;
        const longest = (vertical ? area.height : area.width) - 2 * o.margin;
        const w = Math.ceil(Math.min(vertical ? area.width * 0.8 : longest, panel.wanted.width + pad)), h = Math.ceil(Math.min(vertical ? longest : area.height * 0.8, panel.wanted.height + pad));
        const x = vertical ? o.side === "left" ? area.x : area.x + area.width - w - o.margin : area.x + Math.round((area.width - w) / 2);
        const y = vertical ? area.y + Math.round((area.height - h) / 2) : o.side === "top" ? area.y : area.y + area.height - h - o.margin;
        home = Qt.rect(x, y, w + (vertical ? o.margin : 0), h + (vertical ? 0 : o.margin));
        // It can move as a whole, at the speed of the screen, when nothing is past its edge. Otherwise it moves inside its own window, which cuts it.
        const far = {left: area.x - m.x, right: m.x + m.width - area.x - area.width, top: area.y - m.y, bottom: m.y + m.height - area.y - area.height}[o.side];
        alone = far < 1 && !host.isInner(o.on, o.side);
        if (o.reserve)
            host.keepRoom(o.id, {x: m.x, y: m.y, side: o.side, depth: o.margin + (vertical ? w : h)});
    }
    property bool alone: false
    // The free area without the room this bar itself keeps, or it would step away from its own edge. What others keep is only
    // ever lowered: two bars on one side would otherwise push each other further in, forever.
    function free(m, work) {
        const area = {x: work.x, y: work.y, width: work.width, height: work.height}, {side} = options;
        if (!options.reserve)
            return area;
        const now = {left: area.x - m.x, right: m.x + m.width - area.x - area.width, top: area.y - m.y, bottom: m.y + m.height - area.y - area.height}[side];
        taken = taken < 0 ? now : Math.min(taken, now);
        const extra = now - taken;
        area[vertical ? "width" : "height"] += extra;
        if (side === "left")
            area.x -= extra;
        else if (side === "top")
            area.y -= extra;
        return area;
    }

    // ---- Motion

    property real away: 1           // of the panel inside its window: 0 in place, 1 out
    property string moving: ""      // "", "effect" or "inside"
    property bool ready: false
    property double since: 0
    property real done: 0
    property int lasts: 0

    readonly property var outwards: {
        const o = options;
        return {left: [-home.width, 0], right: [home.width, 0], top: [0, -home.height], bottom: [0, home.height]}[o.side];
    }

    function show(ms, withKeys) {
        const was = shown;
        shown = true;
        over = false;
        ms = options.three_d && ms ? Math.max(420, ms) : ms;
        if (moving === "effect" && ready) {
            if (!was)
                turn();
        } else if (moving === "inside") {
            slide(0, ms);
        } else if (!window.visible || away > 0) {
            place();
            if (withKeys && choices.length && !window.visible)
                host.catchClicks();
            arrive(ms);
        }
        hovered();
        if (withKeys)
            grab();
    }
    function hide(ms) {
        const was = shown;
        shown = false;
        release();
        closeMenu();
        host.tip(null);
        if (!was)
            return;
        ms = options.three_d && ms ? Math.max(420, ms) : ms;
        if (moving === "effect" && ready)
            turn();
        else if (moving === "inside")
            slide(1, ms);
        else if (moving === "effect" || !ms)
            stop();
        else if (alone && !options.three_d) {
            moving = "effect";
            begin(true, ms);
        } else {
            moving = "inside";
            slide(1, ms);
        }
    }

    function arrive(ms) {
        const glow = host.look.glow && ms > 0, plain = host.glowStyle() === "Around";
        lasts = ms;
        away = 0;
        ready = false;
        if (!ms) {
            window.visible = !covered;
            return;
        }
        if (glow && plain)
            halo = haloWindow.createObject(host.owner, {});
        if (alone && !options.three_d) {
            moving = "effect";
            pictures = 0;
            window.visible = !covered;
            host.ring({wait: mark});
            if (halo)
                host.ring({wait: mark + "-halo"});
            late.restart();
        } else {
            away = 1;
            moving = "inside";
            window.visible = !covered;
            slide(0, ms);
        }
        if (glow && !plain) {
            const p = host.cursor();
            panel.light(Qt.point(p.x - home.x, p.y - home.y), Math.max(700, ms + 350));
        }
    }
    // The first picture is empty.
    property int pictures: 0
    property Timer late: Timer {
        interval: 150
        onTriggered: bar.begin(false, bar.lasts)
    }
    function begin(leaving, ms) {
        if (moving !== "effect" || ready || leaving === shown)
            return;
        late.stop();
        ready = true;
        lasts = ms;
        since = Date.now();
        done = 0;
        for (const part of parts())
            host.ring({slide: part, dx: outwards[0] + 48 * Math.sign(outwards[0]), dy: outwards[1] + 48 * Math.sign(outwards[1]), ms, hidden: leaving, motion: host.look.motion});
        clock.interval = ms;
        clock.restart();
    }
    function parts() {
        return halo ? [mark, mark + "-halo"] : [mark];
    }
    // Half way, it goes back the way it came.
    function turn() {
        const passed = Math.min(lasts, done + Date.now() - since), left = Math.max(1, passed);
        for (const part of parts())
            host.ring({turn: part});
        done = lasts - passed;
        since = Date.now();
        clock.interval = left;
        clock.restart();
    }
    property Timer clock: Timer {
        onTriggered: bar.stop()
    }
    function stop() {
        late.stop();
        clock.stop();
        inward.stop();
        if (moving === "effect") {
            for (const part of parts())
                host.ring(shown ? {still: part} : {unveil: part});
        }
        moving = "";
        ready = false;
        away = shown ? 0 : 1;
        if (!shown)
            window.visible = false;
        halo?.leave();
        halo = null;
    }
    function slide(to, ms) {
        inward.stop();
        inward.from = away;
        inward.to = to;
        inward.duration = ms;
        inward.start();
    }
    property NumberAnimation inward: NumberAnimation {
        target: bar
        property: "away"
        easing.type: ({bounce: Easing.OutBack, snappy: Easing.OutExpo})[bar.host.look.motion] ?? Easing.OutQuint
        onFinished: bar.stop()
    }

    property var halo: null
    property Component haloWindow: Component {
        Window {
            id: ring
            x: bar.home.x + (face?.x ?? 0) - 48; y: bar.home.y + (face?.y ?? 0) - 48
            width: (face?.width ?? 1) + 96; height: (face?.height ?? 1) + 96
            visible: true
            color: "transparent"
            title: "window-shelf-slide " + bar.mark + "-halo"
            flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint | Qt.WindowTransparentForInput
            function leave() {
                light.opacity = 0;
                destroy(300);
            }
            Around {
                id: light
                anchors.fill: parent
                tint: bar.tint
                corner: bar.options.radius
                // Inside its own window the bar has no copy to follow, so the light only comes and goes.
                Behavior on opacity { NumberAnimation { duration: 260 } }
            }
        }
    }

    // ---- What is seen

    property Window window: Window {
        id: window
        x: bar.home.x; y: bar.home.y; width: Math.max(1, bar.home.width); height: Math.max(1, bar.home.height)
        color: "transparent"
        title: "window-shelf-slide " + bar.mark
        flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint
        onFrameSwapped: if (bar.moving === "effect" && !bar.ready && ++bar.pictures === 2) bar.begin(false, bar.lasts)

        Item {
            id: base
            anchors.fill: parent
            clip: bar.moving === "inside"
            Item {
                id: face
                readonly property bool door: bar.options.three_d
                width: (window?.width ?? 0) - (bar.vertical ? bar.options.margin : 0)
                height: (window?.height ?? 0) - (bar.vertical ? 0 : bar.options.margin)
                x: (bar.options.side === "left" ? bar.options.margin : 0) + (door ? 0 : bar.outwards[0] * bar.away)
                y: (bar.options.side === "top" ? bar.options.margin : 0) + (door ? 0 : bar.outwards[1] * bar.away)
                opacity: door ? Math.min(1, (1 - Math.max(0, Math.min(1, bar.away))) * 3) : 1
                // Hinged on its edge, like a door.
                transform: Rotation {
                    origin.x: bar.options.side === "right" ? face.width : bar.vertical ? 0 : face.width / 2
                    origin.y: bar.options.side === "bottom" ? face.height : bar.vertical ? face.height / 2 : 0
                    axis: bar.vertical ? Qt.vector3d(0, 1, 0) : Qt.vector3d(1, 0, 0)
                    angle: face.door ? bar.away * 86 * (bar.options.side === "left" || bar.options.side === "bottom" ? -1 : 1) : 0
                }
                Backdrop {
                    id: back
                    anchors.fill: parent
                    options: bar.options
                    tint: bar.tint
                    light: Kirigami.Theme.backgroundColor.hslLightness > 0.5
                }
                Panel {
                    id: panel
                    anchors.fill: parent
                    bar: bar
                    look: back.look
                }
            }
        }
    }

    // Its size depends on names and icons that arrive a moment later.
    property Connections grown: Connections {
        target: panel
        function onWantedChanged() {
            Qt.callLater(bar.place);
        }
    }

    function leave() {
        shown = false;
        release();
        closeMenu();
        host.tip(null);
        stop();
        if (options.reserve)
            host.keepRoom(options.id, null);
        window.destroy();
        destroy(400);
    }
}
