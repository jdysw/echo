// node --test scripts/test-web.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import vm from "node:vm";

const read = path => readFileSync(new URL("../extensions/echo-web/" + path, import.meta.url), "utf8");

test("native host lists exactly the packaged extension IDs", () => {
    const { key } = JSON.parse(read("chromium/manifest.json"));
    const id = createHash("sha256").update(Buffer.from(key, "base64")).digest("hex")
        .slice(0, 32).replace(/./g, x => String.fromCharCode(97 + parseInt(x, 16)));
    assert.deepEqual(JSON.parse(read("chromium.json")).allowed_origins, ["chrome-extension://" + id + "/"]);
    assert.deepEqual(JSON.parse(read("firefox.json")).allowed_extensions,
        [JSON.parse(read("firefox/manifest.json")).browser_specific_settings.gecko.id]);
});

for (const [ua, browser] of [["Edg/120", "msedge.exe"], ["Firefox/141","firefox.exe"], ["Chrome/122","chrome.exe"]]) {
    test(browser + " sends only active public domains after consent", async () => {
        const messages = [];
        const event = () => ({ addListener(fn) { this.emit = fn; } });
        const port = { onMessage:event(), onDisconnect:event(), postMessage(m) { messages.push(JSON.stringify(m)); } };
        let current;
        const api = {
            runtime:{ connectNative:() => port, onStartup:event() },
            tabs:{ onActivated:event(), onRemoved:event(), onUpdated:event(),
                query:async filter => {
                    assert.equal(filter.active,true);
                    assert.equal(filter.windowId,123);
                    return current.tabs;
                }
            },
            windows:{ getLastFocused:async () => current, onFocusChanged:event(), onRemoved:event() },
            alarms:{ onAlarm:event(), create() {} }
        };
        const tab = {active:true, url:"https://user:pw@docs.example.org:8443/private?q=token#frag", title:"private"};
        const win = {id:123,type:"normal",focused:true,tabs:[tab]};
        current = win;
        vm.runInNewContext(read("chromium/background.js"), { chrome:api, navigator:{userAgent:ua}, URL, setInterval(){}, clearTimeout, setTimeout });
        const expect = domain => assert.equal(messages.at(-1), JSON.stringify({browser,domain}));
        expect(null);
        port.onMessage.emit({ok:true});
        await new Promise(resolve => setImmediate(resolve));
        expect("docs.example.org");
        for (const blocked of [{incognito:true},{hidden:true},{active:false},{url:"file:///C:/test"},{url:"chrome://history"},{url:"https://127.0.0.1"}]) {
            current = {...win,tabs:[{...tab,...blocked}]};
            await api.tabs.onActivated.emit();
            expect(null);
        }
        current = win;
        const old = api.tabs.onActivated.emit();
        current = {...win,focused:false};
        api.windows.onFocusChanged.emit(-1);
        const before = messages.length;
        await old;
        await new Promise(resolve => setImmediate(resolve));
        assert.equal(messages.length,before+1);
        expect(null);
        current = win;
        port.onMessage.emit({ok:false});
        await api.tabs.onActivated.emit();
        expect(null);
    });
}
