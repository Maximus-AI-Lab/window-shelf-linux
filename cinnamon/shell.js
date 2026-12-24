// What the GNOME extension uses and Cinnamon has under other names. scripts/cinnamon.py makes the rest of this folder
// from the files of the GNOME extension, so both desktops run the same code.
const {Cinnamon, Gio, Meta} = imports.gi;
const main = imports.ui.main, popupMenu = imports.ui.popupMenu;

const handlers = new WeakMap();   // object -> Map(owner -> signal ids)

function connectObject(object, ...args) {
    const owner = args.pop(), ids = [];
    for (let i = 0; i < args.length; i += 2)
        ids.push(object.connect(args[i], args[i + 1]));
    if (!handlers.has(object))
        handlers.set(object, new Map());
    const owners = handlers.get(object);
    owners.set(owner, [...owners.get(owner) ?? [], ...ids]);
}

function disconnectObject(object, owner) {
    handlers.get(object)?.get(owner)?.forEach(id => object.disconnect(id));
    handlers.get(object)?.delete(owner);
}

const params = ({trackFullscreen = false, affectsStruts = false} = {}) => ({visibleInFullscreen: !trackFullscreen, affectsStruts});
const layoutManager = {
    get monitors() {
        return main.layoutManager.monitors;
    },
    get primaryIndex() {
        return main.layoutManager.primaryIndex;
    },
    get primaryMonitor() {
        return main.layoutManager.primaryMonitor;
    },
    addTopChrome: (actor, wanted) => main.layoutManager.addChrome(actor, params(wanted)),
    addChrome: (actor, wanted) => main.layoutManager.addChrome(actor, params(wanted)),
    getWorkAreaForMonitor: index => global.workspace_manager.get_active_workspace().get_work_area_for_monitor(index),
    connect: (signal, call) => main.layoutManager.connect(signal, call),
    disconnect: id => main.layoutManager.disconnect(id),
    get uiGroup() {
        return main.uiGroup;
    },
};

const ActionMode = {NONE: 0, NORMAL: 1, POPUP: 2};
var Main = {
    layoutManager,
    get uiGroup() {
        return main.uiGroup;
    },
    get wm() {
        return main.wm;
    },
    get overview() {
        return {visible: main.overview.visible || main.expo.visible};
    },
    get actionMode() {
        return main.modalCount || this.overview.visible ? ActionMode.POPUP : ActionMode.NORMAL;
    },
    notifyError: (title, text) => main.notifyError(title, text),
    pushModal: actor => main.pushModal(actor) ? actor : null,
    popModal: actor => main.popModal(actor),
};

var Shell = {
    ActionMode,
    AppState: Cinnamon.AppState,
    AppSystem: Cinnamon.AppSystem,
    GLSLEffect: Cinnamon.GLSLEffect,
    SnippetHook: Cinnamon.SnippetHook,
    WindowTracker: Cinnamon.WindowTracker,
};

var PopupMenu = {
    PopupMenu: function (source, _arrow, side) {
        return new popupMenu.PopupMenu(source, side);
    },
    PopupMenuManager: function (actor) {
        return new popupMenu.PopupMenuManager({actor});
    },
    PopupSeparatorMenuItem: popupMenu.PopupSeparatorMenuItem,
};

// Mint keeps light or dark for all apps here.
const PORTAL = 'org.x.apps.portal', portal = Gio.SettingsSchemaSource.get_default().lookup(PORTAL, true) ? new Gio.Settings({schema_id: PORTAL}) : null;
var themeSettings = {
    get enable_animations() {
        return main.animations_enabled;
    },
    get color_scheme() {
        return portal?.get_string('color-scheme') ?? 'default';
    },
    connect: (_signal, call) => portal?.connect('changed::color-scheme', call) ?? 0,
    disconnect: id => id && portal.disconnect(id),
};

var InjectionManager = class InjectionManager {
    constructor() {
        this._undo = [];
    }

    overrideMethod(object, name, make) {
        const original = object[name], own = Object.hasOwn(object, name);
        object[name] = make(original);
        this._undo.push(() => {
            if (own)
                object[name] = original;
            else
                delete object[name];
        });
    }

    clear() {
        this._undo.reverse().forEach(undo => undo());
        this._undo = [];
    }
}

var Extension = class Extension {
    constructor(meta) {
        this.path = meta.path;
    }
}

var scaleOf = actor => {
    const scale = actor.get_resource_scale();
    return Array.isArray(scale) ? scale[1] || 1 : scale;
};

var adjustment = (view, vertical) => (vertical ? view.get_vscroll_bar() : view.get_hscroll_bar()).get_adjustment();

function later(call) {
    return Meta.later_add(Meta.LaterType.IDLE, call);
}

