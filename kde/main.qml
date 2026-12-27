// Window Shelf inside KWin (Plasma 6, Wayland). The program window-shelf decides and this carries it out: it tells what happens
// to the windows and asks, in one long call, what to do next. The program loads it when the session starts, so nothing is
// written in KDE's own settings. A hidden window is a minimized one: whatever stops, the task bar still brings it back.
import QtQuick as Quick
import QtQuick
import org.kde.kwin

Item {
    id: root
    readonly property alias owner: owner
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
    property var look: ({motion: "smooth", accent: "Cyan", glow: true, glow_style: "Around"})
    property var strips: []
    property var keys: []
    property var slides: ({})       // id -> Slide
    property var fading: ({})       // id -> a Slide that has arrived and whose light is still going
    property var rests: ({})        // id -> the strip of a hidden window that stays in sight
    property var bars: ({})         // id -> Bar
    property var found: ({})        // "app:mail.desktop" -> {name, icons, actions, wm_class} or {gone}, from the program
    property int changes: 0         // counts what can change which apps are open
    property var previews: null
    property var light: null
    property bool closed: true      // until the program knows who this is
    readonly property color tint: colors[look.accent] ?? colors.Cyan

    // ---- The program

    Component {
        id: eventCall
        DBusCall {
            service: root.name; path: root.base; dbusInterface: "io.github.MaxTheMiracle.WindowShelf1"; method: "Event"
            onFinished: destroy()
            onFailed: {
                console.warn("window-shelf: the program did not answer to", method);
                destroy();
            }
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
        setBars([]);
        lightOff();
        previews?.leave();
        for (const id in rests)
            unrest(id);
        for (const id in fading)
            fading[id].gone();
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
        previews?.leave();
        for (const id in rests)
            unrest(id);
        setBars([]);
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
        on(window.minimizedChanged, () => {
            if (!window.minimized && !root.slides[entry.id])
                root.unrest(entry.id);
            root.send({type: window.minimized ? "minimized" : "restored", id: entry.id});
        });
        on(window.fullScreenChanged, () => root.freeEdges());
        entries[entry.id] = entry;
        entry.sent = JSON.stringify(describe(entry));
        send({type: "window", window: describe(entry)});
        // KWin can say that a new window has the focus before saying that it exists.
        if (focused() === entry.id)
            send({type: "focus", id: entry.id});
        // KWin does not always give the focus to an app that was opened from a bar.
        if (expected && Date.now() < expected.until && belongs(window, expected.item, expected.info)) {
            expected = null;
            Workspace.activeWindow = window;
        }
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
                    ++root.changes;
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
            ++root.changes;
            if (window.dock)
                settled.restart();
        }
        function onWindowRemoved(window) {
            if (window.dock)
                settled.restart();
            const entry = root.find(window);
            if (!entry)
                return;
            root.slides[entry.id]?.end(false);
            root.fading[entry.id]?.gone();
            root.unrest(entry.id);
            root.previews?.leave();
            delete root.entries[entry.id];
            ++root.changes;
            root.send({type: "closed", id: entry.id});
        }
        function onWindowActivated() {
            root.freeEdges();
            if (root.listener && root.focused() !== null)
                root.listener.pressed("Escape");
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
            setBars(action.bars);
            break;
        case "found":
            // Bars that show something new are placed again by themselves.
            if (JSON.stringify(found) !== JSON.stringify(action.items))
                found = action.items;
            break;
        case "key":
            listener?.pressed(action.key);
            break;
        case "show_bar":
            bars[action.id]?.show(action.animation_ms, action.keyboard);
            break;
        case "hide_bar":
            bars[action.id]?.hide(action.animation_ms);
            break;
        case "rest":
            if (action.visible_pixels > 0 && entry?.window.minimized && !slides[action.id])
                rest(entry, action.side, action.visible_pixels);
            else if (!action.visible_pixels)
                unrest(action.id);
            break;
        case "previews": {
            const chosen = action.ids.map(id => entries[id]).filter(e => e);
            previews?.leave();
            if (chosen.length)
                previews = previewWindow.createObject(owner, {host: root, entries: chosen, side: action.side, area: monitors()[action.monitor]});
            break;
        }
        case "hide":
            if (!entry || entry.window.minimized)
                break;
            entry.window.keepAbove = entry.above ? false : entry.window.keepAbove;
            entry.above = false;
            if (entry.window.minimizable)
                move(entry, true, action.side, action.animation_ms, action.visible_pixels);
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
            move(entry, false, action.side, action.animation_ms, rests[entry.id]?.pixels ?? 0);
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

    function move(entry, hidden, side, ms, pixels) {
        const slide = slides[entry.id];
        fading[entry.id]?.gone();
        previews?.leave();
        if (slide?.ready)
            slide.turn(hidden);
        else if (slide)  // Changed its mind before anything was seen.
            slide.end(false);
        else if (ms > 0)
            slides[entry.id] = slideWindow.createObject(owner, {entry, hidden, side, ms, pixels});
        else if (hidden && pixels > 0)
            Qt.callLater(() => entry.window.minimized && root.rest(entry, side, pixels));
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
            property int pixels         // that stay in sight at the edge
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
                const out = pixels ? margin + pixels : 0;
                switch (side) {
                case "left": return [area.x - x - width + out, 0];
                case "right": return [area.x + area.width - x - out, 0];
                case "top": return [0, area.y - y - height + out];
                default: return [0, area.y + area.height - y - out];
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
                root.unrest(entry.id);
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
                if (finish && ready && !hidden && wave.item) {
                    // The window has arrived. Its copy gives way to it, and the light goes on over it.
                    root.ring({still: entry.id});
                    copy.visible = false;
                    root.fading[entry.id] = slide;
                    return;
                }
                root.ring({unveil: entry.id});
                if (finish && hidden && pixels)
                    root.rest(entry, side, pixels);
                visible = false;
                destroy(50);
            }
            function gone() {
                if (root.fading[entry.id] === slide)
                    delete root.fading[entry.id];
                if (!root.slides[entry.id])
                    root.ring({unveil: entry.id});
                visible = false;
                destroy(50);
            }
            Timer {
                id: clock
                property bool fresh: true
                onTriggered: slide.end()
            }

            Loader {
                anchors.fill: parent
                active: root.look.glow && root.glowStyle() === "Around"
                sourceComponent: Around { tint: root.tint }
            }
            WindowThumbnail {
                x: slide.margin; y: slide.margin
                width: slide.width - 2 * slide.margin; height: slide.height - 2 * slide.margin
                client: slide.entry.window
                id: copy
            }
            // The light runs inside the window, from the pointer, and may outlast the slide.
            Loader {
                id: wave
                x: copy.x; y: copy.y; width: copy.width; height: copy.height
                active: slide.ready && root.look.glow && root.glowStyle() !== "Around"
                sourceComponent: Wave {
                    style: root.look.glow_style
                    tint: root.tint
                    side: slide.side
                    // Seen from where the window rests, as the pointer does not move with it.
                    pointer: Qt.point(Workspace.cursorPos.x - slide.start.x, Workspace.cursorPos.y - slide.start.y)
                    Component.onCompleted: {
                        pointer = pointer;
                        ms = slide.hidden ? Math.max(450, slide.ms * 2) : Math.max(700, slide.ms + 350);
                    }
                    onDone: {
                        wave.active = false;
                        if (root.fading[slide.entry.id] === slide)
                            slide.gone();
                    }
                }
            }
        }
    }

    // ---- A strip of a hidden window that stays in sight, and brings it when it is clicked.

    function rest(entry, side, pixels) {
        unrest(entry.id);
        const f = entry.window.frameGeometry, m = entry.window.output.geometry;
        const [x, y, width, height] = {
            left: [m.x, f.y, pixels, f.height], right: [m.x + m.width - pixels, f.y, pixels, f.height],
            top: [f.x, m.y, f.width, pixels], bottom: [f.x, m.y + m.height - pixels, f.width, pixels],
        }[side].map(Math.round);
        rests[entry.id] = restWindow.createObject(owner, {entry, side, pixels, x, y, width, height, visible: !fullscreenOn(screens().indexOf(entry.window.output))});
    }
    function unrest(id) {
        const old = rests[id];
        delete rests[id];
        if (old) {
            old.visible = false;
            old.destroy(50);
        }
    }
    Component {
        id: restWindow
        Quick.Window {
            id: peek
            property var entry
            property string side
            property int pixels
            color: "transparent"
            title: "window-shelf-rest " + entry.id
            flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint
            WindowThumbnail {
                readonly property var f: peek.entry.window.frameGeometry
                width: f.width; height: f.height
                x: peek.side === "left" ? peek.width - width : 0
                y: peek.side === "top" ? peek.height - height : 0
                client: peek.entry.window
            }
            MouseArea {
                anchors.fill: parent
                onPressed: root.send({type: "pick", id: peek.entry.id})
            }
        }
    }

    Component {
        id: previewWindow
        Previews {}
    }

    // ---- Shelf Bars (see Bar.qml), and what they ask for

    property var listener: null     // the bar that has the keyboard
    property var expected: null     // an app that was just opened from a bar
    property var rooms: ({})        // bar -> the room it keeps
    property int barNumber: 0

    Component {
        id: barParts
        Bar {}
    }
    // Only the bars that changed are made again.
    function setBars(wanted) {
        const lookNow = JSON.stringify([look.accent, look.glow, look.glow_style, look.motion]);
        const keyOf = b => JSON.stringify(b) + lookNow;
        for (const id in bars) {
            if (!wanted.some(b => b.id === id && keyOf(b) === bars[id].key)) {
                bars[id].leave();
                delete bars[id];
            }
        }
        for (const options of wanted) {
            if (bars[options.id])
                continue;
            const bar = barParts.createObject(owner, {host: root, options, mark: "bar-" + ++barNumber, key: keyOf(options), covered: !options.auto_hide && fullscreenOn(options.on)});
            bars[options.id] = bar;
            bar.place();
        }
    }
    function glowStyle() {
        return look.glow_style ?? "Around";
    }
    function cursor() {
        return Workspace.cursorPos;
    }
    function workArea(monitor) {
        const a = Workspace.clientArea(KWin.MaximizeArea, screens()[monitor], Workspace.currentDesktop);
        return {x: Math.round(a.x), y: Math.round(a.y), width: Math.round(a.width), height: Math.round(a.height)};
    }
    // Whether another monitor goes on past this side.
    function isInner(monitor, side) {
        const all = monitors(), m = all[monitor], meet = (a, al, b, bl) => a < b + bl && b < a + al;
        return all.some((o, i) => i !== monitor && {
            left: o.x + o.width === m.x && meet(m.y, m.height, o.y, o.height), right: m.x + m.width === o.x && meet(m.y, m.height, o.y, o.height),
            top: o.y + o.height === m.y && meet(m.x, m.width, o.x, o.width), bottom: m.y + m.height === o.y && meet(m.x, m.width, o.x, o.width),
        }[side]);
    }
    // A panel came, went or changed: a moment later the bars that are out find their place again.
    Timer {
        id: settled
        interval: 400
        onTriggered: {
            for (const id in root.bars) {
                if (root.bars[id].shown && !root.bars[id].moving)
                    root.bars[id].place();
            }
        }
    }

    function belongs(window, item, info) {
        const plain = text => String(text ?? "").toLowerCase().replace(/\.desktop$/, "");
        const names = [plain(item.target), plain(info?.wm_class)].filter(n => n);
        return names.includes(plain(window.desktopFileName)) || names.includes(plain(window.resourceClass));
    }
    function windowsOf(item, info) {
        return Object.values(entries).filter(e => belongs(e.window, item, info));
    }
    function isOpen(item, info, _changes) {
        return windowsOf(item, info).length > 0;
    }
    Component {
        id: askCall
        DBusCall {
            service: root.name; path: root.base + "/Desktop"; dbusInterface: "io.github.MaxTheMiracle.WindowShelf.Desktop1"
            onFinished: destroy()
            onFailed: {
                console.warn("window-shelf: the program did not answer to", method);
                destroy();
            }
        }
    }
    function ask(method, ...values) {
        askCall.createObject(root, {method, arguments: values}).call();
    }
    // An app that is open comes to the front, and with another it opens once more.
    function open(item, info, another, action) {
        const mine = item.kind === "app" && !another ? windowsOf(item, info) : [];
        if (mine.length) {
            const order = Array.from(Workspace.stackingOrder), last = mine.sort((a, b) => order.indexOf(b.window) - order.indexOf(a.window))[0];
            // One with a rule slides back. The others are brought a moment later, without waiting for anybody.
            if (last.window.minimized) {
                send({type: "pick", id: last.id});
                bring.entry = last;
                bring.restart();
            } else {
                show(last, {activate: true});
            }
            return;
        }
        if (item.kind === "app")
            expected = {item, info, until: Date.now() + 15000};
        const fresh = item.kind === "app" && another && !action && info?.actions?.some(a => a.id === "new-window") ? "new-window" : action;
        ask("Open", item.kind, item.target, fresh);
    }
    Timer {
        id: bring
        property var entry
        interval: 250
        onTriggered: {
            if (root.entries[entry.id] && entry.window.minimized && !root.slides[entry.id])
                root.show(entry, {side: "bottom", animation_ms: 0, activate: true});
        }
    }
    function openSettings() {
        ask("Settings");
    }
    function removeItem(id, index) {
        ask("RemoveItem", id, String(index));
    }
    // The program holds the room and the keyboard with a clear surface of its own, as KWin gives neither to its scripts.
    function keepRoom(id, room) {
        if (JSON.stringify(rooms[id] ?? null) === JSON.stringify(room))
            return;
        if (room)
            rooms[id] = room;
        else
            delete rooms[id];
        ask("Keep", JSON.stringify(Object.values(rooms)));
    }
    function listen(bar) {
        const old = listener;
        listener = bar;
        if (old && bar)
            old.release();
        if (!bar) {
            catcher?.destroy();
            catcher = null;
        }
        ask("Listen", !!bar);
    }
    // With the keyboard on a bar, a click anywhere else ends it. This goes under the bar, so it comes first.
    property var catcher: null
    function catchClicks() {
        catcher = catcher ?? catcherWindow.createObject(owner);
    }
    Component {
        id: catcherWindow
        Quick.Window {
            readonly property var all: Workspace.virtualScreenGeometry
            x: all.x; y: all.y; width: all.width; height: all.height
            visible: true
            color: "transparent"
            title: "window-shelf-catcher"
            flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: root.listener?.pressed("Escape")
            }
        }
    }

    // The name of what is under the pointer, when a bar has no labels.
    property var label: null
    property var labelCell: null
    function tip(what, cell) {
        if (!what && cell && labelCell !== cell)
            return;
        label?.destroy();
        label = null;
        labelCell = what?.cell ?? null;
        if (what)
            label = tipWindow.createObject(owner, what);
    }
    Component {
        id: tipWindow
        Quick.Window {
            id: tipView
            property var cell
            property string name
            property var bar
            readonly property int gap: bar.options.spacing + 8
            width: Math.ceil(words.implicitWidth) + 20; height: Math.ceil(words.implicitHeight) + 12
            color: "transparent"
            title: "window-shelf-tip"
            flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint | Qt.WindowTransparentForInput
            Timer {
                running: true
                interval: 350
                onTriggered: {
                    const p = tipView.cell.mapToGlobal(0, 0), {side} = tipView.bar.options, m = tipView.bar.monitor, w = tipView.width, h = tipView.height, c = tipView.cell;
                    const [x, y] = {
                        left: [p.x + c.width + tipView.gap, p.y + (c.height - h) / 2], right: [p.x - w - tipView.gap, p.y + (c.height - h) / 2],
                        top: [p.x + (c.width - w) / 2, p.y + c.height + tipView.gap], bottom: [p.x + (c.width - w) / 2, p.y - h - tipView.gap],
                    }[side];
                    tipView.x = Math.round(Math.max(m.x + 4, Math.min(m.x + m.width - w - 4, x)));
                    tipView.y = Math.round(y);
                    tipView.visible = true;
                }
            }
            Rectangle {
                anchors.fill: parent
                radius: 8
                color: "#f01c1f24"
                Text {
                    id: words
                    anchors.centerIn: parent
                    text: tipView.name
                    textFormat: Text.PlainText
                    color: "#f3f7fa"
                    font.pixelSize: 13
                }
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
        for (const id in rests)
            rests[id].visible = !fullscreenOn(screens().indexOf(rests[id].entry.window.output));
        for (const id in bars) {
            const bar = bars[id];
            if (!bar.options.auto_hide && bar.covered !== fullscreenOn(bar.options.on)) {
                bar.covered = !bar.covered;
                bar.window.visible = bar.shown && !bar.covered;
            }
        }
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
            property string typed
            onActivated: root.send({type: "shortcut", name: what})
        }
    }
    // Those that did not change stay: a new one would be taken away again when the old one with its name goes.
    function setKeys(shortcuts) {
        const kept = keys.filter(k => shortcuts.some(s => s.name === k.what && s.keys === k.typed));
        for (const k of keys) {
            if (!kept.includes(k))
                k.destroy();
        }
        const more = shortcuts.filter(s => !kept.some(k => s.name === k.what && s.keys === k.typed));
        keys = kept.concat(more.map(({name, keys}) => shortcut.createObject(root, {
            what: name, typed: keys, name: "Window Shelf " + name + " " + keys, text: "Window Shelf: " + name.replace(/^rule:/, ""), sequence: sequence(keys),
        })));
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
