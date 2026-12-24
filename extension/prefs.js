import {ExtensionPreferences} from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';
import {Settings} from './settings.js';

export default class WindowShelfPreferences extends ExtensionPreferences {
    async fillPreferencesWindow(window) {
        window.set_default_size(720, 760);
        await new Settings().fill(window);
    }
}
