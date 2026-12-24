// Window Shelf inside KWin (Plasma 6, Wayland). The program window-shelf decides and this carries it out: it tells what happens
// to the windows and asks, in one long call, what to do next. The program loads it when the session starts, so nothing is
// written in KDE's own settings. A hidden window is a minimized one: whatever stops, the task bar still brings it back.
import QtQuick as Quick
import QtQuick
import org.kde.kwin

Item {
    id: root
    // The owner of the windows. Qt keeps one that belongs to an Item out of sight until that Item is itself in a window, and here it never is.
    QtObject {
        id: owner
    }

    readonly property string name: "io.github.MaxTheMiracle.WindowShelf"
    readonly property string base: "/io/github/MaxTheMiracle/WindowShelf"
    readonly property var colors: ({
        Cyan: "#00e5ff", Violet: "#9d5cff", Magenta: "#ff3dae", Lime: "#7cff4f", Orange: "#ff8a1f", Red: "#ff3b4e", Gold: "#e8b84a",
        Silver: "#dce2e9", Ice: "#b5dbff", Mint: "#61f0da", Lavender: "#c4aaff", Peach: "#ffa460", Coral: "#ff7a70",
    })
    property var entries: ({})      // id -> {id, window, sent, off}
    property int lastId: 0
    property var look: ({motion: "smooth", accent: "Cyan", glow: true})
    property var strips: []
    property var keys: []
    property var slides: ({})       // id -> Slide
    property var light: null
    property bool closed: true      // until the program knows who this is
    readonly property color tint: colors[look.accent] ?? colors.Cyan

    // ---- The program

    Component {
        id: eventCall
        DBusCall {
            service: root.name; path: root.base; dbusInterface: "io.github.MaxTheMiracle.WindowShelf1"; method: "Event"
            onFinished: destroy()
            onFailed: destroy()
        }
    }
    function send(event) {
        if (!closed)
            eventCall.createObject(root, {arguments: [JSON.stringify(event)]}).call();
    }
    DBusCall {
        id: hello
        service: root.name; path: root.base; dbusInterface: "io.github.MaxTheMiracle.WindowShelf1"; method: "Event"
        onFinished: next.call()
        onFailed: root.quit()
    }
    DBusCall {
        id: next
        service: root.name; path: root.base + "/Desktop"; dbusInterface: "io.github.MaxTheMiracle.WindowShelf.Desktop1"; method: "Next"
        onFinished: values => {
            // The next question goes first: a mistake with one answer must not end the conversation.
            call();
            for (const action of JSON.parse(values[0]))
                root.act(action);
        }
        // The program is gone. It loads this again when it is back, and until then nothing of ours stays on the screen.
        onFailed: root.quit()
    }
    function quit() {
        closed = true;
        setEdges([]);
        setKeys([]);
        lightOff();
        for (const id in slides)
            slides[id].end(false);
        for (const id in entries)
            entries[id].off.forEach(stop => stop());
        entries = {};
    }

    // ---- Windows

    function screens() {
        return Workspace.screens;
    }
    function monitors() {
        return screens().map(s => ({x: Math.round(s.geometry.x), y: Math.round(s.geometry.y), width: Math.round(s.geometry.width), height: Math.round(s.geometry.height)}));
    }
    function primary() {
        return Math.max(0, screens().indexOf(Workspace.screenOrder[0]));
    }
    function moved() {
        for (const id in slides)
            slides[id].end();
        send({type: "monitors", monitors: monitors(), primary: primary()});
    }
    function find(window) {
        for (const id in entries) {
            if (entries[id].window === window)
                return entries[id];
        }
        return null;
    }
    // A dialog counts as its app window.
    function focused() {
        let window = Workspace.activeWindow;
        for (let i = 0; i < 20 && window && window.transientFor; i++)
            window = window.transientFor;
        return window ? find(window)?.id ?? null : null;
    }
    function describe(entry) {
        const w = entry.window, app = w.desktopFileName ? String(w.desktopFileName) : "";
        return {
            id: entry.id, app: app && !app.endsWith(".desktop") ? app + ".desktop" : app, class: String(w.resourceClass), title: w.caption,
            monitor: Math.max(0, screens().indexOf(w.output)), minimized: w.minimized,
        };
    }
    function track(window) {
        // Without a class it is one of KWin's own windows, or of ours.
        if (!window?.normalWindow || window.skipTaskbar || window.transientFor || !String(window.resourceClass) || find(window))
            return;
        const entry = {id: ++lastId, window, off: []}, on = (signal, handler) => {
            signal.connect(handler);
            entry.off.push(() => signal.disconnect(handler));
        };
        const changed = () => root.changed(entry);
        on(window.captionChanged, changed);
        on(window.windowClassChanged, changed);
        on(window.desktopFileNameChanged, changed);
        on(window.outputChanged, changed);
        on(window.minimizedChanged, () => root.send({type: window.minimized ? "minimized" : "restored", id: entry.id}));
        on(window.fullScreenChanged, () => root.freeEdges());
        entries[entry.id] = entry;
        entry.sent = JSON.stringify(describe(entry));
        send({type: "window", window: describe(entry)});
        // KWin can say that a new window has the focus before saying that it exists.
        if (focused() === entry.id)
            send({type: "focus", id: entry.id});
    }
    // Titles can change many times a second, so changes go out together.
    property var pending: ({})
    function changed(entry) {
        pending[entry.id] = true;
        later.start();
    }
    Timer {
        id: later
        interval: 250
        onTriggered: {
            for (const id in root.pending) {
                const entry = root.entries[id], text = entry && JSON.stringify(root.describe(entry));
                if (entry && text !== entry.sent) {
                    entry.sent = text;
                    root.send({type: "window", window: JSON.parse(text)});
                }
            }
            root.pending = {};
        }
    }

    Connections {
        target: Workspace
        function onWindowAdded(window) {
            root.track(window);
        }
        function onWindowRemoved(window) {
            const entry = root.find(window);
            if (!entry)
                return;
            root.slides[entry.id]?.end(false);
            delete root.entries[entry.id];
            root.send({type: "closed", id: entry.id});
        }
        function onWindowActivated() {
            root.freeEdges();
            root.send({type: "focus", id: root.focused()});
        }
        function onScreensChanged() {
            root.moved();
        }
        function onScreenOrderChanged() {
            root.moved();
        }
        function onVirtualScreenGeometryChanged() {
            root.moved();
        }
        function onCurrentDesktopChanged() {
            root.freeEdges();
        }
    }

    // ---- What to do

    function act(action) {
        const entry = entries[action.id];
        switch (action.type) {
        case "configure":
            look = action;
            setEdges(action.edges);
            setKeys(action.shortcuts);
            break;
        case "hide":
            if (!entry || entry.window.minimized)
                break;
            entry.window.keepAbove = entry.above ? false : entry.window.keepAbove;
            entry.above = false;
            if (entry.window.minimizable)
                move(entry, true, action.side, action.animation_ms);
            else  // It has to be known as visible, or its edge would try to bring it.
                send({type: "restored", id: entry.id});
            break;
        case "show":
            if (entry)
                show(entry, action);
            break;
        case "raise":
            if (entry)
                Workspace.activeWindow = entry.window;
            break;
        case "light":
            lightOn(action);
            break;
        case "light_off":
            lightOff();
            break;
        }
    }
    function show(entry, action) {
        const w = entry.window;
        if (!w.onAllDesktops && !w.desktops.includes(Workspace.currentDesktop))
            w.desktops = [Workspace.currentDesktop];
        if (w.minimized)
            move(entry, false, action.side, action.animation_ms);
        if (action.above && !w.keepAbove) {
            w.keepAbove = true;
            entry.above = true;
        }
        if (action.activate)
            Workspace.activeWindow = w;
        else
            Workspace.raiseWindow(w);
    }

    // ---- Motion. A copy of the window slides, and KWin moves that copy at the speed of the screen (see effect/). The real one is
    // minimized or restored at once, out of sight, so clicks and keys already go where they should.

    function ring(message) {
        bell.title = "window-shelf-bell " + JSON.stringify(message);
        bell.x = bell.x === -20 ? -21 : -20;
    }
    property var bell: null
    Component {
        id: bellWindow
        Quick.Window {
            x: -20; y: -20; width: 1; height: 1
            visible: true
            color: "transparent"
            title: "window-shelf-bell {}"
            flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint | Qt.WindowTransparentForInput
        }
    }

    function move(entry, hidden, side, ms) {
        const slide = slides[entry.id];
        if (slide?.ready)
            slide.turn(hidden);
        else if (slide)  // Changed its mind before anything was seen.
            slide.end(false);
        else if (ms > 0)
            slides[entry.id] = slideWindow.createObject(owner, {entry, hidden, side, ms});
        // One that leaves waits until its copy is over it, or there would be a moment with neither.
        if (!slides[entry.id] || slides[entry.id].ready || !hidden)
            swap(entry, hidden, !!slides[entry.id]);
    }
    function swap(entry, hidden, veiled) {
        ring({veil: entry.id, on: veiled});
        entry.window.minimized = hidden;
        ring({veil: 0});
    }

    Component {
        id: slideWindow
        Quick.Window {
            id: slide
            property var entry
            property bool hidden
            property string side
            property int ms
            property real at: 0         // how much of the way is done, in milliseconds, when it last turned
            property double since: 0
            readonly property int margin: 48
            readonly property var frame: entry.window.frameGeometry
            property var start: null
            readonly property var area: entry.window.output.geometry

            x: Math.round(start.x) - margin; y: Math.round(start.y) - margin
            width: Math.round(start.width) + 2 * margin; height: Math.round(start.height) + 2 * margin
            color: "transparent"
            title: "window-shelf-slide " + entry.id
            flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint | Qt.WindowTransparentForInput

            function travel() {
                switch (side) {
                case "left": return [area.x - x - width, 0];
                case "right": return [area.x + area.width - x, 0];
                case "top": return [0, area.y - y - height];
                default: return [0, area.y + area.height - y];
                }
            }
            Component.onCompleted: {
                start = {x: frame.x, y: frame.y, width: frame.width, height: frame.height};
                visible = true;
                if (!hidden)
                    root.ring({wait: entry.id});
            }
            // The first picture is empty and the second one has the copy.
            property int pictures: 0
            property bool ready: false
            onFrameSwapped: if (++pictures === 2) begin()
            Timer {
                running: !slide.ready
                interval: 150
                onTriggered: slide.begin()
            }
            function begin() {
                if (ready || root.slides[entry.id] !== slide)
                    return;
                ready = true;
                if (hidden)
                    root.swap(entry, true, true);
                since = Date.now();
                const [dx, dy] = travel();
                root.ring({slide: entry.id, dx, dy, ms, hidden, motion: root.look.motion});
                clock.interval = ms;
                clock.start();
            }
            // Half way, it goes back the way it came.
            function turn(goingAway) {
                if (goingAway === hidden)
                    return;
                const passed = Math.min(ms, Date.now() - since);
                at = Math.min(ms, clock.fresh ? passed : ms - at + passed);
                clock.fresh = false;
                hidden = goingAway;
                since = Date.now();
                root.ring({turn: entry.id});
                clock.interval = Math.max(1, at);
                clock.restart();
                at = ms - at;
            }
            function end(finish = true) {
                clock.stop();
                delete root.slides[entry.id];
                if (finish && hidden && !ready)
                    root.swap(entry, true, false);
                root.ring({unveil: entry.id});
                visible = false;
                destroy(50);
            }
            Timer {
                id: clock
                property bool fresh: true
                onTriggered: slide.end()
            }

            Repeater {
                model: root.look.glow ? 7 : 0
                Rectangle {
                    required property int index
                    readonly property int out: index * 6
                    x: slide.margin - out; y: slide.margin - out
                    width: slide.width - 2 * slide.margin + 2 * out; height: slide.height - 2 * slide.margin + 2 * out
                    radius: 12 + out
                    color: "transparent"
                    border.width: index ? 6 : 2
                    border.color: Qt.alpha(root.tint, index ? 0.34 * (1 - index / 7) : 0.95)
                    antialiasing: true
                }
            }
            WindowThumbnail {
                x: slide.margin; y: slide.margin
                width: slide.width - 2 * slide.margin; height: slide.height - 2 * slide.margin
                client: slide.entry.window
            }
        }
    }

    // ---- Edges: clear strips one pixel deep, so nothing runs while the pointer is anywhere else.

    function strip(side, m, depth) {
        switch (side) {
        case "left": return [m.x, m.y, depth, m.height];
        case "right": return [m.x + m.width - depth, m.y, depth, m.height];
        case "top": return [m.x, m.y, m.width, depth];
        default: return [m.x, m.y + m.height - depth, m.width, depth];
        }
    }
    function fullscreenOn(monitor) {
        const w = Workspace.activeWindow;
        return !!w && w.fullScreen && !w.minimized && w.output === screens()[monitor];
    }
    function setEdges(edges) {
        for (const s of strips)
            s.destroy();
        const all = monitors();
        strips = edges.filter(e => all[e.monitor]).map(watch => {
            const [x, y, width, height] = strip(watch.side, all[watch.monitor], watch.inner ? 3 : 1);
            return edgeWindow.createObject(owner, {watch, x, y, width, height, visible: !fullscreenOn(watch.monitor)});
        });
    }
    // A full screen app keeps the whole of its screen.
    function freeEdges() {
        for (const s of strips)
            s.visible = !fullscreenOn(s.watch.monitor);
    }
    Component {
        id: edgeWindow
        Quick.Window {
            id: strip
            property var watch
            color: "transparent"
            title: "window-shelf-edge"
            flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint
            function tell(type) {
                root.send({type, monitor: watch.monitor, side: watch.side, fullscreen: root.fullscreenOn(watch.monitor)});
            }
            MouseArea {
                anchors.fill: parent
                hoverEnabled: true
                onEntered: if (!strip.watch.click) strip.tell("edge")
                onExited: if (!strip.watch.click) strip.tell("edge_left")
                onPressed: if (strip.watch.click) strip.tell("edge_click")
            }
        }
    }

    function lightOn({monitor, side, ms}) {
        lightOff();
        const m = monitors()[monitor];
        if (!m)
            return;
        const across = side === "left" || side === "right", length = 280, depth = 18, p = Workspace.cursorPos, [x, y] = strip(side, m, depth);
        const clamp = (v, low, high) => Math.min(high, Math.max(low, v));
        light = lightWindow.createObject(owner, {
            side, ms, across,
            x: across ? x : clamp(p.x - length / 2, m.x, m.x + m.width - length), y: across ? clamp(p.y - length / 2, m.y, m.y + m.height - length) : y,
            width: across ? depth : length, height: across ? length : depth, visible: true,
        });
    }
    function lightOff() {
        light?.leave();
        light = null;
    }
    Component {
        id: lightWindow
        Quick.Window {
            id: glow
            property string side
            property int ms
            property bool across
            color: "transparent"
            title: "window-shelf-light"
            flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint | Qt.WindowTransparentForInput
            function leave() {
                shape.opacity = 0;
                destroy(250);
            }
            Rectangle {
                id: shape
                anchors.fill: parent
                opacity: 0
                scale: 1
                Component.onCompleted: opacity = 1
                Behavior on opacity { NumberAnimation { duration: shape.opacity ? 160 : glow.ms; easing.type: Easing.OutQuad } }
                topLeftRadius: glow.side === "right" || glow.side === "bottom" ? 140 : 0
                bottomLeftRadius: glow.side === "right" || glow.side === "top" ? 140 : 0
                topRightRadius: glow.side === "left" || glow.side === "bottom" ? 140 : 0
                bottomRightRadius: glow.side === "left" || glow.side === "top" ? 140 : 0
                readonly property bool near: glow.side === "left" || glow.side === "top"
                gradient: Gradient {
                    orientation: glow.across ? Gradient.Horizontal : Gradient.Vertical
                    GradientStop { position: 0; color: Qt.alpha(root.tint, shape.near ? 0.85 : 0) }
                    GradientStop { position: 1; color: Qt.alpha(root.tint, shape.near ? 0 : 0.85) }
                }
            }
        }
    }

    // ---- Shortcuts, in KDE's own list. "<Super><Shift>F1" there is "Meta+Shift+F1".

    function sequence(keys) {
        const names = {super: "Meta", control: "Ctrl", ctrl: "Ctrl", primary: "Ctrl", alt: "Alt", shift: "Shift"}, parts = [];
        const key = keys.replace(/<([^>]+)>/g, (_, m) => {
            parts.push(names[m.toLowerCase()] ?? m);
            return "";
        });
        const others = {Page_Up: "PgUp", Page_Down: "PgDown", Return: "Return", Escape: "Esc", Delete: "Del", Insert: "Ins", space: "Space", grave: "`", minus: "-",
            equal: "=", comma: ",", period: ".", slash: "/", backslash: "\\", semicolon: ";", apostrophe: "'", bracketleft: "[", bracketright: "]"};
        return [...parts, others[key] ?? (key.length === 1 ? key.toUpperCase() : key)].join("+");
    }
    Component {
        id: shortcut
        ShortcutHandler {
            property string what
            onActivated: root.send({type: "shortcut", name: what})
        }
    }
    function setKeys(shortcuts) {
        for (const k of keys)
            k.destroy();
        keys = shortcuts.map(({name, keys}) => shortcut.createObject(root, {
            what: name, name: "Window Shelf " + name + " " + keys, text: "Window Shelf: " + name.replace(/^rule:/, ""), sequence: sequence(keys),
        }));
    }

    Component.onCompleted: {
        bell = bellWindow.createObject(owner);
        for (const window of Array.from(Workspace.windows))
            track(window);
        hello.arguments = [JSON.stringify({type: "hello", monitors: monitors(), primary: primary(), windows: Object.values(entries).map(describe), focus: focused()})];
        closed = false;
        hello.call();
    }
    Component.onDestruction: quit()
}
