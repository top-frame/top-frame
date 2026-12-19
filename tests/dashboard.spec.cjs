const { test, expect } = require("@playwright/test");

test("system history renders byte memory, event scrubber and charts", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "System history" }).click();
  await expect(page.getByRole("slider", { name: "History time" })).toBeVisible();
  await expect(page.getByText("Memory", { exact: true }).last()).toBeVisible();
  await expect(page.getByText("45.0 GB")).toBeVisible();
  await expect(page.getByText("System power · 24 hours")).toBeVisible();
  await page.getByRole("combobox", { name: "Incident report format" }).selectOption("json");
  await page.getByRole("button", { name: "Export incident report" }).click();
  await expect(page.getByText("Incident report exported")).toBeVisible();
});

test("an app code writes a bridge locally", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  await page.getByRole("textbox", { name: "Plugin source" }).fill("kiosk");
  await page.getByRole("button", { name: "Install", exact: true }).click();
  // The bridge script is shown first; nothing is written until it is confirmed.
  await expect(page.getByText("Top Frame will write this script as kiosk.sh")).toBeVisible();
  await page.getByRole("button", { name: "Install", exact: true }).last().click();
  await expect(page.getByText("Kiosk installed disabled")).toBeVisible();
});

test("settings points at the developer guide", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  await expect(page.getByRole("button", { name: "App guide" })).toBeVisible();
});

test("a plugin can be pasted as JSON", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  const area = page.getByRole("textbox", { name: "Plugin JSON to paste" });
  await expect(area).toBeHidden();
  await page.getByRole("button", { name: "Paste plugin" }).click();
  await expect(area).toBeVisible();
  await area.fill('{"id":"kiosk","name":"Kiosk","entry":"kiosk.sh","script":"kiosk state"}');
  await page.getByRole("button", { name: "Install pasted plugin" }).click();
  await expect(page.getByText("Kiosk installed disabled")).toBeVisible();
});

test("removing a plugin requires an in-app confirmation", async ({ page }) => {
  await page.addInitScript(() => {
    window.prompt = () => { throw new Error("prompt is unavailable in WKWebView"); };
    window.confirm = () => { throw new Error("confirm is unavailable in WKWebView"); };
    window.alert = () => { throw new Error("alert is unavailable in WKWebView"); };
  });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  await page.getByRole("textbox", { name: "Plugin source" }).fill("kiosk");
  await page.getByRole("button", { name: "Install", exact: true }).click();
  // The mock ships two demo plugins, so scope every Remove click to the Kiosk card.
  const kiosk = page.locator(".plugin-card", { hasText: "Kiosk" });
  await expect(kiosk.getByRole("button", { name: "Remove", exact: true })).toBeVisible();
  await page.evaluate(() => {
    window.__pluginRemoves = 0;
    const invoke = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (name, args) => { if (args?.cmd === "plugin_remove") window.__pluginRemoves++; return invoke(name, args); };
  });
  await kiosk.getByRole("button", { name: "Remove", exact: true }).click();
  let dialog = page.getByRole("dialog", { name: "Remove plugin?" });
  await expect(dialog.getByText(/script, saved environment values and history/)).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  expect(await page.evaluate(() => window.__pluginRemoves)).toBe(0);
  await kiosk.getByRole("button", { name: "Remove", exact: true }).click();
  dialog = page.getByRole("dialog", { name: "Remove plugin?" });
  await dialog.getByRole("button", { name: "Remove", exact: true }).click();
  await expect(page.getByText("Kiosk removed")).toBeVisible();
  expect(await page.evaluate(() => window.__pluginRemoves)).toBe(1);
});

test("plugins stay off the dashboard until the switches are on", async ({ page }) => {
  await page.goto("/index.html#mock");
  await expect(page.locator('#p-ov [data-m="plugins"]')).toBeHidden();
  await page.getByRole("tab", { name: "Tools" }).click();
  await expect(page.locator("#p-tools").getByRole("heading", { name: "Plugins" })).toBeHidden();
});

test("the Overview switch shows a plugin card with Open and Guide", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("bw-ov-plugins", "1"));
  await page.goto("/index.html#mock");
  const card = page.locator('#p-ov [data-m="plugins"]');
  await expect(card).toBeVisible();
  await expect(card.getByText("Kiosk", { exact: true })).toBeVisible();
  await expect(card.getByRole("button", { name: "Open", exact: true })).toBeVisible();
  await expect(card.getByRole("button", { name: "Guide", exact: true }).first()).toBeVisible();
  await expect(card.getByRole("button", { name: "Manage plugins" })).toBeVisible();
});

test("the Tools switch shows plugin rows with Run now", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("bw-tools-plugins", "1"));
  await page.goto("/index.html#mock");
  await page.getByRole("tab", { name: "Tools" }).click();
  const sec = page.locator("#p-tools .tsec").filter({ has: page.getByRole("heading", { name: "Plugins" }) });
  await expect(sec).toBeVisible();
  await expect(sec.getByRole("button", { name: "Run now" }).first()).toBeVisible();
  await sec.getByRole("button", { name: "Run now" }).first().click();
  await expect(sec.getByText("Ran kiosk: ok")).toBeVisible();
});

test("network tools rank DNS and show configured TLS target", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  await page.getByRole("button", { name: "Benchmark DNS" }).click();
  await expect(page.getByText("Ranked 3 resolvers")).toBeVisible();
  await expect(page.getByText("Cloudflare · 1.1.1.1 · fastest", { exact: true })).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Configured HTTPS target" })).toHaveValue("https://1.1.1.1/");
  await page.getByRole("button", { name: "Show active connections" }).click();
  await expect(page.getByText(/Xcode · 9921 · TCP/)).toBeVisible();
});

test("process controls offer guarded signal and priority actions", async ({ page }) => {
  await page.goto("/index.html#mock-proc");
  await page.getByRole("button", { name: /More actions for/ }).first().click();
  await expect(page.locator("#p-proc").getByRole("button", { name: "Pause" }).first()).toBeVisible();
  await expect(page.getByRole("button", { name: "TERM" }).first()).toBeVisible();
  await expect(page.getByRole("button", { name: "KILL" }).first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Set priority" }).first()).toBeVisible();
});

test("theme gallery install selects installed theme", async ({ page }) => {
  await page.goto("/index.html?theme-test=1#mock-settings");
  await page.getByRole("button", { name: "Appearance" }).click();
  await page.getByRole("button", { name: "Browse themes" }).click();
  await page.getByRole("button", { name: "Install" }).first().click();
  await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme)).toBe("nord-light");
});

test("keyboard tabs remain reachable with large text and reduced motion", async ({ page }) => {
  await page.setViewportSize({ width: 440, height: 700 });
  await page.emulateMedia({ colorScheme: "dark", reducedMotion: "reduce", contrast: "more" });
  await page.addInitScript(() => localStorage.setItem("bw-textsize", "200"));
  await page.goto("/index.html#mock");
  await expect(page.locator("html")).toHaveClass(/large-text/);
  await expect(page.locator(".app")).toHaveCSS("animation-name", "none");
  const overview = page.getByRole("tab", { name: "Overview" });
  await overview.focus();
  await overview.press("ArrowRight");
  await expect(page.getByRole("tab", { name: "Network" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("button", { name: "Benchmark DNS" })).toBeVisible();
});

test("command palette finds a running menu bar app", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.keyboard.press("Meta+k");
  await page.getByRole("combobox", { name: "Search commands" }).fill("Xcode");
  await expect(page.getByRole("option", { name: /Xcode/ })).toBeVisible();
});

for (const value of ["{}", "[{}]", '[{"t":1,"d":null,"u":3}]', '"null"']) {
  test(`malformed speed history cannot break Tools: ${value}`, async ({ page }) => {
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript((v) => localStorage.setItem("bw-speed", v), value);
    await page.goto("/index.html#mock-net");
    await expect(page.getByRole("button", { name: "Run speed test" })).toBeVisible();
    await expect(page.getByText("Recent results")).toHaveCount(0);
    expect(errors).toEqual([]);
  });
}

test("network tools remember the port between opens", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  await expect(page.getByRole("spinbutton", { name: "Port", exact: true })).toHaveValue("443");
  await page.getByRole("spinbutton", { name: "Port", exact: true }).fill("22");
  await page.getByRole("spinbutton", { name: "Port", exact: true }).press("Tab");
  await page.reload();
  await expect(page.getByRole("spinbutton", { name: "Port", exact: true })).toHaveValue("22");
});

test("the menu bar app finder moves a highlight with the arrow keys", async ({ page }) => {
  await page.goto("/index.html#mock-tools");
  const find = page.getByPlaceholder("Find a menu bar app");
  await find.click();
  const rows = page.locator(".applist .approw");
  await find.press("ArrowDown");
  await find.press("ArrowDown");
  await expect(rows.nth(1)).toHaveClass(/\bhi\b/);
  await expect(page.locator(".applist .approw.hi")).toHaveCount(1);
  await find.press("ArrowUp");
  await expect(rows.nth(0)).toHaveClass(/\bhi\b/);
});

test("confirm dialogs: Return accepts a plain confirm and cancels a destructive one", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const plain = page.evaluate(() => window.TopFrameDialogs.confirm("Continue?", { title: "Continue?" }));
  await expect(page.getByRole("dialog", { name: "Continue?" })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(plain).resolves.toBe(true);
  const danger = page.evaluate(() => window.TopFrameDialogs.confirm("Delete it?", { title: "Delete it?", danger: true }));
  await expect(page.getByRole("dialog", { name: "Delete it?" })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(danger).resolves.toBe(null);
});

test("shortcut helper finds the actions that share a key combination", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const clashes = await page.evaluate(() => window.__hotkeyClashes([
    { id: "a", keys: "Cmd+KeyK" }, { id: "b", keys: "Cmd+KeyK" }, { id: "c", keys: "" }, { id: "d", keys: "" }, { id: "e", keys: "Alt+KeyP" },
  ]));
  expect(clashes).toEqual({ a: ["b"], b: ["a"] });
});

test("network tools start with a host and apply the fastest DNS preset", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  await expect(page.getByRole("textbox", { name: "Host", exact: true })).toHaveValue("example.com");
  await page.getByRole("button", { name: "Benchmark DNS" }).click();
  await page.getByRole("button", { name: "Use fastest" }).click();
  await expect(page.getByText("Fastest resolver selected")).toBeVisible();
});

test("flushing DNS reports success when the command answers null", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  await page.getByRole("button", { name: "Flush DNS cache" }).click();
  await expect(page.getByText("DNS cache flushed")).toBeVisible();
});

test("process actions sit behind More and priority rejects raising", async ({ page }) => {
  await page.goto("/index.html#mock-proc");
  const proc = page.locator("#p-proc");
  await expect(proc.getByRole("button", { name: "Pause" }).first()).toBeHidden();
  await proc.getByRole("button", { name: /More actions for/ }).first().click();
  await expect(proc.getByRole("button", { name: "Pause" }).first()).toBeVisible();
  const input = page.getByRole("spinbutton", { name: /Priority for/ }).first();
  await expect(input).toHaveAttribute("min", "0");
  await input.fill("-5");
  await page.getByRole("button", { name: "Set priority" }).first().click();
  await expect(page.getByText(/Enter a priority from 0 to 20/)).toBeVisible();
});

test("system history power card has an icon", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "System history" }).click();
  await expect(page.locator("#tf-icon-bolt")).toHaveCount(1);
});

test("quiet hours can end at midnight", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts" }).click();
  await expect(page.locator("select option", { hasText: "24:00 (midnight)" })).toHaveCount(1);
});

test("settings search does not build live sections per keystroke", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const find = page.getByRole("searchbox", { name: "Search settings" });
  await find.fill("ping");
  await expect(page.getByRole("heading", { name: "Search" })).toBeVisible();
  await find.fill("plugins");
  await expect(page.getByRole("button", { name: "Plugins ›" })).toBeVisible();
});

test("network history updates missed replies in a single reusable SVG path", async ({ page }) => {
  await page.route("**/mock.js", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: `${await response.text()}
      const invoke = window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke = async (name, args) => {
        const result = await invoke(name, args);
        if (args?.cmd === "dash") result.ping.targets[0].hist = window.testPingHistory || [null, 20, null];
        return result;
      };` });
  });
  await page.goto("/index.html#mock-net");
  const marks = page.locator("#p-net .spark path.marks").first();
  await expect(marks).toHaveAttribute("d", "M176.0 29V40M180.0 29V40");
  const original = await marks.elementHandle();
  await page.evaluate(() => { window.testPingHistory = [10, 20, 30]; return window.__reopen(); });
  await expect(marks).toHaveAttribute("d", "");
  expect(await original.evaluate((node) => node.isConnected)).toBe(true);
});

test("filtering processes reuses the most recent sample", async ({ page }) => {
  await page.goto("/index.html#mock-proc");
  const filter = page.getByRole("searchbox", { name: "Filter processes by name" });
  await expect(filter).toBeVisible();
  await page.evaluate(() => {
    window.__procCalls = 0;
    const invoke = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (name, args) => {
      if (args && args.cmd === "procs") window.__procCalls++;
      return invoke(name, args);
    };
  });
  await filter.fill("Xcode");
  await expect(page.locator("#proc-live").getByText("Xcode").first()).toBeVisible();
  await expect(page.locator("#proc-live").getByText("WindowServer")).toHaveCount(0);
  expect(await page.evaluate(() => window.__procCalls)).toBe(0);
});

test("slow process samples do not overlap", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.evaluate(() => {
    window.__procCalls = 0;
    const invoke = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (name, args) => {
      if (args && args.cmd === "procs") {
        window.__procCalls++;
        return new Promise((resolve) => setTimeout(() => resolve(invoke(name, args)), 3500));
      }
      return invoke(name, args);
    };
  });
  await page.getByRole("tab", { name: "Processes" }).click();
  await page.waitForTimeout(2600);
  expect(await page.evaluate(() => window.__procCalls)).toBe(1);
  await expect(page.getByRole("searchbox", { name: "Filter processes by name" })).toBeVisible();
});

test("simple view offers swap, thermal, disk I/O and VPN tiles", async ({ page }) => {
  await page.addInitScript(() => { localStorage.setItem("bw-view", "simple"); localStorage.setItem("bw-tiles", "swap,thermal,diskio,vpn"); });
  await page.goto("/index.html#mock");
  for (const label of ["Swap", "Thermal", "Disk I/O", "VPN"]) await expect(page.locator(".tile small", { hasText: label })).toBeVisible();
  await expect(page.locator(".tile", { hasText: "Thermal" })).toContainText("Fair");
});

test("DNS latency rows switch to a public resolver in one click", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  await page.getByRole("button", { name: "Use 1.1.1.1 as DNS" }).click();
  await expect(page.getByText("DNS: cloudflare")).toBeVisible();
});

test("hide icons keeps unsorted apps visible and hides only the picked ones", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const lanes = page.locator(".lanes .lane");
  await expect(lanes.nth(0).getByText("Tailscale")).toBeVisible(); // unsorted: Visible while "Keep other apps visible" is on
  await expect(lanes.nth(2).getByText("Spotify")).toBeVisible();
  await lanes.nth(0).locator(".achip", { hasText: "Tailscale" }).getByRole("button", { name: /^Move to / }).click();
  await expect(lanes.nth(1).getByText("Tailscale")).toBeVisible();
});

test("command palette announces the highlighted command with arrow keys", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.keyboard.press("Meta+k");
  const input = page.getByRole("combobox", { name: "Search commands" });
  await expect(input).toBeFocused();
  await expect(input).toHaveAttribute("aria-controls", "cmdk-list");
  await expect(input).toHaveAttribute("aria-activedescendant", "cmdk-o0");
  await expect(page.locator("#cmdk-o0")).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowDown");
  await expect(input).toHaveAttribute("aria-activedescendant", "cmdk-o1");
  await expect(page.locator("#cmdk-o1")).toHaveAttribute("aria-selected", "true");
  await expect(page.locator("#cmdk-o0")).toHaveAttribute("aria-selected", "false");
  await input.fill("zzqx");
  await expect(page.getByText("No matching command")).toBeVisible();
  await expect(input).not.toHaveAttribute("aria-activedescendant", /.+/);
});

test("command palette contains keyboard focus and restores its launcher", async ({ page }) => {
  await page.goto("/index.html#mock");
  const launcher = page.getByRole("button", { name: "Commands" });
  await launcher.click();
  const dialog = page.getByRole("dialog", { name: "Commands" });
  const input = page.getByRole("combobox", { name: "Search commands" });
  await expect(dialog).toHaveAttribute("aria-modal", "true");
  await expect(input).toBeFocused();
  await input.press("Tab");
  await expect(input).toBeFocused();
  await input.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(launcher).toBeFocused();
});

test("shortcut sheet contains keyboard focus and restores its opener", async ({ page }) => {
  await page.goto("/index.html#mock");
  const opener = page.getByRole("tab", { name: "Overview" });
  await opener.focus();
  await page.keyboard.press("?");
  const dialog = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(dialog).toHaveAttribute("aria-modal", "true");
  await expect(dialog).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(dialog).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(opener).toBeFocused();
});

test("shortcut buttons name the action and the current keys", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Shortcuts", exact: true }).click();
  await expect(page.getByRole("button", { name: /^Open the dashboard shortcut: ⌥⌘/ })).toBeVisible();
});

test("changing the unsorted policy redraws the hide layout immediately", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const lanes = page.locator(".group").filter({ has: page.getByText("Drag apps between the sections", { exact: false }) }).locator(".lane");
  const toggle = page.locator(".set", { has: page.getByText("Keep other apps visible", { exact: false }) }).locator("input");
  await expect(lanes.nth(0).getByText("Tailscale")).toBeVisible();
  await toggle.uncheck();
  await expect(lanes.nth(1).getByText("Tailscale")).toBeVisible();
  await toggle.check();
  await expect(lanes.nth(0).getByText("Tailscale")).toBeVisible();
});

test("folder and snapshot names use in-app dialogs without browser prompts", async ({ page }) => {
  await page.addInitScript(() => {
    window.prompt = () => { throw new Error("prompt is unavailable in WKWebView"); };
    window.confirm = () => { throw new Error("confirm is unavailable in WKWebView"); };
    window.alert = () => { throw new Error("alert is unavailable in WKWebView"); };
  });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "New folder" }).click();
  let dialog = page.getByRole("dialog", { name: "Folder name" });
  await dialog.getByRole("textbox", { name: "Folder name" }).fill("Work");
  await dialog.getByRole("button", { name: "Save" }).click();
  await page.getByRole("button", { name: "Rename" }).click();
  dialog = page.getByRole("dialog", { name: "Folder name" });
  await expect(dialog.getByRole("textbox", { name: "Folder name" })).toHaveValue("Work");
  await dialog.getByRole("textbox", { name: "Folder name" }).fill("Projects");
  await dialog.getByRole("button", { name: "Save" }).click();
  await page.getByRole("button", { name: "Save current layout" }).click();
  dialog = page.getByRole("dialog", { name: "Snapshot name" });
  await dialog.getByRole("textbox", { name: "Snapshot name" }).fill("Desk");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(page.locator(".pill > span").filter({ hasText: /^Desk$/ })).toBeVisible();

  const layout = page.locator(".group").filter({ has: page.getByText("Drag apps between the sections", { exact: false }) });
  await page.getByRole("searchbox", { name: "Find an app to add to Projects" }).fill("tailscale");
  await page.getByRole("searchbox", { name: "Find an app to add to Projects" }).press("Enter");
  await expect(layout.getByText("Tailscale")).toHaveCount(0);
  await page.getByRole("button", { name: "Remove Tailscale" }).click();
  await expect(layout.getByText("Tailscale")).toBeVisible();
});

test("destructive actions use in-app confirmations without browser dialogs", async ({ page }) => {
  page.setDefaultTimeout(5000);
  page.setDefaultNavigationTimeout(10000);
  await page.addInitScript(() => {
    window.prompt = () => { throw new Error("prompt is unavailable in WKWebView"); };
    window.confirm = () => { throw new Error("confirm is unavailable in WKWebView"); };
    window.alert = () => { throw new Error("alert is unavailable in WKWebView"); };
  });
  await page.goto("/index.html#mock-proc");
  await page.getByRole("button", { name: "More actions for Xcode" }).first().click();
  const killButton = page.getByRole("button", { name: "KILL", exact: true });
  await expect(killButton).toBeVisible();
  await killButton.click();
  let dialog = page.getByRole("dialog", { name: "Force-kill process?" });
  await expect(dialog.getByText(/Unsaved work may be lost/)).toBeVisible();
  await dialog.getByRole("button", { name: "Force-kill" }).click();
  await expect(page.locator("#toast")).toHaveText("Xcode: kill");

  await page.goto("/index.html?dialog-test=1#mock-settings");
  await page.getByRole("button", { name: "About" }).click();
  await page.getByRole("button", { name: "Reset to defaults" }).click();
  dialog = page.getByRole("dialog", { name: "Reset settings?" });
  await dialog.getByRole("button", { name: "Reset" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("settings writes are serialized and closing flushes a pending edit", async ({ page }) => {
  await page.route("**/mock.js", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: `${await response.text()}
      const invoke = window.__TAURI__.core.invoke;
      window.__writes = [];
      window.__TAURI__.core.invoke = async (name, args) => {
        if (args?.cmd === "settings_set") {
          const snapshot = structuredClone(args.args.settings);
          window.__writes.push(snapshot.hide);
          if (window.__writes.length === 1) await new Promise(r => setTimeout(r, 900));
        }
        return invoke(name, args);
      };` });
  });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const lanes = page.locator(".group").filter({ has: page.getByText("Drag apps between the sections", { exact: false }) }).locator(".lane");
  await lanes.nth(0).locator(".achip", { hasText: "Tailscale" }).getByRole("button", { name: /^Move to / }).click();
  await expect.poll(() => page.evaluate(() => window.__writes.length)).toBe(1);
  await lanes.nth(1).locator(".achip", { hasText: "Tailscale" }).getByRole("button", { name: /^Move to / }).click();
  await page.evaluate(() => window.__flushAndClose());
  const result = await page.evaluate(async () => ({ writes: window.__writes, settings: await window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" }) }));
  expect(result.writes).toHaveLength(2);
  expect(result.settings.hide.always_hidden).toContain("com.tailscale.ipn.macos");
  expect(result.settings.hide.hidden).not.toContain("com.tailscale.ipn.macos");
});

test("dashboard tabs bind to their panels and navigate by keyboard", async ({ page }) => {
  await page.setViewportSize({ width: 440, height: 700 });
  await page.emulateMedia({ colorScheme: "dark", reducedMotion: "reduce" });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/index.html#mock");

  const tablist = page.getByRole("tablist", { name: "Dashboard" });
  await expect(tablist).toBeVisible();
  const tabs = tablist.getByRole("tab");
  await expect(tabs).toHaveCount(4);

  const overview = tabs.nth(0);
  const network = tabs.nth(1);
  const processes = tabs.nth(2);
  const tools = tabs.nth(3);
  await expect(overview).toHaveAttribute("aria-selected", "true");
  await expect(overview).toHaveAttribute("aria-controls", "p-ov");
  await expect(overview).toHaveAttribute("tabindex", "0");
  await expect(network).toHaveAttribute("tabindex", "-1");
  await expect(processes).toHaveAttribute("tabindex", "-1");
  await expect(tools).toHaveAttribute("tabindex", "-1");
  await expect(page.locator("#p-ov")).toHaveAttribute("role", "tabpanel");
  await expect(page.locator("#p-ov")).toHaveAttribute("aria-labelledby", "tab-ov");
  await expect(page.locator("#p-net")).toBeHidden();
  await expect(page.locator("#p-proc")).toBeHidden();

  await overview.focus();
  await page.keyboard.press("ArrowRight");
  await expect(network).toHaveAttribute("aria-selected", "true");
  await expect(network).toHaveAttribute("tabindex", "0");
  await expect(overview).toHaveAttribute("tabindex", "-1");
  await expect(network).toBeFocused();
  await expect(page.locator("#p-net")).toBeVisible();
  await expect(page.locator("#p-ov")).toBeHidden();

  // A shortcut selects a tab without moving focus; the next arrow starts from the focused tab.
  await page.keyboard.press("Meta+3");
  await expect(processes).toHaveAttribute("aria-selected", "true");
  await expect(processes).toHaveAttribute("tabindex", "0");
  await expect(network).toHaveAttribute("tabindex", "-1");
  await expect(network).toBeFocused();
  await expect(page.locator("#p-proc")).toBeVisible();
  await expect(page.locator("#p-net")).toBeHidden();

  await page.keyboard.press("ArrowRight");
  await expect(processes).toBeFocused();
  await expect(page.locator("#p-proc")).toBeVisible();

  await page.keyboard.press("End");
  await expect(tools).toHaveAttribute("aria-selected", "true");
  await expect(tools).toBeFocused();
  await expect(page.locator("#p-tools")).toBeVisible();
  await expect(page.locator("#p-proc")).toBeHidden();

  await page.keyboard.press("Home");
  await expect(overview).toHaveAttribute("aria-selected", "true");
  await expect(overview).toBeFocused();
  await expect(page.locator("#p-ov")).toBeVisible();
  await expect(page.locator("#p-tools")).toBeHidden();

  // The roving tab stop skips the other tabs and lands in the active panel.
  await page.keyboard.press("Tab");
  await expect(overview).not.toBeFocused();
  expect(await page.evaluate(() => !!document.activeElement?.closest("#p-ov"))).toBe(true);
  expect(errors).toEqual([]);
});

test("the let-it-drain nudge has a setting and a line on the Battery page", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts" }).click();
  await expect(page.getByText("Suggest a stretch on battery after")).toBeVisible();
  await page.getByRole("button", { name: "Battery", exact: true }).first().click();
  await expect(page.getByText("At 95%+ on AC")).toBeVisible();
  await expect(page.getByText("3.5 days in a row · a stretch on battery helps the pack")).toBeVisible();
});

test("a battery calibration can be logged and has a reminder setting", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Battery", exact: true }).first().click();
  await expect(page.getByText("Not logged yet")).toBeVisible();
  // Keyboard, not a click: scrolled to the very bottom, WebKit shifts the page by a few pixels between
  // mousedown and mouseup, so a synthetic click there lands beside the button.
  await page.getByRole("button", { name: "I calibrated today" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Not logged yet")).toHaveCount(0);
  await expect(page.getByText(String(new Date().getFullYear()), { exact: false }).last()).toBeVisible();
  await page.getByRole("button", { name: "Alerts" }).click();
  await expect(page.getByText("Remind me to calibrate every")).toBeVisible();
});
