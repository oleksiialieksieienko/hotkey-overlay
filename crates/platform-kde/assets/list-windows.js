// Reports the open windows to `hotkey-overlay apps` over D-Bus, once. The
// command writes this file with the placeholders filled in, loads it through
// org.kde.kwin.Scripting.loadScript and unloads it after the reply.

const SERVICE = "@SERVICE@";
const PATH = "@PATH@";
const INTERFACE = "@INTERFACE@";
// Titles are private: without `--titles` they do not leave KWin.
const TITLES = @TITLES@;

const windows = workspace.windowList()
    .filter((window) => window.normalWindow)
    .map((window) => {
        const message = {
            desktopFileName: window.desktopFileName || "",
            resourceClass: window.resourceClass || "",
        };
        if (TITLES) {
            message.caption = window.caption || "";
        }
        return message;
    });
callDBus(SERVICE, PATH, INTERFACE, "WindowsListed", JSON.stringify(windows));
