// Adapted from Patina Web Sync (MIT, see LICENSE). No content scripts or HTTP.
const api = globalThis.browser ?? chrome;
const exe = /Firefox\//.test(navigator.userAgent) ? "firefox.exe"
    : /Edg\//.test(navigator.userAgent) ? "msedge.exe" : "chrome.exe";
let port;
let generation = 0;
let enabled = false;

function site(tab) {
    if (!tab?.active || tab.incognito || tab.hidden || tab.discarded || !tab.url) return null;
    try {
        const { protocol, hostname } = new URL(tab.url);
        if (!["https:", "http:"].includes(protocol)) return null;
        if (!hostname.includes(".") || hostname.includes(":") || /^[0-9.]+$/.test(hostname)) return null;
        return hostname;
    } catch {
        return null;
    }
}

function connect() {
    const p = api.runtime.connectNative("com.jdysw.echo");
    p.onDisconnect.addListener(() => {
        void api.runtime.lastError;
        if (port === p) {
            port = undefined;
            enabled = false;
            ++generation;
        }
    });
    p.onMessage.addListener(reply => {
        if (port !== p) return;
        const start = !enabled && reply.ok;
        enabled = !!reply.ok;
        if (start) refresh();
    });
    return p;
}

async function refresh() {
    const seq = ++generation;
    let domain = null;
    if (enabled) {
        try {
            const win = await api.windows.getLastFocused();
            if (win?.focused && !win.incognito && win.type === "normal") {
                const [tab] = await api.tabs.query({active:true, windowId:win.id});
                domain = site(tab);
            }
        } catch { /* No normal window. Close any previous site. */ }
    }
    if (seq !== generation) return;
    try {
        port ??= connect();
        port.postMessage({browser:exe, domain:enabled ? domain : null});
    } catch {
        port?.disconnect();
        port = undefined;
        enabled = false;
    }
}

api.tabs.onActivated.addListener(refresh);
api.tabs.onUpdated.addListener((id, change, tab) => {
    if (tab.active && ("url" in change || "status" in change)) refresh();
});
api.tabs.onRemoved.addListener(refresh);
let focusRetry;
api.windows.onFocusChanged.addListener(id => {
    refresh();
    // Windows may deliver the foreground hook after the browser's focus event.
    clearTimeout(focusRetry);
    if (id >= 0) focusRetry = setTimeout(refresh, 450);
});
api.windows.onRemoved.addListener(refresh);
api.runtime.onStartup.addListener(refresh);
api.alarms.onAlarm.addListener(() => { if (!port) refresh(); });
api.alarms.create("reconnect", {periodInMinutes:1});
setInterval(refresh, 15000);
refresh();
