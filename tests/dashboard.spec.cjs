const { test, expect } = require("@playwright/test");

test("system history renders byte memory, event scrubber and charts", async ({ page }) => {
  // The clock stands still: ten minutes before a full hour, the hour of the oldest bar changed between drawing and checking.
  await page.clock.setFixedTime(new Date(2026, 11, 25, 18, 49, 59));
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "System history" }).click();
  await expect(page.getByRole("slider", { name: "History time" })).toBeVisible();
  await expect(page.getByText("Memory", { exact: true }).last()).toBeVisible();
  await expect(page.getByText("45.0 GB")).toBeVisible();
  await expect(page.getByText("System power · 24 hours")).toBeVisible();
  // The power chart spans the whole day in at most 120 bars, each with its time.
  const bars = page.locator(".card", { hasText: "System power · 24 hours" }).last().locator(".history-mark");
  await expect(bars).toHaveCount(120);
  const oldest = await page.evaluate(() => new Date(Date.now() - 143 * 600e3).toLocaleTimeString([], { hour: "numeric" }).match(/\d+/)[0]);
  await expect(bars.first()).toHaveAttribute("title", new RegExp(`^0?${oldest}:.* W$`));
  await page.getByRole("combobox", { name: "Incident report format" }).selectOption("json");
  await page.getByRole("button", { name: "Export incident report" }).click();
  await expect(page.getByText("Incident report exported")).toBeVisible();
});

test("an app code writes a bridge locally", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  await page.getByText("Add a plugin another way").click(); // folded until opened
  await page.getByRole("textbox", { name: "Plugin source" }).fill("kiosk");
  await page.getByRole("button", { name: "Install", exact: true }).click();
  // The bridge script is shown first; nothing is written until it is confirmed.
  await expect(page.getByText("Top Frame will write this script as kiosk.sh")).toBeVisible();
  await page.getByRole("button", { name: "Install", exact: true }).last().click();
  await expect(page.getByText("Kiosk installed, switched off")).toBeVisible();
});

test("settings points at the developer guide", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  await page.getByText("Add a plugin another way").click(); // folded until opened
  await expect(page.getByRole("button", { name: "App guide" })).toBeVisible();
});

test("the plugin store lists bundled plugins with quality and RAM", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  await expect(page.locator(".store-card")).toHaveCount(3);
  await expect(page.getByText(/★★★★★ quality/).first()).toBeVisible();
  await expect(page.getByText("+0 MB RAM").first()).toBeVisible();
  await expect(page.locator(".store-card .chip-verified")).toHaveCount(3);
  await expect(page.getByText(/verified by Top Frame/).first()).toBeVisible();
  // Category chips filter the grid.
  await page.getByRole("button", { name: /^AI 1$/ }).click();
  await expect(page.locator(".store-card:visible")).toHaveCount(1);
  await expect(page.getByText("1 plugin", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: /^All 3$/ }).click();
  await page.getByRole("searchbox", { name: "Search the plugin gallery" }).fill("humanizer");
  await expect(page.locator(".store-card:visible")).toHaveCount(1);
  await page.getByRole("searchbox", { name: "Search the plugin gallery" }).fill("");
  await expect(page.locator(".store-card:visible")).toHaveCount(3);
});

test("clicking a store card opens a detail page with preview and README", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  await page.locator(".store-card", { hasText: "Humanizer" }).click();
  await expect(page.locator(".store-detail")).toBeVisible();
  await expect(page.locator(".store-list")).toBeHidden();
  await expect(page.locator(".store-dname")).toHaveText("Humanizer");
  await expect(page.getByRole("img", { name: /Humanizer preview/ })).toBeVisible();
  await expect(page.getByText(/adds 0 MB to Top Frame; a run is a short process peaking at ~4 MB, then it exits \(every 30 s\)/)).toBeVisible();
  await expect(page.getByText(/built in · license GPL-3.0-or-later/)).toBeVisible();
  await expect(page.getByText(/✓ Verified by Top Frame/)).toBeVisible();
  await expect(page.locator(".store-readme h3").first()).toHaveText("Humanizer");
  await expect(page.locator(".store-readme pre code")).toContainText("Humanizer: on");
  await expect(page.locator(".store-readme strong", { hasText: "Notes" })).toHaveCount(0);
  // Back returns to the grid, with the filters still intact.
  await page.getByRole("button", { name: "Back to the plugin store" }).click();
  await expect(page.locator(".store-list")).toBeVisible();
  await expect(page.locator(".store-detail")).toBeHidden();
  await expect(page.locator(".store-card")).toHaveCount(3);
  // Installing from the detail page copies the plugin and says it is off until switched on.
  await page.locator(".store-card", { hasText: "Humanizer" }).getByRole("button", { name: "Install plugin: Humanizer" }).click();
  await expect(page.getByText("Humanizer installed, switched off")).toBeVisible();
});

test("weather location refuses values the tray would silently clear", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Menu bar" }).click();
  await page.getByRole("button", { name: "Weather & Time Machine" }).click();
  const loc = page.getByRole("textbox", { name: "Weather location" });
  for (const bad of ["New York!", "Berlin/Mitte", "Rome (IT)", "Oslo; Bergen"]) {
    await loc.fill(bad);
    await loc.blur();
    // The bad text is refused and the last good value (the mock's "Berlin") is put back.
    await expect(loc).toHaveValue("Berlin");
  }
  await expect(page.getByText(/Use a city name/)).toBeVisible();
  await loc.fill("Vienna");
  await loc.blur();
  await expect(loc).toHaveValue("Vienna");
  await expect(page.getByText(/Use a city name/)).toHaveCount(0);
  await expect
    .poll(() => page.evaluate(() => window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" }).then((s) => s.weather.location)))
    .toBe("Vienna");
});

test("a store plugin can be removed from its detail page with in-app confirmation", async ({ page }) => {
  await page.addInitScript(() => {
    window.prompt = () => { throw new Error("prompt is unavailable in WKWebView"); };
    window.confirm = () => { throw new Error("confirm is unavailable in WKWebView"); };
  });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  await page.locator(".store-card", { hasText: "Humanizer" }).click();
  const side = page.locator(".store-dside");
  await expect(side.getByRole("button", { name: "Install plugin: Humanizer" })).toBeVisible();
  await side.getByRole("button", { name: "Install plugin: Humanizer" }).click();
  await expect(side.getByRole("button", { name: "Remove plugin" })).toBeVisible();
  await side.getByRole("button", { name: "Remove plugin" }).click();
  const dialog = page.getByRole("dialog", { name: "Remove plugin?" });
  await expect(dialog.getByText(/script, saved environment values and history/)).toBeVisible();
  await dialog.getByRole("button", { name: "Remove", exact: true }).click();
  await expect(page.getByText("Humanizer removed")).toBeVisible();
  await expect(side.getByRole("button", { name: "Install plugin: Humanizer" })).toBeVisible();
});

test("Settings › Plugins lists your plugins first, in plain words", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  const mine = page.getByRole("heading", { name: "Your plugins" }), store = page.getByRole("heading", { name: "Plugin store" });
  await expect(page.locator(".plugin-card").first()).toBeVisible();
  expect((await mine.boundingBox()).y).toBeLessThan((await store.boundingBox()).y);
  await expect(page.locator(".plugin-card", { hasText: "Kiosk" })).toContainText("In the menu bar · runs every 1 min · no network access");
  await expect(page.getByRole("textbox", { name: "Plugin source" })).toBeHidden();
});

test("a shortcut offers Default only once it is changed", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Shortcuts" }).click();
  const row = page.locator(".set", { hasText: "Open the dashboard" }).first(), key = row.locator(".keyrec"), reset = row.getByRole("button", { name: "Default" });
  await expect(key).toBeVisible();
  await expect(reset).toBeHidden();
  const before = await key.textContent();
  await key.click(); await page.keyboard.press("Alt+Meta+KeyJ");
  await expect(key).not.toHaveText(before);
  await reset.click();
  await expect(key).toHaveText(before);
  await expect(reset).toBeHidden();
});

test("Settings › General says what each energy profile does and marks the one in use", async ({ page }) => {
  await answers(page, () => {
    let active = null;
    const st = () => ({ active, available: ["performance", "silent", "battery"], applied: active ? [1, 2] : [] });
    window.__own = { profiles: st, profile_set: (a) => { active = a.name; return { status: st(), outcome: { profile: a.name, failed: [] } }; } };
  });
  await page.goto("/index.html#mock-settings");
  const silent = page.getByRole("button", { name: "Silent", exact: true });
  await expect(page.getByText("Silent: Low Power Mode on and notifications muted.")).toBeVisible();
  await silent.click();
  await expect(silent).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByText("Silent is on: Low Power Mode on and notifications muted. Restore puts those 2 settings back.")).toBeVisible();
});

test("a plugin can be pasted as JSON", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  await page.getByText("Add a plugin another way").click(); // folded until opened
  const area = page.getByRole("textbox", { name: "Plugin JSON to paste" });
  await expect(area).toBeHidden();
  await page.getByRole("button", { name: "Paste plugin" }).click();
  await expect(area).toBeVisible();
  await area.fill('{"id":"kiosk","name":"Kiosk","entry":"kiosk.sh","script":"kiosk state"}');
  await page.getByRole("button", { name: "Install pasted plugin" }).click();
  await expect(page.getByText("Kiosk installed, switched off")).toBeVisible();
});

test("removing a plugin requires an in-app confirmation", async ({ page }) => {
  await page.addInitScript(() => {
    window.prompt = () => { throw new Error("prompt is unavailable in WKWebView"); };
    window.confirm = () => { throw new Error("confirm is unavailable in WKWebView"); };
    window.alert = () => { throw new Error("alert is unavailable in WKWebView"); };
  });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  await page.getByText("Add a plugin another way").click(); // folded until opened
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

for (const width of [440, 1000]) test(`the Tools tab jumps to its parts from a row that stays at the top, ${width} px wide`, async ({ page }) => {
  await page.setViewportSize({ width, height: 700 });
  await page.goto("/index.html#mock-tools");
  const row = page.getByRole("navigation", { name: "Parts of the Tools tab" }), heading = page.getByRole("heading", { name: "Notes & clipboard" });
  await expect(row.getByRole("button", { name: "Plugins" })).toBeHidden(); // its part is off
  await row.getByRole("button", { name: "Notes" }).click();
  await expect(heading).toBeFocused();
  await expect(page.getByRole("textbox", { name: /scratchpad/i })).toBeInViewport();
  // The row is flush with the top of the tab, nothing shows above it, and the heading is not under it.
  const [pane, nav, h] = await Promise.all([page.locator("#p-tools"), row, heading].map((l) => l.boundingBox()));
  expect(Math.abs(nav.y - pane.y)).toBeLessThan(1);
  expect(h.y).toBeGreaterThanOrEqual(nav.y + nav.height - 1);
});

test("the Tools tab leaves out agents until one has run, and says what a mode does", async ({ page }) => {
  await answers(page, () => { window.__own = { agent_sessions: () => ({ active: [], recent: [] }), mcp_audit: () => [] }; });
  await page.goto("/index.html#mock-tools");
  await expect(page.getByRole("heading", { name: "Focus", exact: true })).toBeVisible();
  await expect(page.getByRole("heading", { name: "AI agents" })).toBeHidden();
  await expect(page.getByRole("navigation", { name: "Parts of the Tools tab" }).getByRole("button", { name: "Agents" })).toBeHidden();
  await page.getByRole("combobox", { name: "Runtime mode" }).selectOption("battery-saver");
  await expect(page.getByText("Measures as little as possible and pauses keep awake.")).toBeVisible();
});

test("the Settings switch for plugins on the Overview turns the card on", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins" }).click();
  const sw = page.getByRole("checkbox", { name: "Plugins on the Overview" });
  await expect(sw).not.toBeChecked();
  await sw.check();
  await expect(sw).toBeChecked();
  // The switch is a setting (saved through settings_set), so a dashboard opened later reads it.
  expect(await page.evaluate(() => localStorage.getItem("bw-ov-plugins"))).toBe("1");
  await page.goto("/index.html#mock");
  await page.reload(); // only the hash changed: load the dashboard view fresh
  await expect(page.locator('#p-ov [data-m="plugins"]')).toBeVisible();
});

test("the phone hotspot card shows the data, speed, time, signal and Mac drain", async ({ page }) => {
  await page.goto("/index.html#mock");
  const card = page.locator('#p-ov [data-m="hotspot"]');
  await expect(card).toBeVisible();
  await expect(card.getByRole("heading", { name: "Phone hotspot" })).toBeVisible();
  await expect(card.getByText("Phone hotspot via en0 · 172.20.10.2")).toBeVisible();
  await expect(card.getByText("Data used")).toBeVisible();
  await expect(card.getByText("↓ 1.0 GB · ↑ 240 MB")).toBeVisible();
  await expect(card.getByText("↓ 2.2M/s · ↑ 80K/s")).toBeVisible();
  await expect(card.getByText(/1h 2m/)).toBeVisible();
  await expect(card.getByText("-63 dBm · 288 Mbit/s · ch 44 (5 GHz)")).toBeVisible();
  await expect(card.getByText("6.4 W average · 83%")).toBeVisible();
});

test("the Overview plugin card shows a dashboard plugin's output rows", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("bw-ov-plugins", "1"));
  await page.goto("/index.html#mock");
  const card = page.locator('#p-ov [data-m="plugins"]');
  await expect(card).toBeVisible();
  const out = card.locator(".plugin-output");
  await expect(out).toHaveCount(1);
  await expect(out.getByText("Draft · 41 words shorter")).toBeVisible();
  await expect(out.getByText("Tone · friendly, plain")).toBeVisible();
  await expect(out.getByText("Refreshed 12 s ago")).toBeVisible();
});

test("clipboard search pins and copies the entry it shows, not the store index", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.getByRole("tab", { name: "Tools" }).click();
  const clip = page.locator("#p-tools .card").filter({ has: page.locator(".ct", { hasText: "Clipboard history" }) });
  await clip.getByRole("checkbox", { name: "Keep clipboard history" }).check();
  await expect(clip.getByRole("button", { name: "Unpin" })).toHaveCount(1);
  await clip.getByRole("searchbox", { name: "Search the clipboard history" }).fill("ssh");
  await expect(clip.getByText("https://example.com/some/long/link")).toHaveCount(0);
  await expect(clip.getByText("ssh deploy@example.com")).toBeVisible();
  // The only row shown is the ssh entry (index 1 in the full list); Unpin must clear its pin.
  await clip.getByRole("button", { name: "Unpin" }).click();
  await expect(clip.getByRole("button", { name: "Unpin" })).toHaveCount(0);
  await clip.getByRole("button", { name: "Copy" }).click();
  await expect(clip.locator(".li").first()).toContainText("ssh deploy@example.com");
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

test("traceroute polls serially and keeps the final hops", async ({ page }) => {
  await answers(page, () => {
    window.__trace = { active: 0, max: 0 };
    window.__own = {
      traceroute_hops: async () => {
        const s = window.__trace; s.active++; s.max = Math.max(s.max, s.active);
        await new Promise((r) => setTimeout(r, 700)); s.active--;
        return [{ n: 1, ip: "interim", ms: 1 }];
      },
      traceroute: async () => { await new Promise((r) => setTimeout(r, 1300)); return [{ n: 1, ip: "final", ms: 2 }]; },
      traceroute_cancel: async () => null,
    };
  });
  await page.goto("/index.html#mock-net");
  const card = page.locator(".card", { hasText: "Traceroute" }).last();
  await card.getByRole("button", { name: "Trace", exact: true }).click();
  await page.waitForTimeout(2300);
  expect(await page.evaluate(() => window.__trace.max)).toBe(1);
  await expect(card.locator(".list")).toContainText("final");
  await expect(card.locator(".list")).not.toContainText("interim");
});

test("process controls offer guarded signal and priority actions", async ({ page }) => {
  await page.goto("/index.html#mock-proc");
  await page.getByRole("button", { name: /More actions for/ }).first().click();
  await expect(page.locator("#p-proc").getByRole("button", { name: "Pause" }).first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Terminate" }).first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Force quit" }).first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Set priority" }).first()).toBeVisible();
});

test("theme gallery install selects installed theme", async ({ page }) => {
  await page.goto("/index.html?theme-test=1#mock-settings");
  await page.getByRole("button", { name: "Appearance" }).click();
  await page.getByRole("button", { name: "Theme gallery", exact: true }).click(); // folded until opened
  await page.getByRole("button", { name: "Browse themes" }).click();
  await page.getByRole("button", { name: "Install" }).first().click();
  await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme)).toBe("nord-light");
});

test("Appearance keeps 15 themes in the grid and puts the rest under More themes", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Appearance" }).click();
  const grid = page.locator(".themes:not(.themes-more) .theme-card");
  await expect(grid).toHaveCount(15);
  await expect(page.getByRole("button", { name: /Bubbly/ })).toHaveCount(0);
  await page.getByRole("button", { name: "More themes (25)" }).click();
  const dlg = page.locator(".theme-dlg");
  await expect(dlg).toBeVisible();
  await expect(dlg.locator(".theme-card")).toHaveCount(25);
  // System is in the grid, not the sheet, and it is the one marked as in use.
  await expect(grid.first()).toHaveClass(/on/);
  await expect(dlg.locator(".theme-card.on")).toHaveCount(0);
  // The sheet closes with Escape, its Close button, and clicking the backdrop.
  await page.keyboard.press("Escape");
  await expect(dlg).toBeHidden();
  await expect(page.getByRole("button", { name: "More themes (25)" })).toBeFocused();
  await page.getByRole("button", { name: "More themes (25)" }).click();
  await page.getByRole("button", { name: "Close more themes" }).click();
  await expect(dlg).toBeHidden();
  await page.getByRole("button", { name: "More themes (25)" }).click();
  await dlg.click({ position: { x: 4, y: 4 } });
  await expect(dlg).toBeHidden();
});

for (const sheet of [false, true]) test(`choosing a theme keeps keyboard focus in the ${sheet ? "More themes sheet" : "Appearance grid"}`, async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Appearance" }).click();
  if (sheet) await page.getByRole("button", { name: /More themes/ }).click();
  const cards = page.locator(sheet ? ".themes-more .theme-card" : ".themes:not(.themes-more) .theme-card");
  const card = cards.nth(2);
  await card.focus();
  await page.keyboard.press("Enter");
  await expect(card).toHaveAttribute("aria-pressed", "true");
  await expect(card).toBeFocused();
  if (sheet) {
    await page.keyboard.press("Tab");
    await expect(cards.nth(3)).toBeFocused();
  }
});

test("new themes and the snow switch apply from Appearance", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Appearance" }).click();
  // Bubbly is not one of the fifteen in the grid: it is in the More themes sheet.
  await page.getByRole("button", { name: "More themes (25)" }).click();
  const more = page.locator(".themes-more");
  await more.getByRole("button", { name: /Bubbly/ }).click();
  await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme)).toBe("bubbly");
  await page.keyboard.press("Escape");
  await expect(page.locator(".theme-dlg")).toBeHidden();
  // The theme in use is always in the grid, so the selection stays visible; Aurora is not.
  await expect(page.getByRole("button", { name: /Bubbly/ })).toHaveCount(1);
  await expect(page.getByRole("button", { name: /Aurora/ })).toHaveCount(0);
  await page.getByRole("button", { name: "Snow and lights", exact: true }).click(); // folded until opened
  await page.getByRole("checkbox", { name: "Snow" }).check();
  await expect.poll(() => page.locator(".snow i").count()).toBeGreaterThan(10);
  await expect.poll(() => page.evaluate(() => localStorage.getItem("bw-snow"))).toBe("on");
});

test("winter themes and Festive mode work from Appearance and the command palette", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Appearance" }).click();
  await page.getByRole("button", { name: "More themes (25)" }).click();
  const more = page.locator(".themes-more");
  await more.getByRole("button", { name: /Gingerbread/ }).click();
  await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme)).toBe("gingerbread");
  await more.getByRole("button", { name: /Frosted/ }).click();
  await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme)).toBe("frosted");
  await page.keyboard.press("Escape");
  // Festive mode turns snow and the Christmas lights on together, and off together.
  await page.goto("/index.html?festive=1#mock");
  await page.keyboard.press("Meta+k");
  const input = page.getByRole("combobox", { name: "Search commands" });
  await input.fill("festive");
  await input.press("Enter");
  await expect.poll(() => page.evaluate(() => [localStorage.getItem("bw-snow"), localStorage.getItem("bw-lights")])).toEqual(["on", "on"]);
  await expect.poll(() => page.locator(".snow i").count()).toBeGreaterThan(10);
  await expect.poll(() => page.locator(".lights i").count()).toBeGreaterThan(5);
  await page.keyboard.press("Meta+k");
  await page.getByRole("combobox", { name: "Search commands" }).fill("festive");
  await page.keyboard.press("Enter");
  await expect.poll(() => page.evaluate(() => [localStorage.getItem("bw-snow"), localStorage.getItem("bw-lights")])).toEqual(["", ""]);
  await expect.poll(() => page.locator(".snow i").count()).toBe(0);
});

test("resetting Appearance turns Snow off too", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Appearance" }).click();
  await page.getByRole("button", { name: "Snow and lights", exact: true }).click(); // folded until opened
  await page.getByRole("checkbox", { name: "Snow" }).check();
  await expect.poll(() => page.evaluate(() => localStorage.getItem("bw-snow"))).toBe("on");
  await expect.poll(() => page.locator(".snow i").count()).toBeGreaterThan(10);
  await page.getByRole("button", { name: "Reset section" }).click();
  await expect.poll(() => page.evaluate(() => localStorage.getItem("bw-snow") || "")).toBe("");
  await expect.poll(() => page.locator(".snow i").count()).toBe(0);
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

// What the shown page draws past the left or right edge of its box (a card, a settings group, a tile …) or of the window.
// Text is looked at on its own: it can run out of an element that fits. What something in between scrolls or shortens with "…" is fine.
const sticksOut = (page, root = ".pane.on, .content") => page.evaluate((PAGE) => {
  const BOX = ".card, .group, .tile, .banner, .ov-custom, .store-card, .optcard, .theme-card", out = new Set(); let looked = 0;
  const walk = document.createTreeWalker(document.querySelector(PAGE), NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) {
    const n = walk.currentNode, up = n.parentElement, isText = n.nodeType === Node.TEXT_NODE, el = isText ? up : n;
    if (isText ? !n.data.trim() || up.matches("option, textarea") : n.ownerSVGElement) continue; // an <svg> keeps its drawing inside
    const range = document.createRange(); range.selectNodeContents(n);
    const drawn = [...(isText ? range : n).getClientRects()].filter((r) => r.width);
    if (!drawn.length || getComputedStyle(el).visibility === "hidden") continue;
    looked++;
    for (const box of [up.closest(BOX), up.closest(PAGE)]) {
      let p = up; while (box && p !== box && getComputedStyle(p).overflowX === "visible") p = p.parentElement;
      if (p !== box) continue;
      const edge = box.getBoundingClientRect(), past = Math.max(...drawn.map((r) => Math.max(r.right - edge.right, edge.left - r.left)));
      if (past > 1) out.add(`${el.tagName.toLowerCase()} "${n.textContent.trim().slice(0, 30)}" in "${box.textContent.trim().slice(0, 20)}": ${Math.round(past)} px`);
    }
  }
  return { looked, out: [...out] };
}, root);
// 440 px is the dashboard's usual width, 380 px its smallest, 900 px the Settings window. With large text rows wrap or stack instead.
for (const size of [90, 100, 110, 125, 150, 200]) for (const [view, width] of [["dashboard", 440], ["dashboard", 380], ["Settings", 900]]) {
  test(`with text at ${size}% nothing sticks out of its box in the ${width} px ${view}`, async ({ page }) => {
    await page.clock.install();
    await page.emulateMedia({ reducedMotion: "reduce" }); // a page that is left is gone at once
    await page.setViewportSize({ width, height: 720 });
    await page.addInitScript((size) => { // every card, tile and plugin is on
      const on = { textsize: size, cards: ",", tiles: "cpu,mem,gpu,disk,batt,ping,down,up,temp,wifi,power,fan,load,uptime,swap,thermal,diskio,vpn", "ov-plugins": "1", "tools-plugins": "1", "usage-range": "7" };
      for (const k in on) localStorage.setItem("bw-" + k, on[k]);
    }, String(size));
    const found = {};
    for (const look of view === "Settings" ? ["advanced"] : ["detailed", "simple"]) {
      await page.goto("about:blank"); await page.goto(`/index.html#mock${view === "Settings" ? "-settings" : ""}`);
      if (view === "Settings") await page.locator(".advsw .sw").check();
      else { await page.evaluate((v) => localStorage.setItem("bw-view", v), look); await page.reload(); }
      await page.addStyleTag({ content: "html.mock #root { padding: 0 } html.mock :is(.app, .shell) { width: 100%; max-height: none }" }); // the demo's frame is smaller than the window
      await page.clock.runFor(3000);
      const places = await page.locator(view === "Settings" ? ".nav[data-id]" : "#tabs [data-t]").all();
      expect(places.length).toBeGreaterThan(view === "Settings" ? 14 : 3);
      for (const place of places) {
        const name = `${await place.evaluate((n) => n.dataset.t || n.dataset.id)}, ${look}`;
        await place.click(); await page.clock.runFor(2000);
        const folded = await sticksOut(page);
        await page.locator(":is(.pane.on, .content) :is([aria-expanded=false], details:not([open]) > summary)").evaluateAll((l) => l.forEach((n) => n.click()));
        await page.clock.runFor(500);
        const open = await sticksOut(page);
        expect(folded.looked, name).toBeGreaterThan(5);
        const all = [...folded.out, ...open.out]; if (all.length) found[name] = all;
      }
    }
    expect(found).toEqual({});
  });
}

// What the demo's Mac does not have: an Ultra chip's 32 cores and full IPv6 addresses. And the figures behind the Ping tile.
for (const size of [100, 110, 150, 200]) for (const width of [440, 380]) test(`with text at ${size}% many cores, IPv6 addresses and ping figures fit in ${width} px`, async ({ page }) => {
  await answers(page, () => {
    window.__own = { dash: async (_, next) => { const d = await next();
      Object.assign(d.snap, { cores: Array.from({ length: 32 }, (_, i) => 3 * i), pcores: 24, ecores: 8, ifaces: [{ name: "en0", ips: ["192.168.178.124", "2001:db8:8a40:1f00:1c5a:88f1:9d3b:4f2e", "2001:db8:8a40:1f00:55aa:10c4:7e2b:90d1"] }] });
      return d; } };
  });
  await page.setViewportSize({ width, height: 720 });
  await page.addInitScript((size) => { const on = { textsize: size, cards: ",", tiles: "cpu,ping" }; for (const k in on) localStorage.setItem("bw-" + k, on[k]); }, String(size));
  await page.goto("/index.html#mock");
  await page.addStyleTag({ content: "html.mock #root { padding: 0 } html.mock .app { width: 100%; max-height: none }" });
  await expect(page.locator("#p-ov .cores i")).toHaveCount(32);
  expect((await sticksOut(page)).out).toEqual([]);
  await page.getByRole("tab", { name: "Network" }).click();
  await expect(page.locator("#net-live")).toContainText("90d1");
  expect((await sticksOut(page)).out).toEqual([]);
  await page.evaluate(() => localStorage.setItem("bw-view", "simple")); await page.reload();
  await page.addStyleTag({ content: "html.mock #root { padding: 0 } html.mock .app { width: 100%; max-height: none }" });
  await page.locator("#p-ov .tiles > .tile", { hasText: "Ping" }).click();
  await expect(page.locator(".ov-pop-p .li").first()).toContainText("jitter");
  expect((await sticksOut(page, ".ov-pop-p")).out).toEqual([]);
  // The server's name is there in full, beside or above its figures.
  expect(await page.locator(".ov-pop-p .li > span:first-child").evaluateAll((l) => l.map((n) => n.textContent.length > 0 && n.scrollWidth <= n.clientWidth))).not.toContain(false);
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
  const find = page.getByPlaceholder("Find a menu bar icon");
  await find.click();
  const rows = page.locator(".applist .approw");
  await find.press("ArrowDown");
  await find.press("ArrowDown");
  await expect(rows.nth(1)).toHaveClass(/\bhi\b/);
  await expect(page.locator(".applist .approw.hi")).toHaveCount(1);
  await find.press("ArrowUp");
  await expect(rows.nth(0)).toHaveClass(/\bhi\b/);
});

test("the finder opens the real menu of an icon, knows short names, and puts what you open often first", async ({ page }) => {
  await page.goto("/index.html#mock-tools");
  await page.evaluate(() => {
    const invoke = window.__TAURI__.core.invoke; window.calls = [];
    window.__TAURI__.core.invoke = (name, a) => { if (["icon_open", "launch_app"].includes(a?.cmd)) window.calls.push([a.cmd, a.args.id]); return invoke(name, a); };
  });
  const find = page.getByPlaceholder("Find a menu bar icon"), rows = page.locator(".applist .approw");
  await find.fill("bt");
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText("Bluetooth");
  await find.fill("safari");
  await find.press("Enter");
  await expect.poll(() => page.evaluate(() => window.calls)).toEqual([["icon_open", "com.apple.Safari"]]);
  await page.evaluate(() => localStorage.setItem("bw-icon-uses", JSON.stringify({ "com.spotify.client": 3 })));
  await find.fill("");
  await expect(rows.first()).toContainText("Spotify");
});

test("an icon gets a short name and a shortcut of its own", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "Single icons", exact: true }).click(); // folded until opened
  const saved = () => page.evaluate(async () => { const h = (await window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" })).hide; return [h.icon_names, h.icon_keys]; });
  const group = page.locator("section.group", { has: page.getByRole("heading", { name: "Single icons" }) });
  await group.getByLabel("Icon to name").selectOption("sys:6");
  await group.getByLabel("Short name for Wi-Fi").fill("net");
  await group.getByLabel("Short name for Wi-Fi").press("Tab");
  const key = group.locator(".keyrec");
  await key.click();
  await page.keyboard.press("Alt+Meta+Comma"); // taken by Reveal or hide
  await expect(key).toHaveText("Off");
  await key.click();
  await page.keyboard.press("Alt+Meta+KeyW");
  await expect(key).not.toHaveText("Off");
  await expect.poll(() => saved()).toEqual([{ "sys:6": "net" }, { "sys:6": "Alt+Cmd+KeyW" }]);
  await group.getByRole("button", { name: "Remove the name and shortcut of Wi-Fi" }).click();
  await expect.poll(() => saved()).toEqual([{}, {}]);
});

test("the icons are listed as they stand on the menu bar and can be moved", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "Order", exact: true }).click(); // folded until opened
  const group = page.locator("section.group", { has: page.getByRole("heading", { name: "Order", exact: true }) });
  await group.getByRole("button", { name: "Show my icons" }).click();
  await expect(group.locator(".modrow .grow")).toHaveText(["Tailscale", "Safari", "Wi-Fi"]); // not the clock, which macOS keeps in place
  await expect(group.getByRole("button", { name: "Move Tailscale left" })).toBeDisabled();
  await group.getByRole("button", { name: "Move Tailscale right" }).click();
  await expect(group.locator(".modrow .grow")).toHaveText(["Safari", "Tailscale", "Wi-Fi"]);
});

test("the right-click menu can be put in order", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Menu bar", exact: true }).click();
  const saved = () => page.evaluate(async () => (await window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" })).menu_order);
  const group = page.locator("section.group", { has: page.getByRole("heading", { name: "Right-click menu" }) });
  await group.getByRole("button", { name: "Right-click menu" }).click();
  await group.getByRole("button", { name: "Move Timer up" }).click();
  await expect.poll(async () => (await saved()).slice(-3)).toEqual(["timer", "schedule", "pause"]);
  await group.getByRole("button", { name: "Default order" }).click();
  await expect.poll(() => saved()).toEqual([]);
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

test("confirm dialog titles have unique accessible-name ids", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const first = page.evaluate(() => window.TopFrameDialogs.confirm("First?", { title: "First?" }));
  await expect(page.getByRole("dialog", { name: "First?" })).toBeVisible();
  const firstId = await page.getByRole("dialog").evaluate((d) => d.getAttribute("aria-labelledby"));
  await page.keyboard.press("Escape");
  await expect(first).resolves.toBe(null);
  const second = page.evaluate(() => window.TopFrameDialogs.confirm("Second?", { title: "Second?" }));
  await expect(page.getByRole("dialog", { name: "Second?" })).toBeVisible();
  const secondId = await page.getByRole("dialog").evaluate((d) => d.getAttribute("aria-labelledby"));
  expect(secondId).not.toBe(firstId);
  await page.keyboard.press("Escape");
  await expect(second).resolves.toBe(null);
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

test("recording is switched on where the plugins and the guides say: System history", async ({ page }) => {
  await answers(page, () => { window.__own = { dvr: () => [] }; });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Dashboard", exact: true }).click();
  await expect(page.getByText("Dashboard style")).toBeVisible();
  await expect(page.getByText("Record local system history")).toHaveCount(0);
  await page.getByRole("button", { name: "System history" }).click();
  await expect(page.getByText("Recording is off. Switch it on above to look back at the last 24 hours.")).toBeVisible();
  const record = page.locator(".set", { hasText: "Record local system history" }).locator("input");
  await expect(record).not.toBeChecked();
  await record.click();
  await expect(page.getByText("No history recorded yet.")).toBeVisible();
  // The search still finds the switch by its text.
  await page.getByRole("searchbox", { name: "Search settings" }).fill("record local");
  await expect(page.getByRole("button", { name: "System history ›" })).toBeVisible();
  await expect(record).toBeChecked();
});

test("system history power card has an icon", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "System history" }).click();
  await expect(page.locator("#tf-icon-bolt")).toHaveCount(1);
});

test("quiet hours can end at midnight", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts" }).click();
  await expect(page.locator("select option", { hasText: /^24:00$/ })).toHaveCount(1);
});

test("settings search does not build live sections per keystroke", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const find = page.getByRole("searchbox", { name: "Search settings" });
  await find.fill("ping");
  await expect(page.getByRole("heading", { name: "Search" })).toBeVisible();
  await find.fill("plugins");
  await expect(page.getByRole("button", { name: "Plugins ›" })).toBeVisible();
});

test("settings search understands everyday words and puts the section about them first", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const find = page.getByRole("searchbox", { name: "Search settings" }), first = page.locator(".search-sec").first();
  for (const [query, section] of [["start at login", "General"], ["bigger text", "Appearance"], ["Dark mode", "Appearance"], ["charge limit", "Battery"], ["stop charging at 80", "Battery"],
    ["prevent sleep", "Keep awake"], ["caffeine", "Keep awake"], ["wifi", "Network"], ["disk space", "Alerts"], ["hotkey", "Shortcuts"], ["hide icons", "Hide icons"], ["shut down", "Lid action"], ["arm every day", "Lid action"]]) {
    await find.fill(query);
    await expect(page.getByText(`Settings matching “${query}”`)).toBeVisible();
    await expect(first, query).toHaveText(section + " ›");
  }
  // The rows are the settings themselves, and the middle of a word still finds something.
  await find.fill("start at login");
  await expect(page.locator(".content .set:visible")).toHaveCount(1);
  await expect(page.getByRole("checkbox", { name: "Launch at login" })).toBeVisible();
  await find.fill("ebhoo");
  await expect(first).toHaveText("Alerts ›");
  await find.fill("zzzz");
  await expect(page.locator(".empty b")).toBeVisible();
  await page.getByRole("button", { name: "Prevent sleep" }).click();
  await expect(find).toHaveValue("Prevent sleep");
  await first.click();
  await expect(page.getByRole("heading", { name: "Keep awake", exact: true })).toBeVisible();
  await expect(find).toHaveValue("");
});

test("the command palette leads to the Settings section for an everyday word, and actions stay first", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.locator("#b-cmd").click();
  const q = page.getByRole("combobox"), first = page.locator(".cmdk-i .grow").first();
  for (const [query, label] of [["charge limit", "Settings › Battery"], ["notifications", "Settings › Alerts"], ["prevent sleep", "Settings › Keep awake"], ["font size", "Settings › Appearance"],
    ["dark mode", "Toggle Dark Mode"], ["hide icons", "Hide menu bar icons"], ["timer", "Timer: 5 minutes"]]) {
    await q.fill(query);
    await expect(first, query).toHaveText(label);
  }
});

test("the welcome page sets the readings and launch at login, and leads on to a section", async ({ page }) => {
  await page.goto("/index.html#mock-welcome");
  await expect(page.getByRole("heading", { name: "Welcome to Top Frame" })).toBeVisible();
  await expect(page.locator(".nav.on")).toHaveCount(0);
  const bar = async () => (await page.evaluate(() => window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" }))).bar;
  const picks = page.getByRole("group", { name: "Show in the menu bar" });
  await expect(picks.getByRole("checkbox", { name: "CPU" })).toBeChecked();
  await picks.getByRole("checkbox", { name: "Battery" }).check();
  await picks.getByRole("checkbox", { name: "Ping" }).uncheck();
  await expect.poll(bar).toEqual(["cpu", "mem", "batt"]);
  // The switch says what the app answered, also on the General page afterwards.
  await page.getByRole("checkbox", { name: "Launch at login" }).check();
  await page.getByRole("button", { name: "Open Keep awake" }).click();
  await expect(page.getByRole("heading", { name: "Keep awake", exact: true })).toBeVisible();
  await page.locator('.nav[data-id="general"]').click();
  await expect(page.getByRole("checkbox", { name: "Launch at login" })).toBeChecked();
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

test("Overview tiles drag left/right and reorder with the keyboard", async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 2200 });
  await page.addInitScript(() => { localStorage.setItem("bw-view", "simple"); localStorage.removeItem("bw-tile-order"); localStorage.removeItem("bw-card-order"); });
  await page.goto("/index.html#mock");
  const tiles = page.locator("#p-ov .tiles .tile");
  await expect(tiles.first()).toBeVisible();
  const order = () => tiles.evaluateAll((els) => els.map((e) => e.dataset.id));
  expect((await order())[0]).toBe("cpu");
  const a = await tiles.nth(0).boundingBox(), c = await tiles.nth(2).boundingBox();
  await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(a.x + a.width / 2 + 20, a.y + a.height / 2, { steps: 3 });
  await page.mouse.move(c.x + c.width * 0.85, c.y + c.height / 2, { steps: 10 });
  await page.mouse.up();
  // Dropped on the right half of the third tile: cpu lands directly after it (index 2), not a
  // place further, and the order is saved.
  await expect.poll(async () => (await order()).indexOf("cpu")).toBe(2);
  expect(await page.evaluate(() => localStorage.getItem("bw-tile-order"))).toBe((await order()).join(","));
  // With a tile focused, the arrow keys move it: left one place.
  const second = (await order())[1];
  await page.locator(`#p-ov .tile[data-id="${second}"]`).focus();
  await page.keyboard.press("ArrowLeft");
  await expect.poll(async () => (await order()).indexOf(second)).toBe(0);
});

test("Overview Customize toggles cards and tiles in place, and cards drag by their header", async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 2400 });
  await page.addInitScript(() => { localStorage.setItem("bw-view", "detailed"); localStorage.removeItem("bw-card-order"); localStorage.removeItem("bw-tile-order"); });
  await page.goto("/index.html#mock");
  await page.getByRole("button", { name: "Customize" }).click();
  const panel = page.locator("#ov-custom");
  await expect(panel).toBeVisible();
  await expect(page.getByRole("button", { name: "Customize" })).toHaveAttribute("aria-expanded", "true");
  expect(await panel.locator(".rowhead .grow").evaluate((e) => getComputedStyle(e).flexGrow)).toBe("1");
  const cpuChip = panel.locator(".mods").nth(1).locator("label", { hasText: /^CPU$/ }).locator("input");
  await cpuChip.uncheck();
  await expect(page.locator('#p-ov > .card[data-order-id="cpu"]')).toHaveClass(/off/);
  await cpuChip.check();
  await expect(page.locator('#p-ov > .card[data-order-id="cpu"]')).not.toHaveClass(/off/);
  await panel.getByRole("button", { name: "Done" }).click();
  await expect(panel).toBeHidden();
  const order = () => page.locator("#p-ov > .card[data-order-id]").evaluateAll((els) => els.map((e) => e.dataset.orderId));
  // The last non-empty client rect: WebKit adds an empty fragment to boxes flowed into columns,
  // which throws off boundingBox().
  const box = (sel) => page.locator(sel).evaluate((e) => { const r = [...e.getClientRects()].filter((q) => q.width && q.height).pop(); return { x: r.left, y: r.top, width: r.width, height: r.height }; });
  const head = await box('#p-ov > .card[data-order-id="cpu"] .ch');
  const target = await box('#p-ov > .card[data-order-id="mem"]');
  await page.mouse.move(head.x + 40, head.y + head.height / 2);
  await page.mouse.down();
  await page.mouse.move(head.x + 40, head.y + head.height / 2 + 18, { steps: 3 });
  // Drop on the lower part of the Memory card: "after Memory" in a single column and in the
  // multi-column flow a wide window uses (order runs down each column).
  await page.mouse.move(target.x + target.width - 24, target.y + target.height * 0.85, { steps: 10 });
  await page.mouse.up();
  await expect.poll(async () => { const o = await order(); return o.indexOf("cpu") > o.indexOf("mem"); }).toBe(true);
  expect((await page.evaluate(() => localStorage.getItem("bw-card-order"))).split(",")).toContain("cpu");
  const grip = page.locator('#p-ov > .card[data-order-id="cpu"] .drag-grip');
  await expect(grip).toHaveAttribute("role", "button");
  const i0 = (await order()).indexOf("cpu");
  await grip.focus();
  await page.keyboard.press("ArrowUp");
  await expect.poll(async () => (await order()).indexOf("cpu")).toBe(i0 - 1);
  // Reset layout puts the built-in order back.
  await page.getByRole("button", { name: "Customize" }).click();
  await panel.getByRole("button", { name: "Reset layout" }).click();
  await expect.poll(async () => (await order()).indexOf("cpu")).toBe(4); // after Health check, Quick actions, rings and timeline
});

test("tiles pop out more stats on click and cards on double-click", async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 2200 });
  await page.addInitScript(() => { localStorage.setItem("bw-view", "simple"); });
  await page.goto("/index.html#mock");
  await page.locator('#p-ov .tile[data-id="cpu"]').click();
  const pop = page.locator(".ov-pop");
  await expect(pop).toBeVisible();
  await expect(page.locator("#ov-pop-t")).toHaveText("CPU");
  await expect(page.locator(".ov-pop-p .kv")).toContainText("CPU temperature");
  // The header's .grow pushes Close to the right edge of the panel.
  expect(await page.locator(".ov-pop-p .rowhead .grow").evaluate((e) => getComputedStyle(e).flexGrow)).toBe("1");
  const gap = await page.evaluate(() => {
    const b = document.querySelector('.ov-pop-p [aria-label="Close details"]').getBoundingClientRect();
    const p = document.querySelector(".ov-pop-p").getBoundingClientRect();
    return p.right - b.right;
  });
  expect(gap).toBeLessThan(40);
  await page.keyboard.press("Escape");
  await expect(pop).toBeHidden();
  // Detailed view: double-click the Memory card's header.
  await page.locator("#p-ov .vseg button", { hasText: "Detailed" }).click();
  await expect(page.locator('#p-ov > .card[data-order-id="mem"]')).toBeVisible();
  await page.locator('#p-ov > .card[data-order-id="mem"] .ct').dblclick();
  await expect(page.locator("#ov-pop-t")).toHaveText("Memory");
  await page.locator(".ov-pop-p").getByRole("button", { name: "Close details" }).click();
  await expect(pop).toBeHidden();
});

test("tile and card pop-outs cover fans, Network and Calendar & Focus", async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 2200 });
  // Calendar & Focus is off by default since 5.0: show every card for this test.
  await page.addInitScript(() => { localStorage.setItem("bw-view", "simple"); localStorage.setItem("bw-tiles", "cpu,fan"); localStorage.setItem("bw-cards", "none"); });
  await page.goto("/index.html#mock");
  await page.locator('#p-ov .tile[data-id="fan"]').click();
  await expect(page.locator("#ov-pop-t")).toHaveText("Fans");
  await expect(page.locator(".ov-pop-big")).toHaveText(/rpm|Off/);
  await page.keyboard.press("Escape");
  await page.locator("#p-ov .vseg button", { hasText: "Detailed" }).click();
  await page.locator('#p-ov > .card[data-order-id="net"] .ct').dblclick();
  await expect(page.locator("#ov-pop-t")).toHaveText("Network");
  await expect(page.locator(".ov-pop-p")).toContainText("Download now");
  await page.keyboard.press("Escape");
  await page.locator('#p-ov > .card[data-order-id="personal"] .ct').dblclick();
  await expect(page.locator("#ov-pop-t")).toHaveText("Calendar & Focus");
  await expect(page.locator(".ov-pop-p")).toContainText("Next meeting");
});

test("a double-click on its header opens the details of every Overview card", async ({ page }) => {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.setViewportSize({ width: 760, height: 2200 });
  await page.addInitScript(() => { localStorage.setItem("bw-view", "detailed"); localStorage.setItem("bw-cards", "none"); });
  await page.goto("/index.html#mock");
  const cards = page.locator("#p-ov > .card[data-order-id]:visible"), title = page.locator("#ov-pop-t");
  await expect.poll(() => cards.count()).toBeGreaterThan(20);
  for (const id of await cards.evaluateAll((all) => all.map((c) => c.dataset.orderId))) {
    await page.locator(`#p-ov > .card[data-order-id="${id}"] .ct`).dispatchEvent("dblclick");
    await expect(title, id).toBeVisible();
    await expect(title, id).not.toHaveText("Details"); // the fallback for a module without details of its own
    if (id === "rings") {
      await expect(page.locator(".ov-pop-p .kv > :nth-child(odd)")).toHaveText(["CPU", "Memory", "Disk", "Battery"]);
      await expect(page.locator(".ov-pop-p .kv > :nth-child(even)")).toHaveText([/^\d+%$/, /^\d+%$/, /^\d+%$/, /^\d+%$/]);
    }
    await page.keyboard.press("Escape");
    await expect(title, id).toBeHidden();
  }
  expect(errors).toEqual([]);
});

test("Find a card (⌘F) opens that card's stats pop-out and restores focus", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.keyboard.press("Meta+f");
  const finder = page.locator(".cmdk-find");
  await expect(finder).toBeVisible();
  await finder.locator("input").fill("memory");
  await finder.locator("input").press("Enter");
  await expect(page.locator(".ov-pop")).toBeVisible();
  await expect(page.locator("#ov-pop-t")).toHaveText("Memory");
  await page.keyboard.press("Escape");
  await expect(page.locator(".ov-pop")).toBeHidden();
  await page.locator("#p-ov .vseg button", { hasText: "Simple" }).click();
  const tile = page.locator('#p-ov .tile[data-id="mem"]');
  await tile.focus();
  await page.keyboard.press("Meta+f");
  await finder.locator("input").fill("cpu");
  await finder.locator("input").press("Enter");
  await expect(page.locator("#ov-pop-t")).toHaveText("CPU");
  await page.keyboard.press("Escape");
  await expect(page.locator(".ov-pop")).toBeHidden();
  await expect(tile).toBeFocused();
  // Calendar & Focus is in the finder too.
  await page.keyboard.press("Meta+f");
  await finder.locator("input").fill("calendar");
  await finder.locator("input").press("Enter");
  await expect(page.locator("#ov-pop-t")).toHaveText("Calendar & Focus");
});

test("the palette's Find a card command opens the finder", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.keyboard.press("Meta+k");
  const cmd = page.getByRole("combobox", { name: "Search commands" });
  await cmd.fill("find a card");
  await cmd.press("Enter");
  const finder = page.locator(".cmdk-find");
  await expect(finder).toBeVisible();
  await expect(finder.locator("input")).toBeFocused();
});

test("layout presets save, apply and remove an Overview arrangement", async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 2200 });
  await page.addInitScript(() => { localStorage.setItem("bw-view", "detailed"); localStorage.removeItem("bw-layout-presets"); });
  await page.goto("/index.html#mock");
  await page.getByRole("button", { name: "Customize" }).click();
  const panel = page.locator("#ov-custom");
  const cpu = panel.locator(".mods").nth(1).locator("label", { hasText: /^CPU$/ }).locator("input");
  await cpu.uncheck();
  await expect(page.locator('#p-ov > .card[data-order-id="cpu"]')).toHaveClass(/off/);
  await panel.getByLabel("Layout preset name").fill("Travel");
  await panel.getByRole("button", { name: "Save layout" }).click();
  await expect(panel.locator(".ov-preset")).toHaveCount(1);
  await cpu.check();
  await expect(page.locator('#p-ov > .card[data-order-id="cpu"]')).not.toHaveClass(/off/);
  await panel.locator(".ov-preset").getByRole("button", { name: "Travel", exact: true }).click();
  await expect(page.locator('#p-ov > .card[data-order-id="cpu"]')).toHaveClass(/off/);
  await panel.getByRole("button", { name: "Remove preset Travel" }).click();
  await expect(panel.locator(".ov-preset")).toHaveCount(0);
});

test("palette commands can be pinned to the top", async ({ page }) => {
  await page.addInitScript(() => localStorage.removeItem("bw-cmd-pins"));
  await page.goto("/index.html#mock");
  await page.keyboard.press("Meta+k");
  await page.locator(".cmdk-i", { hasText: "Timer: 5 minutes" }).getByRole("button", { name: "Pin Timer: 5 minutes" }).click();
  await page.keyboard.press("Escape");
  await expect(page.locator(".cmdk")).toHaveCount(0);
  await page.keyboard.press("Meta+k");
  await expect(page.locator(".cmdk-i").first()).toContainText("Timer: 5 minutes");
  await expect(page.locator(".cmdk-i").first().locator(".cmdk-pin")).toHaveText("★");
});

test("pinning a command keeps the highlight on it", async ({ page }) => {
  await page.addInitScript(() => localStorage.removeItem("bw-cmd-pins"));
  await page.goto("/index.html#mock");
  await page.keyboard.press("Meta+k");
  await page.getByRole("button", { name: "Pin Network", exact: true }).click();
  await expect(page.locator(".cmdk-i.on .grow")).toHaveText("Network");
  await expect(page.getByRole("combobox", { name: "Search commands" })).toHaveAttribute("aria-activedescendant", "cmdk-o0");
});

test("Shift+Enter pins and unpins the highlighted command without running it", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.keyboard.press("Meta+k");
  const input = page.getByRole("combobox", { name: "Search commands" });
  await input.press("ArrowDown");
  const active = page.locator(".cmdk-i.on .grow"), label = await active.innerText();
  await input.press("Shift+Enter");
  await expect(input).toBeFocused();
  await expect(input).toHaveAttribute("aria-activedescendant", "cmdk-o0");
  await expect(active).toHaveText(label);
  await expect(page.locator("#cmdk-count")).toHaveText("Pinned " + label);
  await input.press("Shift+Enter");
  await expect(input).toHaveAttribute("aria-activedescendant", "cmdk-o1");
  await expect(page.locator("#cmdk-count")).toHaveText("Unpinned " + label);
  await input.fill("zzqx");
  await input.press("Shift+Enter");
  await expect(input).toBeFocused();
  await expect(page.getByText("No matching command")).toBeVisible();
});

test("scheduled appearance flips light/dark by the two times", async ({ page }) => {
  await page.clock.setFixedTime(new Date(2027, 0, 1, 12, 0));
  await page.addInitScript(() => { localStorage.setItem("bw-theme", "graphite"); localStorage.setItem("bw-appearance", "schedule"); localStorage.setItem("bw-schedule-dark", "00:00"); localStorage.setItem("bw-schedule-light", "23:59"); });
  await page.goto("/index.html#mock-settings");
  await expect.poll(() => page.evaluate(() => document.documentElement.style.colorScheme)).toBe("dark");
  await page.getByRole("button", { name: "Appearance" }).click();
  const from = page.getByLabel("Dark from"), until = page.getByLabel("Light from");
  await expect(from).toHaveValue("00:00");
  await from.fill("23:58");
  await until.fill("23:59");
  await expect.poll(() => page.evaluate(() => document.documentElement.style.colorScheme)).toBe("light");
  // Clearing a time field restores the stored value rather than showing an empty field.
  await from.fill("");
  await from.blur();
  await expect(from).toHaveValue("23:58");
  expect(await page.evaluate(() => localStorage.getItem("bw-schedule-dark"))).toBe("23:58");
});

test("invalid saved schedule times fall back to light instead of being clamped", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-12-25T13:00:00Z") });
  await page.addInitScript(() => {
    localStorage.setItem("bw-theme", "graphite");
    localStorage.setItem("bw-appearance", "schedule");
    localStorage.setItem("bw-schedule-dark", "12:99");
    localStorage.setItem("bw-schedule-light", "07:00");
  });
  await page.goto("/index.html#mock-settings");
  await expect.poll(() => page.evaluate(() => document.documentElement.style.colorScheme)).toBe("light");
});

test("Focus theme switches to the chosen theme while a Focus is on", async ({ page }) => {
  await page.addInitScript(() => { localStorage.setItem("bw-theme", "system"); localStorage.setItem("bw-appearance", "light"); localStorage.setItem("bw-focus-theme", "graphite"); });
  await page.goto("/index.html#mock");
  // The mock reports Focus "Work" as active, so the rule replaces the light System theme with Graphite.
  await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme)).toBe("graphite");
  await page.goto("/index.html?focus2#mock-settings");
  // Settings follows the Focus theme rule too while the window is open.
  await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme)).toBe("graphite");
  await page.getByRole("button", { name: "Appearance" }).click();
  await expect(page.getByLabel("Theme during a Focus")).toHaveValue("graphite");
  await page.getByLabel("Theme during a Focus").selectOption("");
  await expect(page.getByLabel("Theme during a Focus")).toHaveValue("");
  await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme)).toBe("system");
});

test("About has a What's new changelog viewer", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "About" }).click();
  await page.getByRole("button", { name: "Show release notes" }).click();
  await expect(page.locator(".md-whatsnew")).toBeVisible();
  await expect(page.locator(".md-whatsnew")).toContainText("mock changelog for tests");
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
  await page.getByRole("button", { name: "More about hiding", exact: true }).click(); // folded until opened
  const lanes = page.locator(".group").filter({ has: page.getByText("Drag apps between the sections", { exact: false }) }).locator(".lane");
  const toggle = page.locator(".set", { has: page.getByText("Keep other apps visible", { exact: false }) }).locator("input");
  await expect(lanes.nth(0).getByText("Tailscale")).toBeVisible();
  await toggle.uncheck();
  await expect(lanes.nth(1).getByText("Tailscale")).toBeVisible();
  await toggle.check();
  await expect(lanes.nth(0).getByText("Tailscale")).toBeVisible();
});

test("turning hiding off removes the editors and keeps their assignments", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const hiding = page.getByRole("checkbox", { name: "Hide menu bar icons" });
  const apps = page.locator(".lanes").first(), system = page.getByRole("heading", { name: "System items" });
  await expect(hiding).toBeChecked();
  await apps.locator(".achip", { hasText: "Tailscale" }).press("ArrowRight");
  await expect(apps.locator(".lane").nth(1).getByText("Tailscale")).toBeVisible();
  await hiding.uncheck();
  await expect(apps).toBeHidden();
  await expect(system).toBeHidden();
  await expect.poll(async () => (await lastSaved(page)).hide).toMatchObject({ enabled: false, hidden: expect.arrayContaining(["com.tailscale.ipn.macos"]) });
  await hiding.check();
  await expect(apps.locator(".lane").nth(1).getByText("Tailscale")).toBeVisible();
  await expect(system).toBeVisible();
});

test("the hide layout warns when it takes every other app along", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "More about hiding", exact: true }).click();
  const lanes = page.locator(".lanes .lane"), onlyPicks = page.getByRole("button", { name: "Hide only my picks" });
  const toggle = page.getByRole("checkbox", { name: "Keep other apps visible" });
  await expect(onlyPicks).toHaveCount(0);
  await toggle.uncheck();
  await expect(lanes.nth(1).getByText("Tailscale")).toBeVisible();
  await expect(page.getByText("Every app that is not in Visible is hidden, not only the ones you pick.")).toBeVisible();
  await onlyPicks.click();
  await expect(toggle).toBeChecked();
  await expect(lanes.nth(0).getByText("Tailscale")).toBeVisible();
  await expect(onlyPicks).toHaveCount(0);
});

test("Hide now enables the editors even if the off switch is still saving", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const hiding = page.getByRole("checkbox", { name: "Hide menu bar icons" });
  await hiding.uncheck();
  await page.getByRole("button", { name: "Hide now" }).click();
  await expect(hiding).toBeChecked();
  await expect(page.getByRole("heading", { name: "Apps", exact: true })).toBeVisible();
  await expect.poll(async () => (await lastSaved(page)).hide.enabled).toBe(true);
});

test("Hide icons starts with the switch and folds away what is for later", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const groups = page.locator(".content .group");
  await expect(groups.first()).toContainText("Hide menu bar icons");
  await expect(groups.nth(1).getByRole("heading", { name: "Apps", exact: true })).toBeVisible();
  // A folded group says what is inside, and the words stay out of the button's name.
  const single = page.getByRole("button", { name: "Single icons", exact: true });
  await expect(single).toHaveAttribute("aria-expanded", "false");
  await expect(single).toHaveAccessibleDescription("A short name or a keyboard shortcut for one icon");
  await expect(page.getByLabel("Icon to name")).toBeHidden();
  await expect(page.getByRole("button", { name: "When it matters", exact: true })).toHaveAttribute("aria-expanded", "false");
});

test("a folded group of Hide icons that has something set starts open", async ({ page }) => {
  await answers(page, () => {
    window.__own = { settings_get: async (_, next) => { const s = await next(); s.hide.when_battery = "below20"; s.layouts.snapshots = { Desk: { hide: s.hide, bar: s.bar } }; return s; } };
  });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  for (const [name, open] of [["When it matters", "true"], ["Folders & layouts", "true"], ["Order", "false"], ["Your own conditions", "false"]]) await expect(page.getByRole("button", { name, exact: true }), name).toHaveAttribute("aria-expanded", open);
});

test("the Input Monitoring hint shows only while hiding needs it, and goes once macOS allows it", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const allow = page.getByRole("button", { name: "Allow Input Monitoring" });
  const sw = (name) => page.locator(".set", { has: page.getByText(name, { exact: true }) }).locator("input");
  await expect(sw("Reveal on hover")).toBeVisible();
  await sw("Hide menu bar icons").uncheck();
  await expect(allow).toHaveCount(0); // hiding is off
  await sw("Hide menu bar icons").check();
  await expect(allow).toBeVisible();
  await sw("Middle click in the menu bar").uncheck();
  await sw("Hide again when I click elsewhere").uncheck();
  await expect(allow).toHaveCount(0); // the chevron needs no permission
  await sw("Reveal on hover").check();
  await allow.click();
  await expect(allow).toHaveCount(0);
});

test("the menu bar preview is on initially and remembers its own switch", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const display = page.getByRole("checkbox", { name: "Menu bar preview" }), preview = page.locator(".mblive");
  await expect(display).toBeChecked();
  await expect(preview).toBeVisible();
  await display.uncheck();
  await expect(preview).toBeHidden();
  await expect(page.getByRole("searchbox", { name: "Filter apps" })).toBeVisible();
  await page.reload();
  await page.getByRole("button", { name: "Hide icons" }).click();
  await expect(display).not.toBeChecked();
  await display.check();
  await expect(preview).toBeVisible();
});

test("the app filter works for short lists and clears with Escape", async ({ page }) => {
  await answer(page, { running_apps_light: [
    { id: "com.apple.Safari", name: "Safari" },
    { id: "com.tailscale.ipn.macos", name: "Tailscale" },
    { id: "com.spotify.client", name: "Spotify" },
  ] });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const filter = page.getByRole("searchbox", { name: "Filter apps" }), chips = page.locator(".lanes").first().locator(".achip");
  await expect(chips).toHaveCount(4);
  await filter.fill("COM.TAILSCALE");
  await expect(chips).toHaveCount(1);
  await expect(chips.first()).toContainText("Tailscale");
  await filter.press("Escape");
  await expect(filter).toHaveValue("");
  await expect(chips).toHaveCount(4);
});

test("Settings names the icons macOS takes away along with a system item, and says when it refuses to hide", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const gone = page.getByText("Hidden by macOS as well now: iStat Menus Menubar.");
  await expect(gone).toBeVisible(); // the clock and Control Center are hidden in the sample settings
  for (const item of ["Clock", "Control Center"]) await page.locator(".sysrow", { hasText: item }).getByRole("combobox").selectOption("visible");
  await expect(gone).toHaveCount(0);
  await page.evaluate(() => {
    const invoke = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = async (name, args) => (args?.cmd === "hide_mode" ? { supported: true, mode: "hidden", problem: "macOS refused to hide icons: not permitted" } : invoke(name, args));
  });
  await page.getByRole("button", { name: "Hide now" }).click();
  await expect(page.getByText("macOS refused to hide icons: not permitted")).toBeVisible();
});

test("a pick waits for one click on Allow instead of taking other icons along", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.evaluate(() => {
    const invoke = window.__TAURI__.core.invoke;
    window.allowed = false; window.asked = 0;
    window.__TAURI__.core.invoke = async (name, args) => {
      const cmd = args?.cmd;
      if (cmd === "hide_access") { window.asked++; setTimeout(() => { window.allowed = true; }, 200); }
      const r = await invoke(name, cmd === "hide_access" ? { ...args, cmd: "hide_status" } : args);
      const waits = { switch_access: false, disk_access: false, asks: true, gone_too: ["Sketchy", "Tiny Tool"] };
      return cmd === "hide_status" || cmd === "hide_access" ? { ...r, ...(window.allowed ? { switch_access: true, asks: false, gone_too: [] } : waits) } : r;
    };
  });
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "More about hiding", exact: true }).click(); // folded until opened
  await page.locator(".sysrow", { hasText: "Clock" }).getByRole("combobox").selectOption("visible");
  const row = page.locator(".set", { has: page.getByText("Hide only what I pick", { exact: true }) });
  await expect(row).toContainText("Not allowed");
  const hint = page.locator(".perm-hint", { hasText: "macOS would also hide Sketchy, Tiny Tool" });
  await expect(hint.getByRole("button", { name: "Allow" })).toBeVisible();
  // The question comes with a saved change, once, and "Continue" opens macOS's panel.
  const dialog = page.getByRole("dialog", { name: "Hide only the icons you pick?" });
  await expect(dialog).toContainText("click Allow");
  await dialog.getByRole("button", { name: "Continue" }).click();
  await expect.poll(() => page.evaluate(() => window.asked)).toBe(1);
  await expect(row).toContainText("Allowed");
  await expect(row.getByRole("button", { name: "Allow" })).toBeHidden();
  await expect(hint).toHaveCount(0);
  await page.locator(".sysrow", { hasText: "Wi-Fi" }).getByRole("combobox").selectOption("hidden");
  await page.waitForTimeout(1500);
  await expect(dialog).toHaveCount(0);
});

test("a copy outside the Applications folder offers to move itself before macOS takes its icons along", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.evaluate(() => {
    const invoke = window.__TAURI__.core.invoke;
    window.moved = 0;
    window.__TAURI__.core.invoke = async (name, args) => {
      if (args?.cmd === "move_to_applications") { window.moved++; return null; }
      const r = await invoke(name, args);
      return args?.cmd === "hide_status" ? { ...r, misplaced: true, gone_too: [], problem: "Top Frame does not run from the Applications folder" } : r;
    };
  });
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("checkbox", { name: "Hide menu bar icons" }).uncheck();
  await page.getByRole("checkbox", { name: "Hide menu bar icons" }).check();
  const dialog = page.getByRole("dialog", { name: "Move Top Frame to Applications?" });
  await expect(dialog).toContainText("The old copy goes to the Trash");
  await dialog.getByRole("button", { name: "Move and reopen" }).click();
  await expect.poll(() => page.evaluate(() => window.moved)).toBe(1);
  await page.locator(".perm-hint", { hasText: "does not run from the Applications folder" }).getByRole("button", { name: "Move to Applications" }).click();
  await expect.poll(() => page.evaluate(() => window.moved)).toBe(2);
});

test("when macOS refuses the other way too, Settings offers the switches", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.evaluate(() => {
    const invoke = window.__TAURI__.core.invoke;
    window.asked = 0;
    window.__TAURI__.core.invoke = async (name, args) => {
      if (args?.cmd === "hide_access") { window.asked++; return invoke(name, { ...args, cmd: "hide_status" }); }
      return args?.cmd === "hide_mode" ? { supported: true, mode: "hidden", switch_access: false, gone_too: [], problem: "macOS refused to hide icons: no" } : invoke(name, args);
    };
  });
  await page.getByRole("button", { name: "Hide now" }).click();
  await page.locator(".perm-hint", { hasText: "macOS refused to hide icons: no" }).getByRole("button", { name: "Allow" }).click();
  await expect.poll(() => page.evaluate(() => window.asked)).toBe(1);
});

test("folder and snapshot names use in-app dialogs without browser prompts", async ({ page }) => {
  await page.addInitScript(() => {
    window.prompt = () => { throw new Error("prompt is unavailable in WKWebView"); };
    window.confirm = () => { throw new Error("confirm is unavailable in WKWebView"); };
    window.alert = () => { throw new Error("alert is unavailable in WKWebView"); };
  });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "Folders & layouts", exact: true }).click(); // folded until opened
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

const settingsNow = (page) => page.evaluate(() => window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" }));

test("a hidden icon can come back on conditions of its own", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "Your own conditions", exact: true }).click(); // folded until opened
  const group = page.locator(".layout-rule");
  await page.getByRole("combobox", { name: "Icon that comes back" }).selectOption({ label: "Control Center" });
  await expect(group).toContainText("Pick at least one condition");
  const add = page.getByRole("combobox", { name: "Add a condition for Control Center" });
  await add.selectOption({ label: "Wi-Fi network" });
  await page.getByRole("combobox", { name: "Wi-Fi for Control Center" }).selectOption({ label: "On any other Wi-Fi than" });
  await page.getByRole("textbox", { name: "Wi-Fi network name for Control Center" }).fill("Home");
  await page.getByRole("textbox", { name: "Wi-Fi network name for Control Center" }).press("Enter");
  await add.selectOption({ label: "VPN" });
  await page.getByRole("combobox", { name: "VPN for Control Center" }).selectOption({ label: "VPN off" });
  await expect(group).toContainText("Comes back while: on another Wi-Fi than Home · VPN off");
  await expect.poll(async () => (await settingsNow(page)).hide.icon_when["sys:8"]).toMatchObject({ wifi: "other", ssid: "Home", vpn: false });
  // Taking a condition away puts the choice back in the list.
  await page.getByRole("button", { name: "Remove condition: VPN, Control Center" }).click();
  await expect(group).toContainText("Comes back while: on another Wi-Fi than Home");
  await expect(add.locator("option", { hasText: "VPN" })).toHaveCount(1);
  // Wi-Fi is in Visible, so a condition on it does nothing, and Settings says so.
  await page.getByRole("combobox", { name: "Icon that comes back" }).selectOption({ label: "Wi-Fi" });
  await page.getByRole("combobox", { name: "Add a condition for Wi-Fi" }).selectOption({ label: "Power" });
  await expect(group.last()).toContainText("In Visible, so it never hides");
  await page.getByRole("button", { name: "Remove the conditions of Control Center" }).click();
  await expect.poll(async () => Object.keys((await settingsNow(page)).hide.icon_when)).toEqual(["sys:6"]);
});

test("an icon or a mode can wait for an app to be in front, or for full screen", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "Your own conditions", exact: true }).click(); // folded until opened
  await page.getByRole("combobox", { name: "Icon that comes back" }).selectOption({ label: "Control Center" });
  const add = page.getByRole("combobox", { name: "Add a condition for Control Center" });
  await add.selectOption({ label: "App in front" });
  await page.getByRole("combobox", { name: "App in front for Control Center" }).selectOption({ label: "Safari" });
  await add.selectOption({ label: "Full screen" });
  await expect(page.locator(".layout-rule")).toContainText("Comes back while: Safari is in front · an app is full screen");
  await expect.poll(async () => (await settingsNow(page)).hide.icon_when["sys:8"]).toMatchObject({ front: "com.apple.Safari", fullscreen: true });
  await page.getByRole("button", { name: "Remove condition: Full screen, Control Center" }).click();
  await expect.poll(async () => (await settingsNow(page)).hide.icon_when["sys:8"].fullscreen).toBe(false);
});

test("a layout can be used by hand or switch by itself", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "Folders & layouts", exact: true }).click(); // folded until opened
  await expect(page.getByRole("button", { name: "Add a rule" })).toBeDisabled();
  for (const name of ["Desk", "Travel"]) {
    await page.getByRole("button", { name: "Save current layout" }).click();
    await page.getByRole("textbox", { name: "Snapshot name" }).fill(name);
    await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  }
  // By hand: no setting changes, and the page says what is in use until it is automatic again.
  await page.getByRole("button", { name: "Use Travel" }).click();
  await expect(page.locator(".layout-now")).toContainText("In use now: Travel, picked by you.");
  await page.getByRole("button", { name: "Choose automatically" }).click();
  await expect(page.locator(".layout-now")).toContainText("In use now: your settings.");
  // By itself: two rules, with days and hours, in the order the user wants.
  await page.getByRole("button", { name: "Add a rule" }).click();
  await page.getByRole("combobox", { name: "Add a condition for rule 1" }).selectOption({ label: "Days and hours" });
  await page.getByRole("textbox", { name: "To for rule 1" }).or(page.getByLabel("To for rule 1")).first().fill("18:30");
  await page.getByRole("button", { name: "Add a rule" }).click();
  await page.getByRole("combobox", { name: "Layout of rule 2" }).selectOption("Travel");
  await page.getByRole("combobox", { name: "Add a condition for rule 2" }).selectOption({ label: "Battery level" });
  await page.getByRole("spinbutton", { name: "Battery below, percent for rule 2" }).fill("400");
  await page.getByRole("spinbutton", { name: "Battery below, percent for rule 2" }).press("Tab");
  await page.getByRole("button", { name: "Move rule 2 up" }).click();
  const auto = async () => (await settingsNow(page)).layouts.auto;
  await expect.poll(auto).toMatchObject([
    { layout: "Travel", when: { battery_below: 100 } },
    { layout: "Desk", when: { days: [1, 2, 3, 4, 5], from_min: 540, to_min: 1110 } },
  ]);
  // Deleting a layout takes its rule along, and undo brings both back.
  await page.locator(".pill", { hasText: "Travel" }).getByRole("button", { name: "Delete", exact: true }).first().click();
  await expect.poll(auto).toHaveLength(1);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(auto).toHaveLength(2);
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
  const killButton = page.getByRole("button", { name: "Force quit", exact: true });
  await expect(killButton).toBeVisible();
  await killButton.click();
  let dialog = page.getByRole("dialog", { name: "Force quit process?" });
  await expect(dialog.getByText(/Unsaved work may be lost/)).toBeVisible();
  await dialog.getByRole("button", { name: "Force quit" }).click();
  await expect(page.locator("#toast")).toHaveText("Xcode: force quit");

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

test("dragging across the tab bar switches tabs, and a click still does too", async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 1400 });
  await page.goto("/index.html#mock");
  const tab = (t) => page.locator(`#tabs button[data-t="${t}"]`);
  await tab("net").click();
  await expect(tab("net")).toHaveClass(/on/);
  const from = await tab("net").boundingBox(), to = await tab("tools").boundingBox();
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 8 });
  // Mid-drag: the lens follows the pointer and the tab under it is marked, without switching yet.
  await expect(page.locator("#tabs")).toHaveClass(/drag/);
  await expect(page.locator("#tabs button.drag-on")).toHaveAttribute("data-t", "tools");
  await expect(tab("net")).toHaveClass(/on/);
  await page.mouse.up();
  await expect(tab("tools")).toHaveClass(/on/);
  await expect(page.locator("#p-tools")).toHaveClass(/on/);
  await expect(page.locator("#tabs")).not.toHaveClass(/drag/);
  // Halfway drag lands on the tab under the pointer (Processes).
  const proc = await tab("proc").boundingBox(), ov = await tab("ov").boundingBox();
  await page.mouse.move(proc.x + proc.width / 2, proc.y + proc.height / 2);
  await page.mouse.down();
  await page.mouse.move(ov.x + ov.width * 0.9, ov.y + ov.height / 2, { steps: 6 });
  await page.mouse.up();
  await expect(tab("ov")).toHaveClass(/on/);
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

test("every visible dashboard control has an accessible name", async ({ page }) => {
  await page.goto("/index.html#mock");
  await expect(page.locator("#b-pause")).toHaveText(/.+/); // its label arrives with the first sample
  const sel = 'button, a[href], input:not([type="hidden"]), select, textarea, [role="switch"], [role="tab"], [role="combobox"], [role="slider"], [role="button"]';
  const controls = page.locator(sel);
  const unnamed = [];
  for (let i = 0, n = await controls.count(); i < n; i++) {
    const c = controls.nth(i);
    if (!(await c.isVisible())) continue;
    try { await expect(c).toHaveAccessibleName(/\S/); }
    catch { unnamed.push(await c.evaluate((el) => el.outerHTML.slice(0, 110))); }
  }
  expect(unnamed).toEqual([]);
});

test("rule conditions show on a rule and a template adds one", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("button", { name: "Automation rules" }).click();
  await expect(page.getByText(/only on battery, on Wi-Fi "Office"/)).toBeVisible();
  await page.getByRole("combobox", { name: "Rule template" }).selectOption({ label: "Work hours: memory above 85%" });
  await page.getByRole("button", { name: "Add template" }).click();
  await expect(page.getByText(/only Mon, Tue, Wed, Thu, Fri, 09:00–17:30/)).toBeVisible();
  await page.getByText("Only on some days, times or places…").click();
  await page.getByRole("textbox", { name: "Rule Wi-Fi network name" }).fill("Office");
  await page.getByRole("button", { name: "Add rule" }).click();
  await expect(page.getByText(/When CPU use is above 90% for 60 s: notify me · only on Wi-Fi "Office"/)).toBeVisible();
});

test("webhooks can be added, tested and removed from Alerts", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("button", { name: "Webhooks" }).click();
  const url = page.getByRole("textbox", { name: "Webhook 1 URL" });
  await expect(url).toHaveValue("https://example.com/hook");
  await page.getByRole("button", { name: "Test", exact: true }).click();
  await expect(page.getByText("Test delivered — HTTP 200")).toBeVisible();
  await page.getByRole("button", { name: "Add webhook" }).click();
  await expect(page.getByRole("textbox", { name: "Webhook 2 URL" })).toHaveValue("");
  await url.fill("https://bad url/$(x)");
  await url.blur();
  await expect(page.getByText(/cannot contain spaces/)).toBeVisible();
  // The rejected URL is put back to the last good one, so a later save cannot hand the tray a
  // row it would silently drop, and Test still has a working endpoint.
  await expect(url).toHaveValue("https://example.com/hook");
  await page.getByRole("button", { name: "Remove", exact: true }).last().click();
  await expect(page.getByRole("textbox", { name: "Webhook 2 URL" })).toHaveCount(0);
  await page.getByRole("button", { name: "Test", exact: true }).click();
  await expect(page.getByText("Test delivered — HTTP 200")).toBeVisible();
});

test("settings rows name their control from the visible title", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "System history" }).click();
  const input = page.locator(".set", { hasText: "Memory leak window" }).first().locator("input");
  await expect(input).toHaveAccessibleName(/Memory leak window/);
});

test("action feedback and the saved state are polite live regions", async ({ page }) => {
  await page.goto("/index.html#mock");
  await expect(page.locator("#toast")).toHaveAttribute("role", "status");
  await expect(page.locator("#toast")).toHaveAttribute("aria-live", "polite");
  // A query string forces a real navigation: a hash-only change would not reload the mock's view.
  await page.goto("/index.html?saved-live=1#mock-settings");
  await expect(page.locator("#saved")).toHaveAttribute("role", "status");
});

test("battery calibration exports JSON and CSV payloads", async ({ page }) => {
  await answers(page, () => {
    localStorage.setItem("bw-adv", "1");
    window.__exports = [];
    window.__own = { export_file: async (args, next) => { window.__exports.push(args); return next(); } };
  });
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="battery"]').click();
  await page.getByRole("button", { name: "Calibration", exact: true }).click(); // folded until opened
  await page.getByRole("button", { name: "Export JSON", exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.__exports.length)).toBe(1);
  const json = await page.evaluate(() => window.__exports[0]);
  expect(json.name).toMatch(/\.json$/);
  expect(JSON.parse(json.text)[0]).toMatchObject({ start_pct: 7, end_pct: 100, cycles: 420 });
  await page.getByRole("button", { name: "Export CSV", exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.__exports.length)).toBe(2);
  const csv = await page.evaluate(() => window.__exports[1]);
  expect(csv.name).toMatch(/\.csv$/);
  expect(csv.text).toContain("date,ts,start_pct,end_pct,cycles,secs,manual,interrupted");
  expect(csv.text).toContain("2026-11-01,1793520000,7,100,420,5400,false,false");
});

test("the Battery page draws its charge limit and smart charging without errors", async ({ page }) => {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="battery"]').click();
  await expect(page.locator(".group > h2", { hasText: "Charge limit" })).toBeVisible();
  await expect(page.locator(".group > h2", { hasText: "Smart charging" })).toBeVisible();
  expect(errors).toEqual([]);
});

test("the Keep awake page starts and stops it, and says why it is on", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="awake"]').click();
  const now = page.locator(".set", { has: page.getByText("Right now") });
  await expect(now).toContainText("The Mac sleeps as usual");
  await now.getByRole("button", { name: "Keep awake" }).click();
  await expect(now).toContainText("Claude Code is working · 25m left");
  await now.getByRole("button", { name: "Stop" }).click();
  await expect(now).toContainText("The Mac sleeps as usual");
});

test("settings that hang on a switch show once it is on, and in search always", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="awake"]').click();
  const sw = (name) => page.locator(".set", { has: page.getByText(name, { exact: true }) }).locator("input").first();
  await expect(page.getByLabel("From", { exact: true })).toBeHidden();
  await sw("On a schedule").check();
  await expect(page.getByLabel("From", { exact: true })).toBeVisible();
  await sw("On a schedule").uncheck();
  await expect(page.getByLabel("From", { exact: true })).toBeHidden();
  await page.locator('.nav[data-id="ping"]').click();
  const day = page.getByRole("spinbutton", { name: "Starts on day" }), gb = page.getByRole("spinbutton", { name: "Data per month" });
  await expect(day).toBeHidden();
  await gb.fill("20"); await gb.press("Tab");
  await expect(day).toBeVisible();
  await gb.fill("0"); await gb.press("Tab");
  await expect(day).toBeHidden();
  await page.getByRole("searchbox", { name: "Search settings" }).fill("starts on day");
  await expect(day).toBeVisible();
});

test("Settings › Dashboard lists the cards or the numbers, whichever the style shows", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="dashboard"]').click();
  const style = page.locator(".set", { hasText: "Dashboard style" }).locator("select");
  const cards = page.getByText("Cards in the detailed view"), numbers = page.getByText("Numbers in the simple view");
  await expect(cards).toBeVisible(); await expect(numbers).toBeHidden();
  await style.selectOption("simple");
  await expect(numbers).toBeVisible(); await expect(cards).toBeHidden();
  await page.locator('.nav[data-id="appearance"]').click();
  await expect(page.getByLabel("Dark from")).toBeHidden();
  await page.locator(".set", { hasText: "For the themes System" }).locator("select").selectOption("schedule");
  await expect(page.getByLabel("Dark from")).toBeVisible();
});

test("the Battery page puts the charge limit right after the charge", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="battery"]').click();
  await expect(page.locator(".content .group:visible > h2").nth(1)).toHaveText("Charge limit");
  await expect(page.getByText("Samples", { exact: true })).toBeHidden();
  await page.getByRole("button", { name: "Time on AC", exact: true }).click();
  await expect(page.getByText("Samples", { exact: true })).toBeVisible();
});

test("system items such as the clock can go to Always hidden (#657)", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const clock = page.locator(".sysrow", { hasText: "Clock" }).getByRole("combobox", { name: "Clock" });
  await expect(page.locator(".sysrow", { hasText: "Control Center" }).getByRole("combobox")).toHaveValue("always");
  await clock.selectOption("always");
  await page.getByRole("button", { name: "General" }).click();
  await page.getByRole("button", { name: "Hide icons" }).click();
  await expect(clock).toHaveValue("always");
});

test("Simple tiles show a small graph and quick actions their state", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("bw-view", "simple"));
  await page.goto("/index.html#mock");
  await expect(page.locator('.tile[data-id="cpu"] .tline path')).toHaveAttribute("d", /^M[\d. ]+L/);
  await expect(page.locator('.tile[data-id="disk"] .tfill > i')).toHaveAttribute("style", /width: \d+%/);
  await expect(page.locator('.tile[data-id="vpn"] .tline')).toHaveCount(0);
  const awake = page.locator('.qbtn[data-q="awake"]');
  await expect(awake).toContainText("Keep awakeOff");
  await awake.click();
  await expect(awake).toContainText("Keep awakeOn");
  await expect(awake).toHaveAttribute("aria-pressed", "true");
});

test("Network cards stay in place while their numbers change", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  await expect(page.locator("#net-live .card")).toHaveCount(6);
  const moved = await page.evaluate(async () => {
    let n = 0; const o = new MutationObserver((l) => l.forEach((m) => (n += m.addedNodes.length))); o.observe(document.querySelector("#net-live"), { childList: true });
    await new Promise((r) => setTimeout(r, 2500)); return n;
  });
  expect(moved).toBe(0);
});

test("the per-app network monitor starts with the Network tab, not with the dashboard", async ({ page }) => {
  await page.addInitScript(() => {
    window.__cmds = [];
    let t; Object.defineProperty(window, "__TAURI__", { configurable: true, get: () => t, set: (v) => { const inner = v.core.invoke; v.core.invoke = (c, a) => { window.__cmds.push(a && a.cmd); return inner(c, a); }; t = v; } });
  });
  await page.goto("/index.html#mock");
  await expect(page.locator(".qbtn").first()).toBeVisible();
  const asked = () => page.evaluate(() => window.__cmds.includes("net_mon"));
  expect(await asked()).toBe(false);
  await page.getByRole("tab", { name: "Network" }).click();
  await expect.poll(asked).toBe(true);
});

test("a webhook address may carry what Power Automate needs", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("button", { name: "Webhooks" }).click();
  const url = page.getByRole("textbox", { name: "Webhook 1 URL" }), saved = () => page.evaluate(async () => (await window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" })).webhooks[0].url);
  const long = "https://prod.example.com/workflows/a(b)/run?sp=%2Ftriggers&sv=1.0&sig=$x;y'z" + "a".repeat(600);
  await url.fill(long); await url.blur();
  await expect.poll(saved).toBe(long);
  for (const bad of ["https://a.example/`x`", 'https://a.example/"', "https://a.example/\\", "https://a.example/<x>", "https://a.example/" + "a".repeat(2048), "https:///x"]) {
    await url.fill(bad); await url.blur();
    await expect(url).toHaveValue(long);
  }
});

test("a plugin update names what it newly asks for, and plain settings are readable", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  const card = page.locator(".plugin-card", { hasText: "Humanizer" });
  await expect(card.locator(".plugin-update")).toContainText("It also asks for network access.");
  await expect(card.getByRole("button", { name: "Update", exact: true })).toBeVisible();
  await card.locator(".plugin-env > summary").click();
  // A setting the plugin gives a name and a hint shows those; one without keeps its variable name.
  const tone = card.getByLabel("Tone", { exact: true });
  await expect(tone).toHaveAttribute("type", "text");
  await expect(tone).toHaveValue("plain");
  await expect(tone).toHaveAccessibleDescription("plain, friendly or formal");
  await expect(card.locator(".plugin-env-fields")).not.toContainText("HUMANIZER_TONE");
  await expect(card.getByLabel("HUMANIZER_KEY", { exact: true })).toHaveAttribute("type", "password");
  await expect(card.getByLabel("HUMANIZER_KEY", { exact: true })).toHaveValue("");
});

test("a plugin row marked red is red, the others are not", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  const rows = page.locator(".plugin-card", { hasText: "Humanizer" }).locator(".plugin-output").first().locator("div");
  await expect(rows.filter({ hasText: "Tone · friendly" })).toHaveClass("is-bad");
  await expect(rows.filter({ hasText: "Draft" })).not.toHaveClass("is-bad");
});

test("the lid action stays off until it is armed, also after installing the power helper", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("bw-adv", "1"));
  await page.goto("/index.html#mock-settings");
  const rpc = (cmd) => page.evaluate((c) => window.__TAURI__.core.invoke("rpc", { cmd: c }), cmd);
  await rpc("lid_helper_install");
  await page.locator('.nav[data-s="lid"], .nav', { hasText: "Lid action" }).first().click();
  await expect(page.getByRole("checkbox", { name: "Arm again every time Top Frame starts" })).not.toBeChecked();
  await expect(page.getByText(/^Off\. Closing the lid sleeps the Mac as usual\./)).toBeVisible();
  expect((await rpc("settings_get")).lid.arm_at_launch).toBe(false);
});

test("the lid action can arm and disarm by itself every day", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("bw-adv", "1"));
  await page.goto("/index.html#mock-settings");
  const rpc = rpcIn(page), lid = async () => (await rpc("settings_get")).lid;
  await rpc("lid_helper_install");
  await page.locator('.nav[data-s="lid"], .nav', { hasText: "Lid action" }).first().click();
  const armDay = page.getByRole("checkbox", { name: "Arm every day", exact: true }), offDay = page.getByRole("checkbox", { name: "Disarm every day", exact: true });
  const armAt = page.getByLabel("Arm at", { exact: true }), offAt = page.getByLabel("Disarm at", { exact: true });
  await expect(armDay).not.toBeChecked();
  await expect(offDay).not.toBeChecked();
  await expect(armAt).toBeDisabled();
  await expect(offAt).toBeDisabled();
  await armDay.check();
  await offDay.check();
  await expect(armAt).toBeEnabled();
  await expect(offAt).toBeEnabled();
  await expect(armAt).toHaveValue("22:00");
  await expect(offAt).toHaveValue("07:00");
  await armAt.fill("21:30");
  await offAt.fill("06:45");
  await expect.poll(async () => { const l = await lid(); return [l.arm_at_time, l.arm_time, l.disarm_at_time, l.disarm_time]; }).toEqual([true, 1290, true, 405]);
  await expect(page.getByText(/It arms itself every day at 21:30\./)).toBeVisible();
  await expect(page.getByText(/It disarms itself every day at 06:45\./)).toBeVisible();
});

test("opening every section and changing one switch leaves all other settings as they were", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.waitForSelector(".nav");
  const get = () => page.evaluate(() => window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" }));
  // No value is the default, some are not among the offered choices, and one key is from a newer version.
  const odd = (v) => (typeof v === "boolean" ? !v : typeof v === "number" ? v + 1 : v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, odd(x)])) : v);
  const before = { ...odd(await get()), from_a_newer_version: { keep: "me" } };
  await page.addInitScript((s) => {
    let t; Object.defineProperty(window, "__TAURI__", { configurable: true, get: () => t, set: (v) => { t = v; v.core.invoke("rpc", { cmd: "settings_set", args: { settings: structuredClone(s) } }); } });
  }, before);
  await page.reload(); await page.waitForSelector(".nav");
  for (const nav of await page.locator(".nav").all()) { await nav.evaluate((b) => b.click()); await page.waitForTimeout(60); }
  await page.locator(".nav", { hasText: "Alerts" }).click();
  const sw = page.getByRole("checkbox", { name: "Memory pressure critical" }), was = await sw.isChecked();
  await sw.click();
  await expect.poll(async () => (await get()).alerts.mem_critical).toBe(!was);
  const after = await get(); after.alerts.mem_critical = was;
  expect(after).toEqual(before);
});

test("the tab highlight never leaves the tab bar while it slides", async ({ page }) => {
  await page.setViewportSize({ width: 440, height: 720 }); // the popover; the wide window has a sidebar instead
  await page.goto("/index.html#mock");
  await expect(page.locator("#tabs .thumb")).toBeVisible();
  const over = await page.evaluate(async () => {
    const bar = document.querySelector("#tabs"), thumb = bar.querySelector(".thumb"), tab = (t) => bar.querySelector(`[data-t="${t}"]`);
    let worst = -Infinity;
    for (const t of ["tools", "ov", "tools", "proc", "tools"]) {
      (tab(t) || bar.querySelector("button")).click();
      const end = performance.now() + 450;
      while (performance.now() < end) {
        await new Promise(requestAnimationFrame);
        const b = bar.getBoundingClientRect(), r = thumb.getBoundingClientRect();
        worst = Math.max(worst, r.right - b.right, b.left - r.left);
      }
    }
    return worst;
  });
  expect(over).toBeLessThanOrEqual(0);
});

// Motion budget: a switch is one composited fade of the page you leave. Every finite animation may only move transform and
// opacity, use a cubic-bezier (never linear(), which WebKit runs on the main thread), and end within 260 ms.
// The click (or the key) and the reading both happen in the page, and the reading as soon as the page changes:
// on a busy machine WebKit's next frame, or a second call from here, can come after the fade is over.
const animationsAfter = (target, key) => target.evaluate((node, key) => new Promise((resolve) => {
  const before = new Set(document.getAnimations());
  const read = () => document.getAnimations()
    .filter((a) => !before.has(a) && a.effect.getComputedTiming().iterations !== Infinity)
    .map((a) => ({
      props: a.effect.getKeyframes().flatMap((k) => Object.keys(k)).filter((p) => !["offset", "easing", "composite", "computedOffset"].includes(p)),
      easing: a.effect.getComputedTiming().easing,
      end: a.effect.getComputedTiming().endTime,
    }));
  const finish = (seen) => { changes.disconnect(); clearTimeout(late); resolve(seen); };
  const look = () => { const seen = read(); if (seen.length) finish(seen); };
  const changes = new MutationObserver(look), late = setTimeout(() => finish([]), 5000);
  changes.observe(document.documentElement, { subtree: true, childList: true, attributes: true });
  if (key) node.dispatchEvent(new KeyboardEvent("keydown", { ...key, bubbles: true, cancelable: true }));
  else node.click();
  look();
}), key);
async function expectSwitchMotion(target, key) {
  const seen = await animationsAfter(target, key);
  expect(seen.length).toBeGreaterThan(0);
  for (const a of seen) {
    expect(a.props.every((p) => p === "transform" || p === "opacity"), JSON.stringify(a)).toBe(true);
    expect(a.easing, JSON.stringify(a)).not.toMatch(/linear\(/);
    expect(a.end, JSON.stringify(a)).toBeLessThanOrEqual(260);
  }
}

test("tab, settings and palette motion is one transform/opacity fade", async ({ page }) => {
  await page.goto("/index.html#mock");
  await expectSwitchMotion(page.getByRole("tab", { name: "Network" }));
  await expectSwitchMotion(page.getByRole("tab", { name: "Tools" }));
  const settings = await page.context().newPage(); // a hash-only goto would keep the popover
  await settings.goto("/index.html#mock-settings");
  await expectSwitchMotion(settings.locator(".nav[data-id=battery]"));
  const palette = await page.context().newPage();
  await palette.goto("/index.html#mock");
  await expect(palette.getByRole("tab", { name: "Network" })).toBeVisible();
  await expectSwitchMotion(palette.locator("body"), { key: "k", metaKey: true });
  await expect(palette.locator(".cmdk")).toBeVisible();
});

// A very short transition is no answer to Reduce Motion: on `*` it covers every property, so each change on the page
// would start one per element, every second, and take two more frames.
for (const [how, prepare] of [["Reduce Motion", (page) => page.emulateMedia({ reducedMotion: "reduce" })], ["motion off", (page) => page.addInitScript(() => localStorage.setItem("bw-animation", "off"))]])
  test(`with ${how} a switch and a new reading land at once and start nothing`, async ({ page }) => {
    await prepare(page);
    await page.goto("/index.html#mock");
    await expect(page.locator("#p-ov .ring .prg").first()).toBeVisible();
    const seen = await page.evaluate(() => {
      const tab = document.querySelector('#tabs [data-t="net"]'), arc = document.querySelector("#p-ov .ring .prg"), was = getComputedStyle(tab).color;
      arc.style.strokeDashoffset = "100"; tab.click();
      return { arc: parseFloat(getComputedStyle(arc).strokeDashoffset), selected: getComputedStyle(tab).color !== was, panes: document.querySelectorAll(".pane:is(.on, .out)").length, running: document.getAnimations().length };
    });
    expect(seen).toEqual({ arc: 100, selected: true, panes: 1, running: 0 });
  });

test("ten rapid tab clicks end on the last pane with one visible pane and nothing animating", async ({ page }) => {
  await page.goto("/index.html#mock");
  const order = ["Network", "Processes", "Tools", "Overview", "Network", "Processes", "Tools", "Overview", "Network", "Overview"];
  for (const name of order) await page.getByRole("tab", { name }).click({ force: true, timeout: 2000 });
  await expect(page.getByRole("tab", { name: "Overview" })).toHaveAttribute("aria-selected", "true");
  await expect(page.locator(".pane.on")).toHaveCount(1);
  await expect(page.locator("#p-ov")).toHaveClass(/\bon\b/);
  await expect.poll(() => page.evaluate(() => document.getAnimations().filter((a) => a.playState === "running" && a.effect.getComputedTiming().iterations !== Infinity).length)).toBe(0);
});

// The page you leave fades off the top of the new one: it may not move, reflow or take a click on its way out,
// and the new one is there in full from the first frame. From 720 px the panes have columns and the Overview scrolls with `main`.
for (const width of [440, 640, 760, 900]) test(`the tab you leave fades in place at ${width} px`, async ({ page }) => {
  await page.setViewportSize({ width, height: 640 });
  await page.addInitScript(() => localStorage.setItem("bw-view", "detailed"));
  await page.goto("/index.html#mock");
  await page.addStyleTag({ content: "html.mock #root { padding: 0 } html.mock .app { width: 100%; max-height: none }" }); // the demo's frame is 440 px wide
  await expect(page.locator("#p-ov .card").first()).toBeVisible();
  const seen = await page.evaluate(() => {
    const places = (pane) => [...pane.children].filter((n) => n.offsetParent).map((n) => { const b = n.getBoundingClientRect(); return [b.x, b.y, b.width].map(Math.round).join(); }).join(" ");
    return [["ov", "net"], ["net", "tools"], ["tools", "ov"], ["ov", "proc"], ["proc", "ov"]].map(([from, to]) => {
      const old = document.querySelector("#p-" + from), next = document.querySelector("#p-" + to);
      old.scrollTop = 90; old.parentElement.scrollTop = 90;
      const before = places(old); document.querySelector(`#tabs [data-t="${to}"]`).click();
      return { from, stays: places(old) === before && before.length > 0, away: old.inert && getComputedStyle(old).pointerEvents === "none", there: next.offsetHeight > 100 && getComputedStyle(next).opacity === "1" };
    });
  });
  for (const x of seen) expect(x).toEqual({ from: x.from, stays: true, away: true, there: true });
  await expect(page.locator(".pane.out")).toHaveCount(0);
  expect(await page.evaluate(() => [...document.querySelectorAll(".pane")].filter((n) => n.inert || n.hasAttribute("aria-hidden") || n.style.transform).length)).toBe(0);
});

test("the Settings section you leave fades over the next one, out of reach, and is gone afterwards", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await expect(page.locator(".content .group .set").first()).toBeVisible();
  const seen = await page.evaluate(() => {
    document.querySelector(".nav[data-id=alerts]").click();
    const [now, old] = document.querySelectorAll(".content"), box = (n) => JSON.stringify(n.getBoundingClientRect());
    return { title: now.querySelector("h1").textContent, opacity: getComputedStyle(now).opacity, old: old.className, inert: old.inert, covers: box(now) === box(old) };
  });
  expect(seen).toEqual({ title: "Alerts", opacity: "1", old: "content out", inert: true, covers: true });
  await expect(page.locator(".content")).toHaveCount(1);
});

test("a section picked right after clearing the Settings search is not drawn again by it", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("searchbox", { name: "Search settings" }).fill("dock");
  await expect(page.getByRole("heading", { name: "Search", exact: true })).toBeVisible();
  const kept = await page.evaluate(async () => {
    const find = document.querySelector(".side-find"); find.value = ""; find.dispatchEvent(new Event("input", { bubbles: true }));
    document.querySelector(".nav[data-id=about]").click();
    const title = document.querySelector(".content:not(.out) h1"); await new Promise((r) => setTimeout(r, 400));
    return title.isConnected && title.textContent;
  });
  expect(kept).toBe("About");
});

// The page is painted on the CPU (ui.rs turns accelerated drawing off), where a blurred shadow or a filter is worked out
// again on every repaint. They were most of the cost of a tab switch and of scrolling: only what floats over a page has one.
test("no tab and no Settings section has a blurred shadow or a filter", async ({ page }) => {
  const costly = (root) => page.evaluate((root) => {
    const bad = new Set(), blurred = (v) => v !== "none" && v.split(/,(?![^(]*\))/).some((one) => parseFloat(one.match(/-?[\d.]+px/g)[2]) > 0);
    for (const n of document.querySelectorAll(root)) for (const part of [null, "::before", "::after"]) {
      const c = getComputedStyle(n, part);
      if (part && c.content === "none") continue;
      if (blurred(c.boxShadow) || c.filter !== "none" || (c.backdropFilter || c.webkitBackdropFilter || "none") !== "none" || c.textShadow !== "none") bad.add(`${n.tagName} ${n.className}${part || ""}`);
    }
    return [...bad];
  }, root);
  for (const view of ["simple", "detailed"]) {
    await page.goto("/index.html#mock");
    await page.evaluate((v) => localStorage.setItem("bw-view", v), view); await page.reload();
    for (const tab of ["Overview", "Network", "Processes", "Tools"]) {
      await page.getByRole("tab", { name: tab }).click();
      expect(await costly("main, main *, .hd *, .seg *, .ft *"), `${tab}, ${view}`).toEqual([]);
    }
  }
  const settings = await page.context().newPage(); // a hash-only goto would keep the popover
  await settings.goto("/index.html#mock-settings");
  await settings.locator(".advsw .sw").check();
  page = settings;
  const ids = await page.locator(".nav[data-id]").evaluateAll((l) => l.map((n) => n.dataset.id));
  expect(ids.length).toBeGreaterThan(14);
  for (const id of ids) {
    await page.locator(`.nav[data-id="${id}"]`).click();
    expect(await costly(".side, .side *, .content, .content *"), id).toEqual([]);
  }
});

test("new numbers wait for a pause in scrolling, but never for long", async ({ page }) => {
  await page.clock.install();
  await page.goto("/index.html#mock");
  await page.clock.runFor(3000);
  await page.evaluate(() => { window.__writes = 0; new MutationObserver((l) => (window.__writes += l.length)).observe(document.querySelector("#p-ov"), { subtree: true, childList: true, characterData: true, attributes: true }); });
  const writes = async (ms, scrolling) => {
    await page.evaluate(() => (window.__writes = 0));
    for (let t = 0; t < ms; t += 50) { if (scrolling) await page.evaluate(() => document.querySelector("#p-ov").dispatchEvent(new Event("scroll"))); await page.clock.runFor(50); }
    return page.evaluate(() => window.__writes);
  };
  expect(await writes(2000, false)).toBeGreaterThan(0);
  expect(await writes(1300, true)).toBe(0);
  expect(await writes(2000, true)).toBeGreaterThan(0); // steady scrolling: 1.5 s late at most
  await writes(300, true);
  expect(await writes(1200, false)).toBeGreaterThan(0);
});

test("the Processes tab shows its cards before the first sample is in", async ({ page }) => {
  await answers(page, () => { window.__own = { procs: () => new Promise(() => {}) }; });
  await page.goto("/index.html#mock");
  await page.getByRole("tab", { name: "Processes" }).click();
  for (const title of ["Top CPU", "Top memory", "Top disk activity"]) await expect(page.locator("#p-proc .card", { hasText: title })).toContainText("Measuring…");
});

test("scrolling the Overview keeps its scroll height", async ({ page }) => {
  await page.setViewportSize({ width: 420, height: 560 });
  await page.addInitScript(() => localStorage.setItem("bw-view", "detailed"));
  await page.goto("/index.html#mock");
  const heights = [];
  for (let i = 0; i < 12; i++) {
    heights.push(await page.evaluate(() => { const p = document.getElementById("p-ov"); p.scrollTop += 90; return p.scrollHeight; }));
    await page.waitForTimeout(40);
  }
  expect(Math.max(...heights) - Math.min(...heights)).toBeLessThanOrEqual(1);
});

test("hovering an Overview tile does not move it", async ({ page }) => {
  await page.setViewportSize({ width: 420, height: 720 });
  await page.addInitScript(() => localStorage.setItem("bw-view", "simple"));
  await page.goto("/index.html#mock");
  const tile = page.locator("#p-ov .tiles > .tile").first();
  await expect(tile).toBeVisible();
  const before = await tile.boundingBox();
  await tile.hover();
  await page.waitForTimeout(250);
  const after = await tile.boundingBox();
  expect(after.y).toBeCloseTo(before.y, 1);
  expect(after.x).toBeCloseTo(before.x, 1);
});

// A window that was never shown runs no animation frames, so both pages must be complete by the time they
// ask to be shown; anything drawn later jumps in while the user is already looking.
for (const [view, hash, ready] of [["dashboard", "#mock", ".pane.on .card .big, .pane.on .tile .v, .pane.on .qbtn"], ["settings", "#mock-settings", ".content .group .set"]]) {
  test(`the ${view} window shows only once its content is there`, async ({ page }) => {
    await page.addInitScript((sel) => {
      window.requestAnimationFrame = () => 0;
      let t; Object.defineProperty(window, "__TAURI__", { configurable: true, get: () => t, set: (v) => {
        const inner = v.core.invoke;
        v.core.invoke = async (name, a) => {
          if (name === "popover_ready") { window.__atShow ??= { rows: document.querySelectorAll(sel).length, host: document.querySelector("#sub")?.textContent }; return null; }
          if (a?.cmd === "running_apps" || a?.cmd === "dash") await new Promise((r) => setTimeout(r, 80)); // as slow as on a real Mac
          return inner(name, a);
        };
        t = v;
      } });
    }, ready);
    await page.goto("/index.html" + hash);
    await expect.poll(() => page.evaluate(() => window.__atShow?.rows ?? -1)).toBeGreaterThan(0);
    if (view === "dashboard") expect(await page.evaluate(() => window.__atShow.host)).toBe("MacBook-Pro");
  });
}

// ---- Own answers in front of the demo backend: `setup` fills `window.__own` in the page, one function
// `(args, next) => answer` per command, before the app starts. Every command is noted in `window.__cmds`.
async function answers(page, setup) {
  if (setup) await page.addInitScript(setup);
  await page.addInitScript(() => {
    window.__cmds = [];
    let t; Object.defineProperty(window, "__TAURI__", { configurable: true, get: () => t, set: (v) => {
      const inner = v.core.invoke;
      v.core.invoke = async (name, a) => {
        const cmd = (a && a.cmd) || name, own = (window.__own || {})[cmd], next = () => inner(name, a);
        window.__cmds.push(cmd);
        return own ? own((a && a.args) || {}, next) : next();
      };
      t = v;
    } });
  });
}
const rpcIn = (page) => (cmd, args) => page.evaluate(([c, a]) => window.__TAURI__.core.invoke("rpc", { cmd: c, args: a }), [cmd, args]);

test("Settings starts loading once the pointer rests on its button", async ({ page }) => {
  await answers(page);
  await page.goto("/index.html#mock");
  const button = page.locator("#b-set"), count = (cmd) => page.evaluate((c) => window.__cmds.filter((x) => x === c).length, cmd);
  await button.dispatchEvent("pointerenter"); await button.dispatchEvent("pointerleave");
  await page.waitForTimeout(150);
  expect(await count("settings_soon"), "a pointer that only passes by").toBe(0);
  await button.dispatchEvent("pointerenter");
  await expect.poll(() => count("settings_soon")).toBe(1);
  expect(await count("open_settings"), "nothing opens without a click").toBe(0);
  await button.click();
  expect(await count("open_settings")).toBe(1);
});

test("a Settings window that was started early opens on the section of the click", async ({ page }) => {
  await answers(page);
  await page.goto("/index.html#mock-settings");
  const reopen = (id) => page.evaluate((s) => { window.__cmds.length = 0; window.__reopen(s); return window.__cmds.includes("popover_ready"); }, id);
  await expect(page.locator(".content h1")).toHaveText("General");
  expect(await reopen("awake")).toBe(true);
  await expect(page.locator('.nav[data-id="awake"]')).toHaveAttribute("aria-current", "page");
  expect(await reopen("backup")).toBe(true);
  await expect(page.locator('.nav[data-id="about"]')).toHaveAttribute("aria-current", "page");
  expect(await reopen("")).toBe(true);
  await expect(page.locator('.nav[data-id="about"]')).toHaveAttribute("aria-current", "page");
});

test("the open Settings window keeps what the menu bar and the CLI changed", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const rpc = rpcIn(page);
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("button", { name: "Alerts about this Mac" }).click();
  await expect(page.getByRole("checkbox", { name: "Memory pressure critical" })).toBeChecked();
  // Elsewhere: monitoring is paused, a threshold moves, a module joins the bar and a countdown goes.
  const other = await rpc("settings_get");
  other.paused = true; other.alerts.cpu_pct = 77; other.bar = ["batt", ...other.bar]; other.countdowns = [];
  await rpc("settings_set", { settings: other });
  await page.getByRole("checkbox", { name: "Memory pressure critical" }).click();
  await expect.poll(async () => (await rpc("settings_get")).alerts.mem_critical).toBe(false);
  const after = await rpc("settings_get");
  expect(after).toEqual({ ...other, alerts: { ...other.alerts, mem_critical: false } });
});

test("Settings shows a change made elsewhere when it comes back to the front", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const rpc = rpcIn(page);
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("button", { name: "Alerts about this Mac" }).click();
  const box = page.getByRole("checkbox", { name: "Memory pressure critical" });
  await expect(box).toBeChecked();
  const other = await rpc("settings_get"); other.alerts.mem_critical = false;
  await rpc("settings_set", { settings: other });
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(box).not.toBeChecked();
});

test("a new empty row stays while other settings are saved, although the app drops it", async ({ page }) => {
  await answers(page, () => {
    window.__own = { settings_set: async (args, next) => { args.settings.webhooks = args.settings.webhooks.filter((w) => w.url); return next(); } };
  });
  await page.goto("/index.html#mock-settings");
  const rpc = rpcIn(page);
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("button", { name: "Alerts about this Mac" }).click();
  await page.getByRole("button", { name: "Webhooks" }).click();
  await page.getByRole("button", { name: "Add webhook" }).click();
  const second = page.getByRole("textbox", { name: "Webhook 2 URL" });
  await expect(second).toHaveValue("");
  for (const on of [false, true]) {
    await page.getByRole("checkbox", { name: "Memory pressure critical" }).click();
    await expect.poll(async () => (await rpc("settings_get")).alerts.mem_critical).toBe(on);
  }
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await second.fill("https://example.com/second"); await second.blur();
  await expect.poll(async () => (await rpc("settings_get")).webhooks.map((w) => w.url)).toEqual(["https://example.com/hook", "https://example.com/second"]);
});

test("Settings › Alerts opens the choices with the main switch, and a limit is a switch with a number", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="alerts"]').click();
  const alerts = async () => (await rpcIn(page)("settings_get")).alerts;
  const cpu = page.getByRole("checkbox", { name: "CPU above" }), at = page.getByRole("spinbutton", { name: "CPU above limit" });
  await expect(page.getByText(/^Alerts are off\./)).toBeVisible();
  await expect(cpu).toBeHidden();
  await page.getByRole("checkbox", { name: "Enable alerts" }).check();
  await expect(page.getByText(/^Alerts are off\./)).toBeHidden();
  await expect(cpu).toBeChecked();
  // Off is still stored as 0, and switching it on again brings the number back.
  await at.fill("75"); await at.blur();
  await expect.poll(async () => (await alerts()).cpu_pct).toBe(75);
  await cpu.uncheck();
  await expect(at).toBeHidden();
  await expect.poll(async () => (await alerts()).cpu_pct).toBe(0);
  await cpu.check();
  await expect(at).toHaveValue("75");
  await expect.poll(async () => (await alerts()).cpu_pct).toBe(75);
  // One that is off by default starts from a sensible number.
  await page.getByRole("checkbox", { name: "Average ping above" }).check();
  await expect.poll(async () => (await alerts()).ping_ms).toBe(200);
});

test("the rule form asks only for what the action needs", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="alerts"]').click();
  await page.getByRole("button", { name: "Automation rules" }).click();
  const action = page.getByRole("combobox", { name: "Rule action" }), arg = page.getByRole("textbox", { name: "Rule argument" }), allow = page.getByRole("checkbox", { name: "Allow this rule to run a command" });
  await expect(arg).toBeHidden(); await expect(allow).toBeHidden();
  await action.selectOption("command");
  await expect(arg).toBeVisible(); await allow.check();
  await arg.fill("say hello");
  // Another action does not keep the command or its permission.
  await action.selectOption("charge_limit");
  const pick = page.getByRole("combobox", { name: "Rule choice" });
  await expect(arg).toBeHidden(); await expect(allow).toBeHidden();
  await action.selectOption("command"); await expect(allow).not.toBeChecked(); await expect(arg).toHaveValue(""); await expect(pick).toBeHidden();
  await action.selectOption("charge_limit");
  await pick.selectOption("80");
  await page.getByRole("button", { name: "Add rule" }).click();
  await expect(page.getByText("When CPU use is above 90% for 60 s: set the charge limit (80%)")).toBeVisible();
  // Each reading starts from a sensible number, and one that was typed stays.
  const metric = page.getByRole("combobox", { name: "Rule metric" }), value = page.getByRole("spinbutton", { name: "Rule value" });
  await metric.selectOption("battery"); await expect(value).toHaveValue("20"); await expect(page.getByRole("combobox", { name: "Comparison" })).toHaveValue("<");
  await metric.selectOption("swap"); await expect(value).toHaveValue("4");
  await value.fill("1.5"); await metric.selectOption("down"); await expect(value).toHaveValue("1.5");
  await action.selectOption("mode"); await pick.selectOption({ label: "Battery Saver" });
  await page.getByRole("button", { name: "Add rule" }).click();
  await expect(page.getByText("When download speed is above 1.5 MB/s for 60 s: switch the mode (Battery Saver)")).toBeVisible();
});

test("the rule form says what is missing", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("button", { name: "Automation rules" }).click();
  await page.getByRole("button", { name: "Add template" }).click();
  await expect(page.getByText("Choose a template first.")).toBeVisible();
  await page.getByRole("spinbutton", { name: "Rule value" }).fill("");
  await page.getByRole("button", { name: "Add rule" }).click();
  await expect(page.getByText("Enter a number for the value and a hold time in seconds.")).toBeVisible();
  // A later answer is no error any more.
  await page.getByRole("button", { name: /Check now/ }).click();
  await expect(page.locator(".msg:not(.err)", { hasText: /would fire/i })).toBeVisible();
});

test("the power bank limits can be set before the mode is on", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("bw-adv", "1"));
  await page.goto("/index.html#mock-settings");
  await page.locator(".nav", { hasText: "Power bank" }).click();
  await expect(page.getByRole("checkbox", { name: "Power bank mode" })).not.toBeChecked();
  const kids = page.locator(".group .set input:not([aria-label='Power bank mode'])");
  expect(await kids.count()).toBeGreaterThan(3);
  expect(await kids.evaluateAll((l) => l.filter((i) => i.disabled).length)).toBe(0);
});

test("the days and the repeat of the power schedule agree", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("bw-adv", "1"));
  await page.goto("/index.html#mock-settings");
  const saved = async () => (await rpcIn(page)("settings_get")).schedule.repeat;
  await page.locator(".nav", { hasText: "Schedule" }).click();
  const repeat = page.getByRole("combobox", { name: "Repeat" }), day = (d) => page.locator(".mods label", { hasText: new RegExp(`^${d}$`) }).locator("input");
  await expect(repeat).toHaveValue("daily");
  await day("Tue").check(); await day("Mon").check();
  await expect(repeat).toHaveValue("days");
  await expect.poll(saved).toBe("mon,tue");
  await repeat.selectOption("weekdays");
  await expect(day("Mon")).not.toBeChecked();
  await expect.poll(saved).toBe("weekdays");
  await day("Sun").check(); await expect(repeat).toHaveValue("days");
  await day("Sun").uncheck(); await expect(repeat).toHaveValue("daily");
  await expect.poll(saved).toBe("daily");
});

test("Escape closes the open sheet, not the window, also when the focus has left it", async ({ page }) => {
  await answers(page);
  await page.goto("/index.html#mock");
  await page.keyboard.press("Meta+k");
  await expect(page.getByRole("combobox", { name: "Search commands" })).toBeFocused();
  await page.evaluate(() => document.activeElement.blur());
  await page.keyboard.press("Escape");
  await expect(page.locator(".cmdk")).toHaveCount(0);
  expect(await page.evaluate(() => window.__cmds.includes("close_window"))).toBe(false);
  await page.keyboard.press("Escape");
  await expect.poll(() => page.evaluate(() => window.__cmds.includes("close_window"))).toBe(true);
});

test("the palette opens the keyboard shortcuts, and coming back finds no sheet open", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.keyboard.press("Meta+k");
  const cmd = page.getByRole("combobox", { name: "Search commands" });
  await cmd.fill("keyboard shortcuts"); await cmd.press("Enter");
  await expect(page.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeVisible();
  await page.evaluate(() => window.__reopen());
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("dragging a tile does not open its details", async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 2200 });
  await page.addInitScript(() => { localStorage.setItem("bw-view", "simple"); localStorage.setItem("bw-tiles", "cpu,mem"); });
  await page.goto("/index.html#mock");
  // The last one, a little to the right: it stays where it is, so the browser still calls it a click.
  const tile = page.locator("#p-ov .tiles .tile").last();
  await expect(tile).toBeVisible();
  const b = await tile.boundingBox();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2); await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2 + 12, b.y + b.height / 2, { steps: 5 });
  await page.mouse.up();
  await page.waitForTimeout(200);
  await expect(page.locator(".ov-pop")).toBeHidden();
  await tile.click();
  await expect(page.locator(".ov-pop")).toBeVisible();
});

test("open details follow the readings, also of a card that is off", async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 1200 });
  await answers(page, () => {
    localStorage.setItem("bw-view", "simple"); localStorage.setItem("bw-tiles", "cpu,mem"); localStorage.setItem("bw-cards", "cpu,mem");
    window.__own = { dash: async (args, next) => { const d = await next(); d.snap.uptime = window.testUptime || 3600; if (window.testCpu != null) d.snap.cpu = window.testCpu; return d; } };
  });
  await page.goto("/index.html#mock");
  await page.locator('#p-ov .tile[data-id="cpu"]').click();
  const big = page.locator(".ov-pop-big");
  for (const v of [12, 87]) { await page.evaluate((n) => (window.testCpu = n), v); await expect(big).toContainText(String(v)); }
});

test("a status chip keeps its own look beside the plugin store's filter chips", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  const look = (l) => l.evaluate((n) => { const s = getComputedStyle(n); return [s.cursor, s.fontSize]; });
  expect(await look(page.locator(".store-chips .chip").first())).toEqual(["pointer", "12px"]);
  await page.locator(".nav", { hasText: "General" }).click();
  expect((await look(page.locator("#permissions .chip, .set .chip").first()))[0]).not.toBe("pointer");
});

test("the core groups carry the names macOS gives them", async ({ page }) => {
  await answers(page, () => {
    window.__own = { dash: async (a, next) => { const d = await next(); d.snap.core_names = ["Super", "Performance"]; return d; } };
  });
  await page.goto("/index.html#mock");
  await expect(page.locator(".coregroup small").first()).toHaveText(/^Performance · 4/);
  await expect(page.locator(".coregroup small").last()).toHaveText(/^Super · 10/);
});

test("process rows and their open actions survive a new ranking", async ({ page }) => {
  await answers(page, () => {
    window.__own = { procs: async (args, next) => { const p = await next(); if (window.testFlip) p.cpu.reverse().forEach((r, i) => (r.cpu = 90 - i * 20)); return p; } };
  });
  await page.goto("/index.html#mock-proc");
  await page.getByRole("button", { name: "More actions for Xcode" }).first().click();
  const stop = page.locator("#p-proc").getByRole("button", { name: "Terminate" }).first();
  await expect(stop).toBeVisible();
  const row = await page.locator("#proc-live .proc-row", { hasText: "Xcode" }).first().elementHandle();
  const first = () => page.locator("#proc-live .proc-row").first().innerText();
  expect(await first()).toContain("WindowServer");
  await page.evaluate(() => (window.testFlip = true));
  await expect.poll(first).toContain("kernel_task");
  expect(await row.evaluate((n) => n.isConnected)).toBe(true);
  await expect(stop).toBeVisible();
});

test("the VPN card names the tunnel's interface once", async ({ page }) => {
  await page.addInitScript(() => { localStorage.setItem("bw-view", "detailed"); localStorage.setItem("bw-cards", "none"); });
  await page.goto("/index.html#mock");
  const card = page.locator('#p-ov > .card[data-order-id="vpn"]');
  await expect(card).toContainText("ProtonVPN");
  expect((await card.innerText()).match(/utun4/g)).toHaveLength(1);
});

test("selecting text in a dialog and letting go outside does not close it", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "Folders & layouts", exact: true }).click(); // folded until opened
  await page.getByRole("button", { name: "New folder" }).click();
  const field = page.getByRole("dialog", { name: "Folder name" }).getByRole("textbox", { name: "Folder name" });
  await field.fill("Work");
  const b = await field.boundingBox();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2); await page.mouse.down();
  await page.mouse.move(4, 4, { steps: 4 }); await page.mouse.up();
  await expect(field).toHaveValue("Work");
  await page.mouse.click(4, 4);
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("emptying a readable plugin field clears it, a secret left empty stays", async ({ page }) => {
  await answers(page, () => { window.__own = { plugin_set_env: (args) => { window.testEnv = args; return null; } }; });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  const card = page.locator(".plugin-card", { hasText: "Humanizer" });
  await card.locator(".plugin-env > summary").click();
  await card.getByLabel("Tone", { exact: true }).fill("");
  await card.getByRole("button", { name: "Save settings" }).click();
  await expect.poll(() => page.evaluate(() => window.testEnv)).toEqual({ id: "humanizer", values: { HUMANIZER_TONE: null } });
});

test("Battery insights shows once it is ticked", async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 2400 });
  await page.addInitScript(() => { localStorage.setItem("bw-view", "detailed"); localStorage.setItem("bw-cards", "none"); });
  await page.goto("/index.html#mock");
  const c = page.locator('#p-ov > .card[data-order-id="battin"]');
  await expect(c).toBeVisible();
  await expect(c).toContainText("Charging");
});

test("actions that answer nothing are no failure", async ({ page }) => {
  await answers(page, () => { window.__own = { startup_items: () => [{ name: "com.example.agent", kind: "Agent", path: "/Library/LaunchAgents/com.example.agent.plist", enabled: true }], open_login_settings: () => null, reveal_path: () => (window.testFail ? { __error: "no such file" } : null) }; });
  await page.goto("/index.html#mock-tools");
  const c = page.locator("#p-tools .card").filter({ has: page.locator(".ct", { hasText: "Starts at login" }) });
  await c.getByRole("button", { name: "List launch agents" }).click();
  await c.getByRole("button", { name: "Reveal" }).click();
  await c.getByRole("button", { name: "Login Items settings" }).click();
  await expect.poll(() => page.evaluate(() => ["reveal_path", "open_login_settings"].every((n) => window.__cmds.includes(n)))).toBe(true);
  await expect(page.locator("#toast-alert")).toHaveText("");
  await page.evaluate(() => (window.testFail = true));
  await c.getByRole("button", { name: "Reveal" }).click();
  await expect(page.locator("#toast-alert")).toHaveText("no such file");
});

test("a scratchpad that could not be read is not replaced", async ({ page }) => {
  await answers(page, () => { window.__own = { scratchpad_get: (args, next) => (window.testRead ? next() : { __error: "the disk is busy" }) }; });
  await page.goto("/index.html#mock-tools");
  const note = page.getByRole("textbox", { name: "Scratchpad" });
  await expect(note).not.toBeEditable();
  await page.evaluate(() => (window.testRead = true));
  await page.getByRole("tab", { name: "Overview" }).click(); await page.getByRole("tab", { name: "Tools" }).click();
  await expect(note).toBeEditable();
  await expect(note).toHaveValue("Cellar keys are in the blue tin.");
  await note.fill("Moved to the red tin."); await note.blur();
  await expect.poll(() => rpcIn(page)("scratchpad_get")).toBe("Moved to the red tin.");
});

test("Windows and Linux leave out what needs macOS and use Ctrl", async ({ page }) => {
  await answers(page, () => {
    const platform = { native: false, os: "linux", tray_hosting: true, system_stats: true, sensors: true, battery: true, wifi: true, icon_hiding: false, keep_awake: true, call_audio_triggers: false, charge_limit: false, lid_action: false, scheduled_power: false };
    window.__own = {}; for (const c of ["dash", "ctx"]) window.__own[c] = async (args, next) => { const d = await next(); return d && typeof d === "object" ? { ...d, platform } : d; };
  });
  await page.goto("/index.html#mock");
  await expect(page.locator("#platform-note")).toContainText("on Linux");
  // The note is read once: it stays away until it has something else to say.
  await page.getByRole("button", { name: "Got it" }).click();
  await expect(page.locator("#platform-note")).toHaveCount(0);
  await page.reload();
  await expect(page.locator("#p-ov .card").first()).toBeVisible();
  await expect(page.locator("#platform-note")).toHaveCount(0);
  await page.keyboard.press("Control+4");
  await expect(page.getByRole("tab", { name: "Tools" })).toHaveAttribute("aria-selected", "true");
  for (const name of ["Starts at login", "Charge limit", "Lid action"]) await expect(page.locator("#p-tools .card").filter({ has: page.locator(".ct", { hasText: name }) })).toBeHidden();
  await page.keyboard.press("Control+k");
  const cmd = page.getByRole("combobox", { name: "Search commands" });
  await expect(page.locator(".cmdk-i", { hasText: "Overview" }).locator("kbd").first()).toHaveText("Ctrl+1");
  await cmd.fill("speed test");
  await expect(page.locator(".cmdk-i", { hasText: "Run a speed test" })).toHaveCount(0);
  for (const c of ["top_net", "net_mon", "now_playing", "dns_info", "sys_toggles", "charge_get", "lid_status"]) expect(await page.evaluate((n) => window.__cmds.includes(n), c), c).toBe(false);
});

test("Linux shows what a media player plays", async ({ page }) => {
  await answers(page, () => {
    const platform = { native: false, os: "linux", system_stats: true, battery: true, wifi: true, media_controls: true, icon_hiding: false, keep_awake: true, charge_limit: false, lid_action: false };
    window.__own = { media: () => null, now_playing: () => ({ app: "Test Player", state: "paused", track: "A Song", artist: "Someone" }) };
    for (const c of ["dash", "ctx"]) window.__own[c] = async (args, next) => { const d = await next(); return d && typeof d === "object" ? { ...d, platform } : d; };
  });
  await page.goto("/index.html#mock");
  await expect(page.locator("#platform-note")).not.toContainText("media controls");
  await page.getByRole("tab", { name: "Tools" }).click();
  const card = page.locator("#p-tools .card").filter({ has: page.locator(".ct", { hasText: "Now playing" }) });
  await expect(card).toContainText("Someone · Test Player · paused");
  await card.getByRole("button", { name: "Play or pause" }).click();
  await expect.poll(() => page.evaluate(() => window.__cmds.includes("media"))).toBe(true);
});

test("the welcome page on Linux speaks of the tray and how to open the dashboard from it", async ({ page }) => {
  await onLinux(page);
  await page.goto("/index.html#mock-welcome");
  await expect(page.getByText("Then pick Open Dashboard from its menu.")).toBeVisible();
  await expect(page.getByText("The order, the look and more readings are in Tray.")).toBeVisible();
  await expect(page.locator(".content").getByText(/menu bar/i).filter({ visible: true })).toHaveCount(0);
});

test("Linux offers sleep, but not for the display alone", async ({ page }) => {
  await onLinux(page);
  await page.goto("/index.html#mock-tools");
  const power = page.locator("#p-tools .card").filter({ has: page.locator(".ct", { hasText: /^Power$/ }) });
  await expect(power.getByRole("button", { name: "Sleep computer" })).toBeVisible();
  await expect(power.getByRole("button", { name: "Sleep display" })).toBeHidden();
  await power.getByRole("button", { name: "Sleep computer" }).click();
  await expect(page.getByRole("dialog")).toContainText("Sleep the computer now?");
  await page.goto("/index.html#mock-settings");
  await page.reload();
  await page.getByRole("searchbox").fill("timed session ends");
  const ends = page.locator(".set", { hasText: "When a timed session ends" }).locator("select");
  await expect(ends.locator("option")).toHaveText(["Do nothing", "Sleep the computer"]);
});

for (const traffic of [true, false]) test(`Linux ${traffic ? "with" : "without"} a traffic reading ${traffic ? "lists" : "leaves out"} the apps on the network`, async ({ page }) => {
  await page.addInitScript((traffic) => { window.__traffic = traffic; }, traffic);
  await answers(page, () => {
    const platform = { native: false, os: "linux", system_stats: true, battery: true, wifi: true, app_traffic: window.__traffic, icon_hiding: false, keep_awake: true, call_audio_triggers: false, charge_limit: false, lid_action: false };
    window.__own = {}; for (const c of ["dash", "ctx"]) window.__own[c] = async (args, next) => { const d = await next(); return d && typeof d === "object" ? { ...d, platform } : d; };
  });
  await page.goto("/index.html#mock");
  await expect(page.locator("#platform-note")).toContainText("Not available yet");
  if (traffic) await expect(page.locator("#platform-note")).not.toContainText("per-app network traffic");
  else await expect(page.locator("#platform-note")).toContainText("per-app network traffic");
  await page.getByRole("tab", { name: "Network" }).click();
  const byApp = page.locator("#p-net .card").filter({ has: page.locator(".ct", { hasText: "Network by app" }) });
  if (traffic) {
    await expect(byApp).toBeVisible();
    await expect(byApp).toContainText("HTTP/3");
  } else await expect(byApp).toBeHidden();
  await expect.poll(() => page.evaluate(() => window.__cmds.includes("net_mon"))).toBe(traffic);
  await page.goto("/index.html#mock-settings");
  await page.reload();
  await page.getByRole("searchbox").fill("per app");
  const row = page.locator(".set", { hasText: "Data usage per app" });
  if (traffic) await expect(row).toBeVisible();
  else await expect(row).toBeHidden();
});

for (const os of ["windows", "linux"]) test(`the Wi-Fi card on ${os} shows the reading and never speaks of macOS`, async ({ page }) => {
  await page.addInitScript((os) => { window.__os = os; }, os);
  await answers(page, () => {
    localStorage.setItem("bw-cards", ",");
    const platform = { native: false, os: window.__os, system_stats: true, battery: true, wifi: true, bluetooth: false, icon_hiding: false, keep_awake: true, call_audio_triggers: false, charge_limit: false, lid_action: false, scheduled_power: false };
    const wifi = { on: true, ssid: "Home", rssi: -58, noise: 0, tx_rate: 0, channel: 44, band: 5, name_access: "allowed", bssid: null, phy: "" };
    window.__own = {
      dash: async (args, next) => { const d = await next(); return { ...d, platform, snap: { ...d.snap, wifi: window.__idle ? { ...wifi, ssid: null, rssi: 0, channel: 0 } : wifi } }; },
      wifi_scan: async (args, next) => ({ ...(await next()), name_access: "allowed" }),
    };
  });
  await page.goto("/index.html#mock");
  const card = page.locator('section[data-m="wifi"]');
  await expect(card.getByText("Home", { exact: true })).toBeVisible();
  // Customize offers what this platform can read, each with its own tick.
  await page.getByRole("button", { name: "Customize", exact: true }).click();
  const cards = page.locator(".ov-custom .mods").last();
  for (const name of ["Bluetooth", "Time Machine", "Audio output"]) await expect(cards.getByLabel(name)).toBeHidden();
  await expect(cards.getByLabel("Weather")).toBeChecked();
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await expect(card.getByText(/-58 dBm .*channel 44/)).toBeVisible();
  // Windows has no switch to offer; Linux has one.
  if (os === "windows") await expect(page.getByText("Off for")).toBeHidden(); else await expect(page.getByText("Off for")).toBeVisible();
  await page.getByRole("button", { name: "Scan nearby networks" }).click();
  await expect(page.getByText(/networks? found at/)).toBeVisible();
  await expect(card.getByText(/macOS|Location|Control Center/).filter({ visible: true })).toHaveCount(0);
  await page.evaluate(() => { window.__idle = true; });
  await expect(page.getByText("Pick a network in the system's network menu")).toBeVisible();
});

test("Linux offers the call and audio triggers it can read, and says what it misses", async ({ page }) => {
  await answers(page, () => {
    sessionStorage.setItem("bw-section", "awake");
    const platform = { native: false, os: "linux", wifi: true, bluetooth: true, icon_hiding: false, call_audio_triggers: true, fullscreen_trigger: false, charge_limit: false, lid_action: false };
    window.__own = { dash: async (args, next) => ({ ...(await next()), platform }) };
  });
  await page.goto("/index.html#mock-settings");
  await expect(page.getByText("While the microphone is in use. Bluetooth headsets are not seen")).toBeVisible();
  await expect(page.getByText("Full screen app")).toHaveCount(0);
  await page.locator(".set", { hasText: "While audio plays" }).locator("input").check();
  await expect.poll(async () => (await rpcIn(page)("settings_get")).awake.audio).toBe(true);
});

test("the System insights heading shows only with its card", async ({ page }) => {
  await answers(page, () => { window.__own = { dash: async (args, next) => ({ ...(await next()), insights: !!window.__insights }) }; });
  await page.goto("/index.html#mock");
  await page.getByRole("tab", { name: "Tools" }).click();
  const heading = page.locator(".tsec > h2", { hasText: "System insights" });
  await expect(page.locator(".tsec > h2", { hasText: "Focus" })).toBeVisible();
  await expect(heading).toBeHidden();
  await page.evaluate(() => { window.__insights = true; });
  await expect(heading).toBeVisible();
});

test("Settings on Windows and Linux leaves out what needs macOS", async ({ page }) => {
  await answers(page, () => {
    localStorage.setItem("bw-adv", "1"); sessionStorage.setItem("bw-section", "hide");
    const platform = { native: false, os: "windows", wifi: false, bluetooth: false, icon_hiding: false, call_audio_triggers: false, fullscreen_trigger: false, charge_limit: false, lid_action: false };
    window.__own = { bar_fit: async (args, next) => ({ ...(await next()), unplaced: ["main"] }), dash: async (args, next) => ({ ...(await next()), platform }), update_check: () => ({ newer: true, latest: "v9.9.9", url: "https://example.com/v9.9.9" }) };
  });
  await page.goto("/index.html#mock-settings");
  await expect(page.locator(".nav", { hasText: "General" })).toBeVisible();
  for (const name of ["Hide icons", "Lid action", "Schedule", "Plugins", "Power bank"]) await expect(page.locator(".nav", { hasText: name })).toHaveCount(0);
  await page.locator(".nav", { hasText: "General" }).click();
  await expect(page.getByText("Pause monitoring")).toBeVisible();
  for (const text of ["Show in the Dock", "Install updates automatically", "Also copy screenshots to the clipboard"]) await expect(page.getByText(text)).toBeHidden();
  // The search finds none of it either, and Ctrl+F reaches it.
  await page.keyboard.press("Control+f");
  await expect(page.getByRole("searchbox", { name: /settings/i })).toBeFocused();
  await page.keyboard.type("dock");
  await expect(page.getByText("Show in the Dock")).toBeHidden();
  await page.getByRole("searchbox", { name: /settings/i }).fill("");
  // Triggers without a reader on this platform are left out, and nothing calls the computer a Mac.
  await page.locator(".nav", { hasText: "Keep awake" }).click();
  await expect(page.getByText("While these apps run")).toBeVisible();
  for (const name of ["During calls", "While audio plays", "Full screen app"]) await expect(page.getByText(name, { exact: true })).toHaveCount(0);
  await expect(page.getByText("Alt+Win+A starts or stops a session")).toBeVisible();
  await expect(page.getByText(/closed Mac/)).toHaveCount(0);
  await expect(page.getByText("On these Wi-Fi networks")).toHaveCount(0);
  await expect(page.getByText("While a Bluetooth device is connected")).toHaveCount(0);
  await expect(page.getByText("Keeps the computer awake while a coding agent")).toBeVisible();
  await expect(page.locator(".content .set:visible, .content .msg:visible").filter({ hasText: /\b(the|your|this) Mac\b/i })).toHaveCount(0);
  // No menu bar here: the section is named after the tray.
  await expect(page.locator(".nav", { hasText: "Menu bar" })).toHaveCount(0);
  await page.locator(".nav", { hasText: "Tray" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Tray" })).toBeVisible();
  await expect(page.locator(".mods2 .modrow", { hasText: "Copy stats" })).toHaveCount(1); // folded until opened
  for (const name of ["Lid action", "Power bank mode", "Scheduled power", "Numbers only"]) await expect(page.locator(".mods2 .modrow", { hasText: name })).toHaveCount(0);
  // Readings that only a Mac has are not offered as modules or cards.
  await expect(page.getByRole("button", { name: "Add Weather" })).toHaveCount(1);
  for (const name of ["Time Machine", "Reminders due", "Focus status", "Audio output", "Bluetooth batteries"]) await expect(page.getByRole("button", { name: "Add " + name })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Add Camera and mic" })).toHaveCount(1); // Windows has a reading for both
  await expect(page.getByText("when you point at the tray icon")).toBeVisible();
  for (const text of ["Numbers only", "One item per module", "Separator strength"]) await expect(page.locator(".set", { hasText: text }).filter({ visible: true })).toHaveCount(0);
  await expect(page.getByLabel("CPU style")).toBeHidden();
  await page.getByLabel("Tray icon").selectOption("cpu");
  await expect.poll(async () => (await rpcIn(page)("settings_get")).tray_number).toBe("cpu");
  await expect.poll(() => page.evaluate(() => window.__cmds.includes("bar_fit"))).toBe(true);
  await expect(page.getByText("No room right now")).toBeHidden();
  await page.locator(".nav", { hasText: "Dashboard" }).click();
  await expect(page.getByLabel("Countdowns")).toHaveCount(1);
  for (const name of ["Time Machine", "Calendar & Focus", "Audio output"]) await expect(page.getByLabel(name)).toHaveCount(0);
  // Updating itself needs the Mac app bundle: the download page is offered instead.
  await page.locator(".nav", { hasText: "About" }).click();
  await page.getByRole("button", { name: "Check for updates" }).click();
  await page.getByRole("button", { name: "Open the download page" }).click();
  await expect(page.getByRole("button", { name: "Install now" })).toHaveCount(0);
  expect(await page.evaluate(() => window.__cmds.includes("open_url"))).toBe(true);
});

test("moving a menu bar module with the keyboard keeps the focus on it", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Menu bar" }).click();
  const order = async () => (await rpcIn(page)("settings_get")).bar;
  const down = page.getByRole("button", { name: "Move CPU down" });
  await down.focus();
  await page.keyboard.press("Enter");
  await expect(down).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(down).toBeFocused();
  await expect.poll(order).toEqual(["mem", "ping", "cpu"]);
});

test("Settings › Menu bar lists what is in the bar, adds with one click and keeps the rest folded", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="menubar"]').click();
  const bar = async () => (await rpcIn(page)("settings_get")).bar;
  const names = page.locator("section.group", { has: page.getByRole("heading", { name: "In your menu bar" }) }).locator(".modrow .grow");
  await expect(names).toHaveText(["CPU", "Memory", "Ping"]);
  await expect(page.getByRole("textbox", { name: "CPU icon", exact: true })).toBeHidden();
  const fold = page.getByRole("button", { name: "Weather & Time Machine" }), place = page.getByRole("textbox", { name: "Weather location" });
  await expect(fold).toHaveAttribute("aria-expanded", "false");
  await expect(place).toBeHidden();
  // Adding the weather opens the options it needs.
  await page.getByRole("button", { name: /^Add Weather/ }).click();
  await expect(names).toHaveText(["CPU", "Memory", "Ping", /^Weather/]);
  await expect(place).toBeVisible();
  await page.getByRole("button", { name: "Remove Memory from the menu bar" }).click();
  await expect.poll(bar).toEqual(["cpu", "ping", "weather"]);
  await expect(page.getByRole("button", { name: "Add Memory" })).toBeVisible();
  await fold.click();
  await expect(place).toBeHidden();
  // Search shows folded settings in full.
  await page.getByRole("searchbox", { name: "Search settings" }).fill("weather location");
  await expect(place).toBeVisible();
});

test("a menu bar icon takes long symbol names and one emoji, and nothing else", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Menu bar" }).click();
  await page.getByRole("checkbox", { name: "Show advanced settings" }).check();
  const box = page.getByRole("textbox", { name: "CPU icon", exact: true }), saved = async () => (await rpcIn(page)("settings_get")).bar_icons.cpu;
  for (const good of ["externaldrive.badge.timemachine", "\u{1F469}\u200D\u{1F4BB}", "\u{1F1E9}\u{1F1EA}"]) { await box.fill(good); await box.blur(); await expect.poll(saved).toBe(good); }
  for (const bad of ["two words", "\u{1F600}\u{1F600}", "a/b"]) { await box.fill(bad); await box.blur(); await expect(box).toHaveValue("\u{1F1E9}\u{1F1EA}"); }
});

test("a row's Reset keeps the page where it was", async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 500 });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("button", { name: "Alerts about the network" }).click();
  const box = page.getByRole("checkbox", { name: "Captive portal", exact: false }).first();
  await box.scrollIntoViewIfNeeded(); await box.click();
  await expect.poll(async () => (await rpcIn(page)("settings_get")).alerts.captive).toBe(false);
  await page.getByRole("button", { name: "Menu bar" }).click(); await page.getByRole("button", { name: "Alerts", exact: true }).click();
  const reset = page.locator(".set", { has: box }).getByRole("button", { name: /^Reset/ });
  await reset.scrollIntoViewIfNeeded();
  expect(await page.locator(".content:not(.out)").evaluate((n) => n.scrollTop)).toBeGreaterThan(50);
  const y = async () => (await box.boundingBox()).y, before = await y();
  await reset.click();
  await expect(box).toBeChecked();
  await page.waitForTimeout(300); // lists that load on their own are back
  expect(Math.abs((await y()) - before)).toBeLessThan(5);
});

test("Tab stays inside the More themes sheet", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Appearance" }).click();
  await page.getByRole("button", { name: /^More themes/ }).click();
  const inSheet = () => page.evaluate(() => !!document.activeElement.closest(".theme-dlg"));
  await page.locator(".theme-dlg button").last().focus();
  await page.keyboard.press("Tab");
  expect(await inSheet()).toBe(true);
  await page.keyboard.press("Shift+Tab");
  expect(await inSheet()).toBe(true);
  await page.keyboard.press("Escape");
  await expect(page.locator(".theme-dlg")).toHaveCount(0);
});

test("a gallery theme installed earlier does not come back after another choice", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const theme = () => page.evaluate(() => localStorage.getItem("bw-theme"));
  const record = { id: "matcha", installed_at: 1 };
  await page.evaluate((r) => window.__applyInstalledTheme(r), record);
  expect(await theme()).toBe("matcha");
  await page.getByRole("button", { name: "Appearance" }).click();
  await page.getByRole("button", { name: "Reset section" }).click();
  await expect.poll(theme).not.toBe("matcha");
  await page.evaluate((r) => window.__applyInstalledTheme(r), record);
  expect(await theme()).not.toBe("matcha");
});

for (const hash of ["#mock", "#mock-net", "#mock-tools", "#mock-settings"]) test(`every corner is a squircle: ${hash}`, async ({ page }) => {
  await page.goto("/index.html" + hash);
  await expect(page.locator(hash === "#mock-settings" ? ".content .group" : ".pane.on .card").first()).toBeVisible();
  const seen = await page.evaluate(() => {
    const dots = ".status i, .hdot, .arow i, .legend i, .nav.changed, .sparkwrap .dot, .lights i, .snow i", out = { squircles: 0, round: [] };
    // Engines name the value differently: the keyword, or the superellipse it stands for.
    const squircle = (v) => v === "squircle" || v === "superellipse(2)";
    for (const e of document.querySelectorAll("body *")) for (const pseudo of [null, "::before", "::after"]) {
      const c = getComputedStyle(e, pseudo);
      if ((pseudo && c.content === "none") || !(parseFloat(c.borderTopLeftRadius) || parseFloat(c.borderBottomRightRadius)) || e.matches(dots)) continue;
      if (squircle(c.cornerTopLeftShape) && squircle(c.cornerBottomRightShape)) out.squircles++; else out.round.push((e.className || e.tagName) + (pseudo || "") + " " + c.cornerTopLeftShape);
    }
    const root = getComputedStyle(document.documentElement);
    return { ...out, sq: root.getPropertyValue("--sq").trim(), svg: document.querySelectorAll("rect[rx]").length };
  });
  expect(seen.round).toEqual([]);
  expect(seen.squircles).toBeGreaterThan(10);
  expect(seen.sq).toBe("1.8");
  expect(seen.svg).toBe(0); // icons are drawn with paths: corner-shape does not reach an SVG rect
});

const savedSettings = (page) => page.evaluate(() => window.__TAURI__.core.invoke("rpc", { cmd: "settings_get", args: {} }));

test("one shortcut records at a time, and leaving the section ends it", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  // WebKit does not focus a clicked button.
  await page.evaluate(() => document.addEventListener("mousedown", (e) => { if (e.target.closest("button")) e.preventDefault(); }, true));
  const nav = (id) => page.locator(`.nav[data-id="${id}"]`);
  await nav("keys").click();
  const recs = page.getByRole("button", { name: / shortcut: / });
  const recording = page.getByRole("button", { name: /^Recording shortcut/ });
  await recs.nth(0).click();
  await expect(recording).toHaveCount(1);
  await recs.nth(0).click(); // the next one: the first is named "Recording…" now
  await expect(recording).toHaveCount(1);
  await nav("general").click();
  const find = page.getByRole("searchbox", { name: "Search settings" });
  await find.click(); await page.keyboard.type("ping");
  await expect(find).toHaveValue("ping");
});

test("the sidebar ends a settings search", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const find = page.getByRole("searchbox", { name: "Search settings" });
  await find.fill("sound");
  await expect(page.getByRole("heading", { name: "Search", exact: true })).toBeVisible();
  await page.locator('.nav[data-id="ping"]').click();
  await expect(find).toHaveValue("");
  await expect(page.locator(".content.adv-on")).toHaveCount(0);
});

test("closing Settings saves the field that is being typed in", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="menubar"]').click();
  await page.getByRole("button", { name: "Weather & Time Machine" }).click();
  await page.getByRole("textbox", { name: "Weather location" }).fill("Paris");
  await page.evaluate(() => window.__flushAndClose());
  expect((await savedSettings(page)).weather.location).toBe("Paris");
});

test("an address the app cannot use is refused with a reason", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="alerts"]').click();
  await page.getByRole("button", { name: "Webhooks" }).click();
  const hook = page.getByRole("textbox", { name: "Webhook address" });
  await hook.fill("http://nas.local/hook"); await hook.press("Tab");
  await expect(page.getByText("Not saved: the address must start with https://")).toBeVisible();
  await expect(hook).toHaveValue("");
  await hook.fill("https://nas.local/hook"); await hook.press("Tab");
  await expect(page.getByText("Not saved")).toHaveCount(0);
  await expect.poll(async () => (await savedSettings(page)).alerts.webhook_url).toBe("https://nas.local/hook");
  await page.locator('.nav[data-id="ping"]').click();
  await page.getByRole("button", { name: "Speed test and DNS test", exact: true }).click(); // folded until opened
  const dns = page.getByRole("textbox", { name: "Custom resolver" });
  for (const bad of ["dns.example", "1.2.3", "1::2::3"]) {
    await dns.fill(bad); await dns.press("Tab");
    await expect(page.getByText("Not saved: enter an IP address")).toBeVisible();
    await expect(dns).toHaveValue("");
  }
  await dns.fill("2606:4700::1111"); await dns.press("Tab");
  await expect.poll(async () => (await savedSettings(page)).dns_custom).toBe("2606:4700::1111");
});

test("another theme replaces the colours of an installed one, but not your own", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="appearance"]').click();
  const custom = () => page.evaluate(() => localStorage.getItem("bw-customtheme") || "");
  await page.evaluate(() => window.__applyInstalledTheme({ id: "mine", installed_at: 7, scheme: "dark", vars: { "--bg": "#112233" } }));
  expect(await custom()).toContain("#112233");
  const cards = page.locator(".themes .theme-card");
  await cards.nth(1).click();
  expect(await custom()).toBe("");
  await page.evaluate(() => localStorage.setItem("bw-customtheme", '{"--bg":"#445566"}'));
  await cards.nth(2).click();
  expect(await custom()).toContain("#445566");
});

test("Settings shows temperatures in the unit just chosen", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="dashboard"]').click();
  await page.locator("select", { has: page.locator('option[value="f"]') }).selectOption("f");
  await page.locator('.nav[data-id="battery"]').click();
  await expect(page.locator(".content").getByText(/\d °F/).first()).toBeVisible();
});

test("Settings has landmarks, says which section is open and announces a search", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const nav = page.getByRole("navigation", { name: "Settings sections" }), current = page.locator(".nav[aria-current=page]");
  await expect(current).toHaveText("General");
  await nav.getByRole("button", { name: "Appearance", exact: true }).click();
  await expect(current).toHaveText("Appearance");
  await expect(page.getByRole("main")).toHaveCount(1); // the page that fades out is no second one
  await expect(page.getByRole("main").getByRole("heading", { level: 1 })).toHaveText("Appearance");
  const find = page.getByRole("searchbox", { name: "Search settings" });
  await find.fill("battery");
  await expect(page.locator("#sr-live")).toHaveText(/^\d+ sections? match(es)?$/);
  await expect(current).toHaveCount(0);
  await find.fill("no such setting");
  await expect(page.locator("#sr-live")).toHaveText("Nothing matches");
});

test("the first Tab stop in Settings jumps past the sidebar", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  const skip = page.getByRole("button", { name: "Skip to the settings" });
  await expect(skip).toHaveCSS("width", "1px"); // out of sight until the keyboard is on it
  await skip.focus();
  expect((await skip.boundingBox()).width).toBeGreaterThan(80);
  await skip.press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: "General" })).toBeFocused();
  expect(await page.evaluate(() => document.querySelector(".shell button, .shell input, .shell select").className)).toContain("skip");
});

test("Increase Contrast strengthens a theme, a custom theme too, and gives every control an edge", async ({ page }) => {
  await page.addInitScript(() => { localStorage.setItem("bw-theme", "nord"); localStorage.setItem("bw-customtheme", JSON.stringify({ "--fg2": "rgb(90, 90, 90)" })); });
  await page.goto("/index.html#mock-settings");
  const lead = page.locator(".content .lead"), off = page.locator(".content .sw:not(:checked)").first(), menu = page.locator(".content select").first(), field = page.getByRole("searchbox", { name: "Search settings" });
  await expect(lead).toHaveCSS("color", "rgb(90, 90, 90)");
  await expect(off).toHaveCSS("box-shadow", "none");
  await expect(menu).toHaveCSS("outline-style", "none");
  await page.emulateMedia({ contrast: "more" });
  await expect(lead).not.toHaveCSS("color", "rgb(90, 90, 90)");
  await expect(off).not.toHaveCSS("box-shadow", "none");
  await expect(menu).toHaveCSS("outline-style", "solid");
  await expect(field).not.toHaveCSS("box-shadow", "none");
  const edge = await field.evaluate((n) => getComputedStyle(n).boxShadow);
  await field.focus();
  await expect(field).not.toHaveCSS("box-shadow", edge); // the focus ring still wins
});

/** Answers some commands with test data; a value is what the backend would send, a function is called for it. */
const answer = (page, data) => page.addInitScript((replies) => {
  let t; Object.defineProperty(window, "__TAURI__", { configurable: true, get: () => t, set: (v) => {
    const inner = v.core.invoke;
    v.core.invoke = async (name, a) => (a?.cmd in replies ? (replies[a.cmd] === "never" ? new Promise(() => {}) : replies[a.cmd]) : inner(name, a));
    t = v;
  } });
}, data);
const speedRow = (hoursAgo, down) => ({ t: Math.floor(Date.now() / 1000) - hoursAgo * 3600, down, up: 40 });

test("one speed test result is a line of text, not a solid block", async ({ page }) => {
  await answer(page, { speed_log: [speedRow(1, 512)] });
  await page.goto("/index.html#mock-net");
  const card = page.locator(".card", { has: page.getByRole("button", { name: "Run speed test" }) });
  await expect(card.getByText("Last 7 days: 1 result, ↓ 512 Mbit/s")).toBeVisible();
  await expect(card.locator(".history-chart")).toBeHidden();
  await expect(card.getByRole("button", { name: "Clear history" })).toBeVisible();
});

test("a week of speed tests draws bars that fit the card, few or many", async ({ page }) => {
  for (const n of [2, 168]) {
    await answer(page, { speed_log: Array.from({ length: n }, (_, i) => speedRow(n - i, 300 + i)) });
    await page.goto("/index.html#mock-net"); await page.reload();
    const card = page.locator(".card", { has: page.getByRole("button", { name: "Run speed test" }) }), bars = card.locator(".history-mark");
    await expect(card.getByText(`Last 7 days: ${n} results, ↓ 300–${299 + n} Mbit/s`)).toBeVisible();
    await expect(bars).toHaveCount(Math.min(n, 120));
    const [box, last, first] = [await card.boundingBox(), await bars.last().boundingBox(), await bars.first().boundingBox()];
    expect(last.x + last.width).toBeLessThanOrEqual(box.x + box.width - 15);
    expect(first.width).toBeLessThanOrEqual(26);
  }
});

test("a history with one sample draws no lone bar or dot", async ({ page }) => {
  await answer(page, { dvr: [{ ts: 1793520000, cpu: 20, mem: 1e9, read: 0, write: 0, down: 0, up: 0, battery: 80, temp: 50, system_watts: 18 }], battery_history: [{ date: "2026-01-01", health: 96, cycles: 420 }] });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "System history" }).click();
  await expect(page.getByText("Jan 1, 2026 · 96% · 420 cycles")).toBeVisible();
  await expect(page.locator(".dvr-track")).toBeHidden();
  await expect(page.locator(".card", { hasText: "Battery health" }).last().locator(".history-chart")).toBeHidden();
});

test("Settings opens while macOS is still drawing the app icons", async ({ page }) => {
  await answer(page, { app_icons: "never" });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await expect(page.locator(".achip", { hasText: "Safari" }).locator("em")).toBeVisible(); // its letter meanwhile
});

test("app icons and the names of apps that are not running arrive on their own", async ({ page }) => {
  const icon = "data:image/gif;base64,R0lGODlhAQABAAAAACwAAAAAAQABAAACADs=";
  await answer(page, { app_icons: { "com.apple.Safari": { name: "Safari", icon }, "com.getdropbox.dropbox": { name: "Dropbox Desktop", icon } } });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const safari = page.locator(".achip", { hasText: "Safari" });
  await expect(safari.locator("img")).toBeVisible();
  await expect(safari.locator("em")).toBeHidden();
  await expect(page.locator(".achip.off .aname")).toHaveText("Dropbox Desktop"); // not "dropbox", the end of its id
  await page.goto("/index.html#mock-tools"); await page.reload();
  await expect(page.locator(".approw", { hasText: "Safari" }).locator("img:not(.none)")).toBeVisible();
});

test("dragging an app lights up only a section it can move to", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const lanes = page.locator(".lanes").first().locator(".lane"), chip = lanes.nth(0).locator(".achip", { hasText: "Tailscale" });
  await lanes.nth(1).scrollIntoViewIfNeeded(); // both sections on the screen
  await chip.scrollIntoViewIfNeeded();
  await chip.hover(); await page.mouse.down();
  const own = await lanes.nth(0).locator(".lane-box").boundingBox(), to = await lanes.nth(1).locator(".lane-box").boundingBox();
  await page.mouse.move(own.x + own.width - 20, own.y + 30, { steps: 5 });
  await expect(page.locator(".lane.over")).toHaveCount(0);
  await page.mouse.move(to.x + 200, to.y + 40, { steps: 5 });
  await expect(lanes.nth(1)).toHaveClass(/\bover\b/);
  const ghost = await page.locator(".drag-ghost").boundingBox(); // the app's picture stays under the pointer
  expect(Math.abs(ghost.x + ghost.width / 2 - (to.x + 200))).toBeLessThan(40);
  await page.mouse.up();
  await expect(lanes.nth(1).getByText("Tailscale")).toBeVisible();
  await expect(page.locator(".lane.over, .lanes.dragging, .achip.drag, .drag-ghost")).toHaveCount(0);
});

test("Escape lets go of a dragged app, and a list too long for the window scrolls along", async ({ page }) => {
  await answer(page, { running_apps_light: Array.from({ length: 40 }, (_, i) => ({ id: `com.example.a${i}`, name: `Example ${i}` })) });
  await page.setViewportSize({ width: 900, height: 600 });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const lanes = page.locator(".lanes").first().locator(".lane"), chip = lanes.nth(0).locator(".achip", { hasText: "Example 0" });
  await chip.scrollIntoViewIfNeeded();
  await chip.hover(); await page.mouse.down();
  const before = await lanes.nth(1).boundingBox();
  await page.mouse.move(500, 595, { steps: 5 });
  await expect.poll(async () => (await lanes.nth(1).boundingBox()).y).toBeLessThan(before.y - 100);
  await page.keyboard.press("Escape");
  await expect(page.locator(".drag-ghost, .lane.over, .lanes.dragging, .achip.drag")).toHaveCount(0);
  await page.mouse.up();
  await expect(lanes.nth(0).getByText("Example 0", { exact: true })).toBeVisible();
});

test("the apps of a section fill its rows from the left", async ({ page }) => {
  const apps = Array.from({ length: 9 }, (_, i) => ({ id: `com.example.a${i}`, name: `Example Application ${i}` }));
  await answer(page, { running_apps_light: apps });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const boxes = await page.locator(".lanes").first().locator(".lane").first().locator(".achip").evaluateAll((l) => l.map((n) => { const r = n.getBoundingClientRect(); return [Math.round(r.left), Math.round(r.top)]; }));
  const secondRow = boxes.filter(([, y]) => y > boxes[0][1]);
  expect(secondRow.length).toBeGreaterThan(0);
  expect(secondRow[0][0]).toBe(boxes[0][0]);
});

test("a system item in the icon finder is as wide as an app icon, so the names line up", async ({ page }) => {
  await page.goto("/index.html#mock-tools");
  const width = async (sel) => Math.round((await page.locator(".approw " + sel).first().boundingBox()).width);
  await expect(page.locator(".approw .sysico").first()).toBeVisible();
  expect(await width(".sysico")).toBe(await width(".appico"));
});

test("a dragged app lights up another folder and moves into it, and × takes it out again", async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 2600 });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByRole("button", { name: "Folders & layouts", exact: true }).click(); // folded until opened
  await page.getByRole("button", { name: "New folder" }).click();
  await page.getByRole("dialog").getByRole("textbox").fill("Work");
  await page.keyboard.press("Enter");
  const boxes = page.locator(".lane-f"), chip = boxes.nth(0).locator(".achip", { hasText: "Tailscale" });
  await expect(boxes).toHaveCount(2);
  await boxes.nth(1).scrollIntoViewIfNeeded();
  await chip.hover(); await page.mouse.down();
  const to = await boxes.nth(1).boundingBox();
  await page.mouse.move(to.x + 300, to.y + 20, { steps: 6 });
  await page.mouse.move(to.x + 304, to.y + 20, { steps: 3 }); // the first move into a box only enters it
  await expect(boxes.nth(1)).toHaveClass(/\bover\b/);
  await page.mouse.up();
  await expect(boxes.nth(1).getByText("Tailscale")).toBeVisible();
  await page.getByRole("button", { name: "Remove Tailscale" }).click();
  await expect(boxes.nth(0).getByText("Tailscale")).toBeVisible();
});

/** What the page sent with its last save. */
const lastSaved = (page) => page.evaluate(() => window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" }));

test("the chevron position is saved as a yes or no, not as text", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  await page.getByText("Show advanced settings").click();
  await page.getByRole("combobox", { name: "Chevron position" }).selectOption({ label: "Right end" });
  await expect.poll(async () => (await lastSaved(page)).hide.chevron_right).toBe(true);
  await expect(page.locator(".mblive .mbicons + .mbchev")).toBeVisible();
});

test("resetting the menu bar section also resets the menu order and the items shown only while active", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Menu bar", exact: true }).click();
  await page.getByRole("button", { name: "Show only while active" }).click();
  await page.getByRole("button", { name: "Right-click menu" }).click();
  const active = page.locator(".group", { hasText: "Show only while active" });
  await active.getByRole("checkbox", { name: "VPN" }).setChecked(true);
  await page.getByRole("button", { name: "Move Stats rows down" }).click();
  await expect.poll(async () => (await lastSaved(page)).bar_only_active).toContain("vpn");
  await expect.poll(async () => (await lastSaved(page)).menu_order[1]).toBe("stats");
  await page.getByRole("button", { name: "Reset section" }).click();
  await expect.poll(async () => { const s = await lastSaved(page); return [s.bar_only_active, s.menu_order]; }).toEqual([[], []]);
});

test("a battery reset that worked is not shown as failed", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator(".nav[data-id=battery]").click();
  await page.getByRole("button", { name: "Reset for a new battery" }).click();
  await page.getByRole("button", { name: "Reset", exact: true }).click();
  await expect(page.locator("#toast")).toHaveText("Battery totals reset");
  await expect(page.locator("#toast")).toHaveClass(/on/);
});

test("a temperature alert below the lowest one the app keeps is raised to it on the page", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("checkbox", { name: "Enable alerts" }).setChecked(true);
  const temp = page.getByRole("spinbutton", { name: "CPU temperature above" });
  await temp.fill("30");
  await temp.press("Tab");
  await expect(temp).toHaveValue("40");
});

test("the data plan is set in Settings and shown with what is left, on the Network tab", async ({ page }) => {
  page.setDefaultTimeout(5000);
  const rpc = (cmd, args) => page.evaluate(([c, a]) => window.__TAURI__.core.invoke("rpc", { cmd: c, args: a }), [cmd, args]);
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.getByRole("spinbutton", { name: "Data per month" }).fill("50");
  await page.getByRole("spinbutton", { name: "Data per month" }).press("Tab");
  await page.getByRole("spinbutton", { name: "Starts on day" }).fill("40"); // no month has 40 days
  await page.getByRole("spinbutton", { name: "Starts on day" }).press("Tab");
  await page.getByRole("combobox", { name: "Count" }).selectOption("metered");
  await expect.poll(async () => (await rpc("settings_get")).data_plan).toEqual({ gb: 50, reset_day: 31, only_metered: true });

  const open = async (plan) => {
    await page.addInitScript((p) => {
      let t; Object.defineProperty(window, "__TAURI__", { configurable: true, get: () => t, set: (v) => { t = v; v.core.invoke("rpc", { cmd: "settings_get" }).then((s) => v.core.invoke("rpc", { cmd: "settings_set", args: { settings: { ...s, data_plan: p } } })); } });
    }, plan);
    await page.goto("about:blank"); await page.goto("/index.html#mock-net");
  };
  await open({ gb: 100, reset_day: 7, only_metered: false });
  const box = page.locator(".dplan"), meter = box.getByRole("meter", { name: "Data plan" });
  await expect(box).toContainText("42.1 GB of 100 GB used");
  await expect(box).toContainText("in 12 days");
  await expect(box).toContainText("At this pace");
  await expect(box).not.toContainText("more than the plan");
  await expect(meter).toHaveAttribute("aria-valuenow", "42");
  await open({ gb: 50, reset_day: 7, only_metered: true });
  await expect(box).toContainText("Hotspots and metered Wi-Fi");
  await expect(box).toContainText("more than the plan");
  await open({ gb: 40, reset_day: 7, only_metered: false });
  await expect(box).toContainText("Over the plan");
  await expect(meter).toHaveAttribute("aria-valuenow", "100");
  await open({ gb: 0, reset_day: 7, only_metered: false });
  await expect(page.getByRole("combobox", { name: "Data usage time range" })).toBeVisible();
  await expect(box).toBeHidden();
});

test("modes can switch on by rules of your own, in the order you set", async ({ page }) => {
  page.setDefaultTimeout(5000);
  const saved = () => page.evaluate(async () => (await window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" })).mode_when);
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("button", { name: "Automatic modes" }).click();
  const add = page.getByRole("button", { name: "Add a rule", exact: true });
  await add.click();
  await page.getByRole("combobox", { name: "Add a condition for rule 1" }).selectOption({ label: "App running" });
  await page.getByRole("combobox", { name: "App for rule 1" }).selectOption({ label: "Safari" });
  await expect(page.getByRole("combobox", { name: "App for rule 1" })).toHaveValue("com.apple.Safari");
  await add.click();
  await page.getByRole("combobox", { name: "Mode of rule 2" }).selectOption({ label: "Work" });
  await page.getByRole("combobox", { name: "Add a condition for rule 2" }).selectOption({ label: "Days and hours" });
  await expect.poll(async () => (await saved()).map((r) => r.mode)).toEqual(["gaming", "work"]);
  expect((await saved())[0].when.app).toBe("com.apple.Safari");
  await page.getByRole("button", { name: "Move rule 2 up" }).click();
  await expect.poll(async () => (await saved()).map((r) => r.mode)).toEqual(["work", "gaming"]);
  await page.getByRole("button", { name: "Delete rule 1" }).click();
  await expect.poll(async () => (await saved()).map((r) => r.mode)).toEqual(["gaming"]);
});

test("the smallest Settings window keeps every control inside its box and off the names", async ({ page }) => {
  await page.setViewportSize({ width: 660, height: 900 });
  await page.addInitScript(() => localStorage.setItem("bw-adv", "1"));
  await page.goto("/index.html#mock-settings");
  await expect(page.locator(".nav[data-id=menubar]")).toBeVisible();
  const ids = await page.locator(".nav[data-id]").evaluateAll((all) => all.map((n) => n.dataset.id));
  const bad = [];
  for (const id of ids) {
    await page.locator(`.nav[data-id="${id}"]`).click();
    await expect(page.locator(`.nav[data-id="${id}"]`)).toHaveClass(/\bon\b/);
    bad.push(...(await page.evaluate((section) => {
      document.querySelectorAll(".content .fold:not(.open) .fold-b").forEach((b) => b.click());
      const out = [], shown = (n) => n.getClientRects().length > 0;
      for (const group of document.querySelectorAll(".content .group")) {
        const right = group.getBoundingClientRect().right;
        for (const n of group.querySelectorAll("button, select, input, .numwrap")) if (shown(n) && n.getBoundingClientRect().right > right) out.push(`${section}: "${n.textContent || n.className}" runs out of its box`);
      }
      for (const row of document.querySelectorAll(".content .modrow")) {
        const name = row.querySelector(".grow"); if (!name || !shown(name) || !name.textContent) continue;
        const range = document.createRange(); range.selectNodeContents(name);
        const a = range.getBoundingClientRect();
        for (const n of row.querySelectorAll("button, select, input")) {
          const b = n.getBoundingClientRect();
          if (shown(n) && b.left < a.right - 1 && b.right > a.left + 1 && b.top < a.bottom - 1 && b.bottom > a.top + 1) out.push(`${section}: a control covers "${name.textContent}"`);
        }
      }
      return out;
    }, id)));
  }
  expect(bad).toEqual([]);
});

test("the narrowest dashboard keeps each tab's words inside the tab, and shows health notes whole", async ({ page }) => {
  await page.setViewportSize({ width: 380, height: 700 });
  await page.addInitScript(() => localStorage.setItem("bw-view", "detailed"));
  await page.goto("/index.html#mock");
  await expect(page.locator(".hrow b").first()).toBeVisible();
  expect(await page.locator(".seg button").evaluateAll((all) => all.filter((n) => n.scrollWidth > n.clientWidth).map((n) => n.textContent))).toEqual([]);
  expect(await page.locator(".hrow b, .hrow small").evaluateAll((all) => all.filter((n) => n.scrollWidth > n.clientWidth).map((n) => n.textContent))).toEqual([]);
});

test("a finished speed test is not followed by a line that says there are no results", async ({ page }) => {
  await answer(page, { speed_log: [] });
  await page.goto("/index.html#mock-net");
  const card = page.locator(".card", { has: page.getByRole("button", { name: "Run speed test" }) });
  await expect(card.getByText("No results yet")).toBeVisible();
  await card.getByRole("button", { name: "Run speed test" }).click();
  await expect(card.getByText("Recent results")).toBeVisible();
  await expect(card.getByText("No results yet")).toBeHidden();
});

test("dates in Battery are written out, and Presets shows only when there are any", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator(".nav[data-id=battery]").click();
  await page.getByRole("button", { name: "Time on AC", exact: true }).click(); // folded until opened
  const tracked = page.locator(".kv > span", { hasText: /days, since/ });
  await expect(tracked).toBeVisible();
  await expect(tracked).not.toHaveText(/\d{4}-\d\d-\d\d/);
  await expect(page.getByRole("button", { name: "Full by 05:30" })).toBeVisible();
  await answer(page, { charge_status: { state: "off", presets: [] } });
  await page.reload();
  await page.locator(".nav[data-id=battery]").click();
  await expect(page.getByText("Don't charge a hot battery")).toBeVisible();
  await expect(page.getByText("Presets", { exact: true })).toBeHidden();
});

test("the accent picker starts at the accent in use", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("bw-theme", "nord"));
  await page.goto("/index.html#mock-settings");
  await page.locator(".nav[data-id=appearance]").click();
  await expect(page.getByLabel("Pick any accent colour")).toHaveValue("#88c0d0");
});

test("a narrow dashboard with larger text keeps health notes and Tools rows readable", async ({ page }) => {
  await page.setViewportSize({ width: 380, height: 700 });
  await page.addInitScript(() => { localStorage.setItem("bw-view", "detailed"); localStorage.setItem("bw-textsize", "125"); });
  await page.goto("/index.html#mock");
  await expect(page.locator(".hrow b").first()).toBeVisible();
  for (const note of await page.locator(".hrow .grow").all()) expect((await note.boundingBox()).width).toBeGreaterThan(95); // room for whole words
  await page.goto("about:blank"); await page.goto("/index.html#mock-tools");
  const name = page.locator(".list .li > span:first-child", { hasText: "Claude Code · thermal throttling" });
  await expect(name).toBeVisible();
  expect(await name.evaluate((n) => n.scrollWidth <= n.clientWidth)).toBe(true);
});

test("at the largest text a system item's icon and name still start on the left", async ({ page }) => {
  await page.setViewportSize({ width: 440, height: 900 });
  await page.addInitScript(() => localStorage.setItem("bw-textsize", "200"));
  await page.goto("/index.html#mock-tools");
  const item = page.locator("#p-tools .list .li", { has: page.locator(".sysico") }).first();
  await expect(item).toBeVisible();
  // The icon's box is as wide as an app's, so the name beside it starts where the other names do.
  const [icon, name] = [await item.locator(".sysico").boundingBox(), await item.locator(".sysico + span").boundingBox()];
  expect(icon.width).toBeLessThan(40);
  expect(name.x - icon.x).toBeLessThan(60);
});

test("a long alert text leaves the alert's name in view in the smallest Settings window", async ({ page }) => {
  await page.setViewportSize({ width: 660, height: 900 });
  await answer(page, { alert_history: [{ at: Math.floor(Date.now() / 1000), key: "cpu", title: "High CPU load", outcome: "blocked_by_mode", reason: "Gaming mode hides other notices until the game is over. ".repeat(3) }] });
  await page.goto("/index.html#mock-settings");
  await page.locator(".nav[data-id=alerts]").click();
  const name = page.locator(".content .list .li > span:first-child", { hasText: "High CPU load" }).first();
  await expect(name).toBeAttached();
  await page.evaluate(() => document.querySelectorAll(".content .fold:not(.open) .fold-b").forEach((b) => b.click()));
  await expect(name).toBeVisible();
  expect(await name.evaluate((n) => n.clientWidth > 0 && n.scrollWidth <= n.clientWidth)).toBe(true);
});

test("a wide dashboard shows the connection banner across every column", async ({ page }) => {
  await page.setViewportSize({ width: 1100, height: 900 });
  await answers(page, () => { window.__own = { dash: async (a, next) => { const d = await next(); d.ping.captive = { state: "offline", url: null }; return d; } }; });
  await page.goto("/index.html#mock-net");
  const banner = page.locator("#p-net .banner");
  await expect(banner).toBeVisible();
  expect((await banner.boundingBox()).width).toBeGreaterThan(700);
});

const onLinux = (page) => answers(page, () => {
  const platform = { native: false, os: "linux", tray_hosting: true, system_stats: true, battery: true, wifi: true, icon_hiding: false, keep_awake: true, call_audio_triggers: false, charge_limit: false, lid_action: false, scheduled_power: false };
  window.__own = { dash: async (a, next) => ({ ...(await next()), platform }) };
});

test("Settings on Linux leaves out the shortcuts and groups that only a Mac can use", async ({ page }) => {
  await onLinux(page);
  await page.goto("/index.html#mock-settings");
  await page.locator(".nav[data-id=keys]").click();
  await expect(page.getByText("Keep awake on or off")).toBeVisible();
  await expect(page.getByText(/Reveal or hide menu bar icons|Reveal every icon|Open Notification Center/)).toHaveCount(0);
  await page.locator(".nav[data-id=menubar]").click();
  await expect(page.getByRole("button", { name: "Weather", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "When the bar runs out of room" })).toBeHidden();
  await page.locator(".nav[data-id=about]").click();
  await expect(page.locator(".cli")).not.toContainText("topframe://");
});

test("the largest text in the smallest Settings window breaks no word and leaves no box", async ({ page }) => {
  await page.setViewportSize({ width: 660, height: 900 });
  await page.addInitScript(() => { localStorage.setItem("bw-adv", "1"); localStorage.setItem("bw-textsize", "200"); });
  await page.goto("/index.html#mock-settings");
  await expect(page.locator(".nav[data-id=menubar]")).toBeVisible();
  const bad = [];
  for (const id of ["menubar", "alerts", "keys", "hide"]) {
    await page.locator(`.nav[data-id="${id}"]`).click();
    await expect(page.locator(`.nav[data-id="${id}"]`)).toHaveClass(/\bon\b/);
    bad.push(...(await page.evaluate((section) => {
      document.querySelectorAll(".content .fold:not(.open) .fold-b").forEach((b) => b.click());
      const out = [], shown = (n) => n.getClientRects().length > 0;
      for (const group of document.querySelectorAll(".content .group")) {
        const right = group.getBoundingClientRect().right + 1;
        for (const n of group.querySelectorAll("button, select, input, .fold-b span")) if (shown(n) && n.getBoundingClientRect().right > right) out.push(`${section}: "${n.textContent || n.className}" runs out of its box`);
      }
      // A word in two pieces has more than one box.
      for (const b of document.querySelectorAll(".content :is(.btn, .addchip)")) for (const t of b.childNodes) if (t.nodeType === 3 && shown(b)) for (const m of t.data.matchAll(/\p{L}+/gu)) {
        const r = document.createRange(); r.setStart(t, m.index); r.setEnd(t, m.index + m[0].length);
        if (new Set([...r.getClientRects()].map((x) => Math.round(x.top))).size > 1) out.push(`${section}: "${m[0]}" is cut in two`);
      }
      return out;
    }, id)));
  }
  expect(bad).toEqual([]);
});

test("in the smallest Settings window a system item keeps its menu beside its name, and conditions their × in one column", async ({ page }) => {
  await page.setViewportSize({ width: 660, height: 900 });
  await answers(page, () => { window.__own = { settings_get: async (a, next) => { const s = await next(); s.hide.icon_when = { "com.spotify.client": { power: "battery", battery_below: 30, wifi: "other", ssid: "Home", days: [1, 2, 3, 4, 5], from_min: 540, to_min: 1020 } }; return s; } }; });
  await page.goto("/index.html#mock-settings");
  await page.locator(".nav[data-id=hide]").click();
  const rows = page.locator(".sysrow");
  await expect(rows.first()).toBeVisible();
  for (const row of await rows.all()) {
    const [name, menu] = [await row.locator(".t").boundingBox(), await row.locator("select").boundingBox()];
    expect(menu.x).toBeGreaterThan(name.x + name.width);
  }
  const gone = page.locator(".when-row > .btn");
  await expect(gone).toHaveCount(4);
  expect(new Set(await gone.evaluateAll((all) => all.map((n) => Math.round(n.getBoundingClientRect().right)))).size).toBe(1);
});

test("a wide Network tab leaves no hole between cards, and the Tools buttons cover no heading", async ({ page }) => {
  await page.setViewportSize({ width: 1100, height: 900 });
  await page.goto("/index.html#mock-net");
  await expect(page.locator("#p-net.packed")).toBeVisible();
  // In each column the next card starts one gap below the one above it.
  const gaps = () => page.locator("#p-net .card:visible").evaluateAll((cards) => {
    const columns = {};
    for (const card of cards) { const box = card.getBoundingClientRect(); (columns[Math.round(box.left)] ||= []).push(box); }
    return Object.values(columns).flatMap((c) => c.sort((a, b) => a.top - b.top).slice(1).map((box, i) => Math.round(box.top - c[i].bottom)));
  });
  await expect.poll(async () => Math.max(...(await gaps()))).toBeLessThanOrEqual(16);
  await page.locator("#tabs button[data-t=tools]").click();
  const bar = await page.locator(".tjump").boundingBox(), heading = await page.locator("#p-tools > .tsec > h2").first().boundingBox();
  expect(heading.y).toBeGreaterThanOrEqual(bar.y + bar.height);
});

test("a small tile shows its whole number beside its line or bar", async ({ page }) => {
  for (const [size, text] of [["", "100"], ["compact", "100"], ["compact", "125"]]) {
    await page.setViewportSize({ width: 380, height: 700 });
    await page.addInitScript(([size, text]) => { localStorage.setItem("bw-view", "simple"); localStorage.setItem("bw-tilesize", size); localStorage.setItem("bw-textsize", text); }, [size, text]);
    await page.goto("about:blank");
    await page.goto("/index.html#mock");
    await expect(page.locator(".tile .tline").first()).toBeVisible();
    const cut = await page.locator(".tile:visible b").evaluateAll((all) => all.flatMap((b) => {
      const was = b.textContent, out = ["100%", "999 ms", "999K/s"].filter((s) => ((b.textContent = s), b.scrollWidth > b.clientWidth));
      b.textContent = was;
      return out;
    }));
    expect(cut, `${size || "large"} tiles at ${text}%`).toEqual([]);
  }
});

test("the bar of hidden icons is at the top of Hide icons and found by what people call it", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const top = page.locator(".content .group").first(), click = top.getByLabel("Chevron click");
  await click.selectOption("panel");
  await expect(top).toContainText("a small bar under it shows the hidden icons");
  await page.getByPlaceholder("Search settings").fill("floating bar");
  await expect(page.locator(".content").getByLabel("Chevron click")).toBeVisible();
});

test("the bar of hidden icons asks for Accessibility while it is missing", async ({ page }) => {
  await answers(page, () => { let allowed = false; window.__own = { accessibility: (a) => { if (a && a.ask) allowed = true; return { allowed }; } }; });
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons" }).click();
  const top = page.locator(".content .group").first(), allow = top.getByRole("button", { name: "Allow Accessibility" });
  await expect(allow).toHaveCount(0);
  await top.getByLabel("Chevron click").selectOption("panel");
  await allow.click();
  await expect(allow).toHaveCount(0);
});

test("with larger text a saved layout keeps its name on a line, and no box sticks out of its group", async ({ page }) => {
  await page.setViewportSize({ width: 660, height: 900 });
  await answers(page, () => {
    localStorage.setItem("bw-textsize", "175"); localStorage.setItem("bw-adv", "1");
    window.__own = { settings_get: async (a, next) => {
      const s = await next(), snap = { bar: ["cpu"], visible: [], always_hidden: [], hidden: [] };
      s.layouts = { folders: [], snapshots: { "Work at the office": snap }, internal: "Work at the office", auto: [] };
      s.hide = { ...s.hide, enabled: true };
      return s;
    } };
  });
  await page.goto("/index.html#mock-settings");
  await page.locator(".nav[data-id=hide]").click();
  await page.evaluate(() => document.querySelectorAll(".content .fold:not(.open) .fold-b").forEach((b) => b.click()));
  const name = page.locator(".layout-saved > .grow").first();
  await expect(name).toBeVisible();
  // Two lines at most: before, it was one letter on each.
  expect(await name.evaluate((n) => n.offsetHeight / parseFloat(getComputedStyle(n).lineHeight || "20"))).toBeLessThan(2.5);
  for (const [section, mark] of [["hide", ".layout-saved"], ["ping", "#dns-custom, .content input[type=text]"], ["alerts", "[aria-label='Rule template']"]]) {
    await page.locator(`.nav[data-id=${section}]`).click();
    await page.evaluate(() => document.querySelectorAll(".content .fold:not(.open) .fold-b").forEach((b) => b.click()));
    await expect(page.locator(mark).first()).toBeAttached();
    const out = await page.locator(".content .group :is(input, select):visible").evaluateAll((all) => all.flatMap((n) => {
      const over = n.getBoundingClientRect().right - n.closest(".group").getBoundingClientRect().right;
      return over > 0 ? [`${n.getAttribute("aria-label")} +${Math.round(over)}`] : [];
    }));
    expect(out, section).toEqual([]);
  }
});

test("Settings › Menu bar › Colour: the rows follow the style, and picks are saved", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="menubar"]').click();
  const tint = async () => (await rpcIn(page)("settings_get")).tint;
  const group = page.locator("section.group", { has: page.getByRole("heading", { name: "Colour", exact: true }) });
  const first = group.getByLabel("Menu bar colour", { exact: true }).and(page.locator("input"));
  const second = group.getByLabel("Second menu bar colour");
  await expect(first).toBeHidden();
  await expect(second).toBeHidden();
  await group.locator("select").first().selectOption("gradient");
  await expect(second).toBeVisible();
  await second.fill("#00ff00");
  await group.getByRole("checkbox", { name: "Turn red on trouble" }).check();
  await expect.poll(tint).toMatchObject({ style: "gradient", color2: "#00ff00", trouble: true });
  await group.locator("select").first().selectOption("solid");
  await expect(first).toBeVisible();
  await expect(second).toBeHidden();
});
