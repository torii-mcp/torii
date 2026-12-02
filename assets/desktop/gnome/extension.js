// Torii prompt windows on GNOME Shell. Installed by `torii desktop install`.
//
// Wayland lets no client place its own window or keep it above the others, so
// the window manager does it for the windows whose app_id is Torii's. The rules
// are the ones Torii follows on Windows:
//
// - the window stays above the others;
// - it opens centred on its monitor's work area;
// - when its own layout makes it taller or shorter, it keeps its vertical
//   centre, inside the work area;
// - folding it to its title bar, and unfolding it, keeps its top edge.
//
// Torii rewrites this file when its version changes; edits here do not last.

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const APP_ID = '{{APP_ID}}';
// A frame this tall or shorter is a window folded to its title bar.
const FOLDED_MAX_HEIGHT = {{FOLDED_MAX_HEIGHT}};

export default class ToriiPromptExtension extends Extension {
    enable() {
        this._tracked = new Map();
        this._created = global.display.connect('window-created', (_display, window) =>
            this._watch(window, true));
        for (const actor of global.get_window_actors())
            this._watch(actor.meta_window, false);
    }

    disable() {
        global.display.disconnect(this._created);
        for (const [window, ids] of this._tracked)
            ids.forEach(id => window.disconnect(id));
        this._tracked = null;
    }

    // The app_id can arrive after the window: wait for it once.
    _watch(window, fresh) {
        if (!window || this._tracked.has(window))
            return;
        if (window.get_wm_class() === null) {
            const id = window.connect('notify::wm-class', () => {
                window.disconnect(id);
                this._watch(window, fresh);
            });
            return;
        }
        if (window.get_wm_class() === APP_ID)
            this._track(window, fresh);
    }

    _track(window, fresh) {
        window.make_above();
        let last = window.get_frame_rect();
        let centred = !fresh;
        const centre = () => {
            centred = true;
            const frame = window.get_frame_rect();
            const area = window.get_work_area_current_monitor();
            window.move_frame(true,
                Math.round(area.x + (area.width - frame.width) / 2),
                Math.round(area.y + (area.height - frame.height) / 2));
            last = window.get_frame_rect();
        };
        const ids = [
            window.connect('shown', () => {
                if (!centred)
                    centre();
            }),
            window.connect('position-changed', () => {
                last = window.get_frame_rect();
            }),
            window.connect('size-changed', () => {
                const now = window.get_frame_rect();
                const resized = last.height > 0 && now.height !== last.height;
                const folding = last.height <= FOLDED_MAX_HEIGHT ||
                    now.height <= FOLDED_MAX_HEIGHT;
                if (resized && !folding) {
                    const area = window.get_work_area_current_monitor();
                    const middle = last.y + last.height / 2;
                    const top = Math.max(area.y,
                        Math.min(Math.round(middle - now.height / 2),
                            area.y + area.height - now.height));
                    if (top !== now.y)
                        window.move_frame(true, now.x, top);
                }
                last = window.get_frame_rect();
            }),
            window.connect('unmanaged', () => {
                ids.forEach(id => window.disconnect(id));
                this._tracked?.delete(window);
            }),
        ];
        this._tracked.set(window, ids);
    }
}
