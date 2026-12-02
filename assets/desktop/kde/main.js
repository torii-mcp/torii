// Torii prompt windows on KDE Plasma (KWin 6). Installed by `torii desktop install`.
//
// Wayland lets no client place its own window or keep it above the others, so
// the window manager does it for the windows whose app_id is Torii's. The rules
// are the ones Torii follows on Windows:
//
// - the window stays above the others;
// - it opens centred on its screen's work area;
// - when its own layout makes it taller or shorter, it keeps its vertical
//   centre, inside the work area;
// - folding it to its title bar, and unfolding it, keeps its top edge.
//
// Torii rewrites this file when its version changes; edits here do not last.

const APP_ID = "{{APP_ID}}";
// A frame this tall or shorter is a window folded to its title bar.
const FOLDED_MAX_HEIGHT = {{FOLDED_MAX_HEIGHT}};

function workArea(window) {
    return workspace.clientArea(KWin.MaximizeArea, window);
}

function track(window, fresh) {
    if (!window || window.resourceClass !== APP_ID) {
        return;
    }
    window.keepAbove = true;
    if (fresh) {
        const area = workArea(window);
        const frame = window.frameGeometry;
        window.frameGeometry = Qt.rect(
            Math.round(area.x + (area.width - frame.width) / 2),
            Math.round(area.y + (area.height - frame.height) / 2),
            frame.width,
            frame.height
        );
    }
    window.frameGeometryChanged.connect(function (old) {
        const now = window.frameGeometry;
        if (!old || old.height <= 0 || old.height === now.height) {
            return;
        }
        if (old.height <= FOLDED_MAX_HEIGHT || now.height <= FOLDED_MAX_HEIGHT) {
            return;
        }
        const area = workArea(window);
        const middle = old.y + old.height / 2;
        const top = Math.max(
            area.y,
            Math.min(Math.round(middle - now.height / 2), area.y + area.height - now.height)
        );
        if (top !== now.y) {
            window.frameGeometry = Qt.rect(now.x, top, now.width, now.height);
        }
    });
}

workspace.windowAdded.connect(function (window) {
    track(window, true);
});
workspace.windowList().forEach(function (window) {
    track(window, false);
});
