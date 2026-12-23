// Reports the active window to Hotkey Overlay over D-Bus: once at start and
// again on every change of the active window, its title, desktop file, output
// or geometry, and on maximizing, restoring or going full screen.
// Event-driven, no polling. The program writes this file with the placeholders
// filled in and loads it through org.kde.kwin.Scripting.loadScript.

const SERVICE = "@SERVICE@";
const PATH = "@PATH@";
const INTERFACE = "@INTERFACE@";

function message(window) {
    if (!window) {
        return "null";
    }
    const geometry = window.frameGeometry;
    return JSON.stringify({
        desktopFileName: window.desktopFileName || "",
        resourceClass: window.resourceClass || "",
        caption: window.caption || "",
        output: window.output ? window.output.name : "",
        x: geometry.x,
        y: geometry.y,
        width: geometry.width,
        height: geometry.height,
        // MaximizeMode 3 is MaximizeFull.
        maximized: window.maximizeMode === 3 || !!window.fullScreen,
    });
}

let lastSent = null;

function report() {
    const text = message(workspace.activeWindow);
    if (text === lastSent) {
        return;
    }
    lastSent = text;
    callDBus(SERVICE, PATH, INTERFACE, "ActiveWindowChanged", text);
}

function geometryChanged() {
    const window = workspace.activeWindow;
    // While the window is dragged, report once, when the move or resize ends.
    if (window && (window.move || window.resize)) {
        return;
    }
    report();
}

const REPORTING_SIGNALS = [
    "captionChanged",
    "desktopFileNameChanged",
    "outputChanged",
    "interactiveMoveResizeFinished",
    // Restoring changes the geometry before maximizeMode: report again after it.
    "maximizedChanged",
    "fullScreenChanged",
];

let watched = null;

function connectAll(window, connect) {
    for (const name of REPORTING_SIGNALS) {
        connect(window[name], report);
    }
    connect(window.frameGeometryChanged, geometryChanged);
}

function watch(window) {
    if (watched) {
        try {
            connectAll(watched, (signal, slot) => signal.disconnect(slot));
        } catch (error) {
            // The window is already gone, and its signals with it.
        }
    }
    watched = window;
    if (window) {
        connectAll(window, (signal, slot) => signal.connect(slot));
    }
}

workspace.windowActivated.connect((window) => {
    watch(window);
    report();
});
watch(workspace.activeWindow);
report();
