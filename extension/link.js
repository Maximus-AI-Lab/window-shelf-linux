import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

export const NAME = 'io.github.MaxTheMiracle.WindowShelf';
const PATH = '/io/github/MaxTheMiracle/WindowShelf';
const INTERFACE = 'io.github.MaxTheMiracle.WindowShelf1';

export function call(method, args = null) {
    return new Promise((resolve, reject) => {
        Gio.DBus.session.call(NAME, PATH, INTERFACE, method, args === null ? null : new GLib.Variant('(s)', [args]),
            null, Gio.DBusCallFlags.NONE, 10_000, null, (bus, result) => {
                try {
                    resolve(bus.call_finish(result).recursiveUnpack()[0]);
                } catch (e) {
                    reject(e);
                }
            });
    });
}

export function property(name) {
    return new Promise((resolve, reject) => {
        Gio.DBus.session.call(NAME, PATH, 'org.freedesktop.DBus.Properties', 'Get', new GLib.Variant('(ss)', [INTERFACE, name]),
            null, Gio.DBusCallFlags.NONE, 10_000, null, (bus, result) => {
                try {
                    resolve(bus.call_finish(result).recursiveUnpack()[0]);
                } catch (e) {
                    reject(e);
                }
            });
    });
}

// The Rust program that decides. The bus starts it, and it is started again if it ever stops.
export class Link {
    constructor(connected, act) {
        this._tries = 0;
        this._signal = Gio.DBus.session.signal_subscribe(null, INTERFACE, 'Actions', PATH, null, Gio.DBusSignalFlags.NONE,
            (_bus, sender, _path, _interface, _name, parameters) => {
                // Any program can send a signal with this name. Only the owner of ours is listened to.
                if (!this._owner || sender !== this._owner)
                    return;
                try {
                    act(JSON.parse(parameters.recursiveUnpack()[0]));
                } catch (e) {
                    console.warn(`Window Shelf: ${e.message}`);
                }
            });
        this._watch = Gio.bus_watch_name(Gio.BusType.SESSION, NAME, Gio.BusNameWatcherFlags.AUTO_START, (_bus, _name, owner) => {
            this._owner = owner;
            this._since = GLib.get_monotonic_time();
            connected();
        }, () => {
            this._owner = null;
            this._again();
        });
    }

    _again() {
        if (this._timer || this._closed)
            return;
        if (this._since && GLib.get_monotonic_time() - this._since > 60_000_000)
            this._tries = 0;
        if (this._tries >= 5) {
            console.warn('Window Shelf: its service keeps stopping, so it stays off until the next login.');
            return;
        }
        this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 500 * 2 ** this._tries++, () => {
            this._timer = 0;
            Gio.DBus.session.call('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'StartServiceByName',
                new GLib.Variant('(su)', [NAME, 0]), null, Gio.DBusCallFlags.NONE, 10_000, null, (bus, result) => {
                    try {
                        bus.call_finish(result);
                    } catch (e) {
                        console.warn(`Window Shelf: ${e.message}`);
                        this._again();
                    }
                });
            return GLib.SOURCE_REMOVE;
        });
    }

    send(event) {
        if (this._owner)
            call('Event', JSON.stringify(event)).catch(e => console.warn(`Window Shelf: ${e.message}`));
    }

    close() {
        this._closed = true;
        this._owner = null;
        if (this._timer)
            GLib.source_remove(this._timer);
        this._timer = 0;
        Gio.DBus.session.signal_unsubscribe(this._signal);
        Gio.bus_unwatch_name(this._watch);
    }
}
