// Names, icons and launching for the Shelf Bars on KDE. KWin's scripts cannot read app files, so Window Shelf runs this for a moment.
//   gjs -m apps.js look       what it reads: [["app" | "file", target]...]   what it writes: [{name, icons, actions} | {gone}]...
//   gjs -m apps.js open app|file TARGET [ACTION]
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GioUnix from 'gi://GioUnix';
import System from 'system';

const DesktopAppInfo = GioUnix.DesktopAppInfo ?? Gio.DesktopAppInfo;
const lookUp = target => {
    try {
        return DesktopAppInfo.new(target.endsWith('.desktop') ? target : `${target}.desktop`);
    } catch {
        return null;
    }
};
const fileOf = target => target.startsWith('/') ? Gio.File.new_for_path(target) : Gio.File.new_for_uri(target);

function icons(icon, last) {
    if (icon instanceof Gio.FileIcon)
        return [icon.get_file().get_uri(), last];
    return [...icon?.get_names?.() ?? [], last];
}

function look([kind, target]) {
    if (kind === 'app') {
        const app = lookUp(target);
        return app ? {
            name: app.get_name(), icons: icons(app.get_icon(), 'application-x-executable'), wm_class: app.get_startup_wm_class() ?? '',
            actions: app.list_actions().map(id => ({id, name: app.get_action_name(id)})),
        } : {gone: true};
    }
    if (target.startsWith('http'))
        return {name: target.replace(/^https?:\/\//, ''), icons: ['internet-web-browser', 'web-browser'], actions: []};
    const file = fileOf(target);
    let icon = null;
    try {
        icon = file.query_info('standard::icon', Gio.FileQueryInfoFlags.NONE, null).get_icon();
    } catch {}
    return {name: file.get_basename(), icons: icons(icon, 'text-x-generic'), actions: []};
}

function open(kind, target, action) {
    const context = new Gio.AppLaunchContext();
    if (kind === 'app') {
        const app = lookUp(target);
        if (!app)
            throw new Error('The app is not installed.');
        if (action)
            app.launch_action(action, context);
        else
            app.launch([], context);
    } else {
        Gio.AppInfo.launch_default_for_uri(target.startsWith('/') ? GLib.filename_to_uri(target, null) : target, context);
    }
}

const [what, ...rest] = System.programArgs;
if (what === 'look') {
    const input = new Gio.DataInputStream({base_stream: new GioUnix.InputStream({fd: 0, close_fd: false})});
    const [text] = input.read_upto('', 0, null);
    print(JSON.stringify(JSON.parse(text ?? '[]').map(look)));
} else if (what === 'open') {
    try {
        open(...rest);
    } catch (e) {
        printerr(e.message);
        System.exit(1);
    }
}
