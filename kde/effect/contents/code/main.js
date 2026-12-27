"use strict";
// Moves the copies that Window Shelf makes, at the speed of the screen, and keeps the real window out of sight meanwhile.
// It only listens to the title of one invisible window of ../../main.qml, which moves by a pixel for each message.
const veils = {}, slides = {}, copies = {}, waits = {};
let next = 0;

function curve(motion) {
    return motion === "bounce" ? QEasingCurve.OutBack : motion === "snappy" ? QEasingCurve.OutExpo : QEasingCurve.OutQuint;
}

function heard(bell) {
    const m = JSON.parse(bell.caption.slice("window-shelf-bell ".length));
    if (m.veil !== undefined) {
        next = m.on ? m.veil : 0;
    } else if (m.unveil) {
        if (veils[m.unveil])
            cancel(veils[m.unveil]);
        // The copy is about to close. Neither KDE's animation for that nor a last frame at its first place may be seen.
        if (copies[m.unveil])
            set({window: copies[m.unveil], duration: 1, type: Effect.Opacity, from: 0, to: 0, keepAlive: false});
        // One that stays where it ends would also keep the closed copy on the screen for ever.
        if (slides[m.unveil])
            cancel(slides[m.unveil].id);
        if (waits[m.unveil])
            cancel(waits[m.unveil]);
        delete waits[m.unveil];
        delete veils[m.unveil];
        delete slides[m.unveil];
        delete copies[m.unveil];
    } else if (m.still) {
        // It has arrived: from here on it is a window like any other, in the place where it ended.
        if (veils[m.still])
            cancel(veils[m.still]);
        if (slides[m.still])
            cancel(slides[m.still].id);
        delete veils[m.still];
        delete slides[m.still];
    } else if (m.wait) {
        // One that arrives is not seen until it starts from its edge.
        if (copies[m.wait])
            waits[m.wait] = set({window: copies[m.wait], duration: 1, type: Effect.Opacity, from: 0, to: 0});
    } else if (m.turn) {
        const s = slides[m.turn];
        if (s) {
            s.back = !s.back;
            redirect(s.id, s.back ? Effect.Backward : Effect.Forward, Effect.DontTerminate);
        }
    } else if (m.slide && copies[m.slide]) {
        const away = {value1: m.dx, value2: m.dy}, home = {value1: 0, value2: 0};
        slides[m.slide] = {back: false, id: animate({
            window: copies[m.slide], duration: m.ms, curve: curve(m.motion), type: Effect.Translation, from: m.hidden ? home : away, to: m.hidden ? away : home,
        })};
        redirect(slides[m.slide].id, Effect.Forward, Effect.DontTerminate);
        if (waits[m.slide])
            cancel(waits[m.slide]);
        delete waits[m.slide];
    }
}

function added(window) {
    const caption = window.caption;
    if (caption.startsWith("window-shelf-bell ")) {
        window.windowFrameGeometryChanged.connect(() => heard(window));
    } else if (caption.startsWith("window-shelf-slide ")) {
        copies[caption.slice("window-shelf-slide ".length)] = window;
        // KDE's own animations for windows that open and close stay away from it.
        effect.grab(window, Effect.WindowAddedGrabRole, true);
        effect.grab(window, Effect.WindowClosedGrabRole, true);
    } else {
        // The one that is minimized or restored between two messages is the one those messages are about.
        window.minimizedChanged.connect(() => {
            if (!next)
                return;
            if (veils[next])
                cancel(veils[next]);
            veils[next] = set({window: window, duration: 1, type: Effect.Opacity, from: 0, to: 0});
        });
    }
}

effects.windowAdded.connect(added);
effects.stackingOrder.forEach(added);
