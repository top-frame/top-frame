const { test, expect } = require("@playwright/test");

// WebKit lays out content-visibility:auto cards a frame after a jump scroll, so a click aimed at a
// card far down a pane lands on the old layout (press on the button, release on the card). Render
// everything eagerly in tests; the lazy rendering itself is a paint optimisation, not behaviour.
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => addEventListener("DOMContentLoaded", () => {
    const s = document.createElement("style"); s.textContent = "* { content-visibility: visible !important; }"; document.head.append(s);
  }));
});

// A tool on the Network or Tools tab is one row until it is opened.
const openTool = async (page, name) => {
  const tool = page.locator("details.tool").filter({ has: page.locator("summary", { hasText: name }) });
  if (!(await tool.evaluate((d) => d.open))) await tool.locator("summary").first().click();
  return tool;
};
const openSection = (page, id) => page.locator(`.nav[data-id="${id}"]`).click();
const expand = (page, name) => page.locator(".content summary", { hasText: name }).first().click();

test("system history renders byte memory, event scrubber and charts", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "History", exact: true }).click();
  await expect(page.getByRole("slider", { name: "History time" })).toBeVisible();
  await expect(page.getByText("Memory", { exact: true }).last()).toBeVisible();
  await expect(page.getByText("45.0 GB")).toBeVisible();
  await expect(page.getByText("Power used, last 24 hours")).toBeVisible();
  await page.getByRole("combobox", { name: "File format" }).selectOption("json");
  await page.getByRole("button", { name: "Save this moment" }).click();
  await expect(page.getByText("Saved to Downloads")).toBeVisible();
});

test("an app code writes a bridge locally", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  await expand(page, "Install from somewhere else");
  await page.getByRole("textbox", { name: "Plugin source" }).fill("kiosk");
  await page.getByRole("button", { name: "Install", exact: true }).click();
  // The bridge script is shown first; nothing is written until it is confirmed.
  await expect(page.getByText("Top Frame will write this script as kiosk.sh")).toBeVisible();
  await page.getByRole("button", { name: "Install", exact: true }).last().click();
  await expect(page.getByText("Kiosk installed, switched off")).toBeVisible();
});

test("settings points at the developer guide", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  await expand(page, "Install from somewhere else");
  await expect(page.getByRole("button", { name: "App guide" })).toBeVisible();
});

test("the plugin store lists bundled plugins and filters them", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  await expect(page.locator(".store-card")).toHaveCount(3);
  // Our own score is not a user rating, so it is not shown as one.
  await expect(page.getByText("★")).toHaveCount(0);
  await expect(page.getByText(/Store plugins are checked by Top Frame/)).toBeVisible();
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
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  await page.locator(".store-card", { hasText: "Humanizer" }).click();
  await expect(page.locator(".store-detail")).toBeVisible();
  await expect(page.locator(".store-list")).toBeHidden();
  await expect(page.locator(".store-dname")).toHaveText("Humanizer");
  await expect(page.getByRole("img", { name: /Humanizer preview/ })).toBeVisible();
  const facts = page.locator(".store-detail .kv");
  await expect(facts).toContainText("every 30 s, then ends");
  await expect(facts).toContainText("about 4 MB");
  await expect(facts).toContainText("GPL-3.0-or-later");
  await expect(page.locator(".store-readme h3").first()).toHaveText("Humanizer");
  await expect(page.locator(".store-readme pre code")).toContainText("Humanizer: on");
  await expect(page.locator(".store-readme strong", { hasText: "Notes" })).toHaveCount(0);
  // Back returns to the grid, with the filters still intact.
  await page.getByRole("button", { name: "Back to the plugin store" }).click();
  await expect(page.locator(".store-list")).toBeVisible();
  await expect(page.locator(".store-detail")).toBeHidden();
  await expect(page.locator(".store-card")).toHaveCount(3);
  // Installing from the detail page copies the plugin and says it is off until switched on.
  await page.locator(".store-card", { hasText: "Humanizer" }).getByRole("button", { name: "Install: Humanizer" }).click();
  await expect(page.getByText("Humanizer installed, switched off")).toBeVisible();
});

test("weather location refuses values the tray would silently clear", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Dashboard", exact: true }).click();
  const loc = page.getByRole("textbox", { name: "Weather place" });
  await loc.fill("New York!");
  await loc.blur();
  // The bad text is refused and the last good value (the mock's "Berlin") is put back.
  await expect(loc).toHaveValue("Berlin");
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
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  await page.locator(".store-card", { hasText: "Humanizer" }).click();
  const side = page.locator(".store-dside");
  await expect(side.getByRole("button", { name: "Install: Humanizer" })).toBeVisible();
  await side.getByRole("button", { name: "Install: Humanizer" }).click();
  await expect(side.getByRole("button", { name: "Remove plugin" })).toBeVisible();
  await side.getByRole("button", { name: "Remove plugin" }).click();
  const dialog = page.getByRole("dialog", { name: "Remove plugin?" });
  await expect(dialog.getByText(/script, saved settings and history/)).toBeVisible();
  await dialog.getByRole("button", { name: "Remove", exact: true }).click();
  await expect(page.getByText("Humanizer removed")).toBeVisible();
  await expect(side.getByRole("button", { name: "Install: Humanizer" })).toBeVisible();
});

test("a plugin can be pasted as JSON", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  await expand(page, "Install from somewhere else");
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
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  await expand(page, "Install from somewhere else");
  await page.getByRole("textbox", { name: "Plugin source" }).fill("kiosk");
  await page.getByRole("button", { name: "Install", exact: true }).click();
  // The mock ships two demo plugins, so scope every Remove click to the Kiosk card.
  const kiosk = page.locator(".plugin-card", { hasText: "Kiosk" });
  await kiosk.locator("summary").click();
  await expect(kiosk.getByRole("button", { name: "Remove", exact: true })).toBeVisible();
  await page.evaluate(() => {
    window.__pluginRemoves = 0;
    const invoke = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (name, args) => { if (args?.cmd === "plugin_remove") window.__pluginRemoves++; return invoke(name, args); };
  });
  await kiosk.getByRole("button", { name: "Remove", exact: true }).click();
  let dialog = page.getByRole("dialog", { name: "Remove plugin?" });
  await expect(dialog.getByText(/script, saved settings and history/)).toBeVisible();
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
  await expect(page.locator("details.tool", { hasText: "The plugins you switched on" })).toBeHidden();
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
  await expect(page.locator("details.tool summary", { hasText: "Plugins" })).toBeVisible();
  const sec = await openTool(page, "Plugins");
  await expect(sec.getByRole("button", { name: "Run now" }).first()).toBeVisible();
  await sec.getByRole("button", { name: "Run now" }).first().click();
  await expect(sec.getByText("Ran kiosk: ok")).toBeVisible();
});

test("the Settings switch for plugins on the Overview turns the card on", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Plugins", exact: true }).click();
  const sw = page.getByRole("checkbox", { name: "Plugins on the Overview" });
  await expect(sw).not.toBeChecked();
  await sw.check();
  await expect(sw).toBeChecked();
  // The switch is a setting (saved through settings_set), so a dashboard opened later reads it.
  await expect.poll(() => page.evaluate(() => localStorage.getItem("bw-ov-plugins"))).toBe("1");
  await page.goto("/index.html#mock");
  await page.reload(); // only the hash changed: load the dashboard view fresh
  await expect(page.locator('#p-ov [data-m="plugins"]')).toBeVisible();
});

test("clipboard search pins and copies the entry it shows, not the store index", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.getByRole("tab", { name: "Tools" }).click();
  const clip = await openTool(page, "Clipboard history");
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

test("network tools compare DNS servers, list connections and offer the HTTPS hosts to check", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  const dns = await openTool(page, "DNS");
  await dns.getByRole("button", { name: "Find the fastest" }).click();
  await expect(dns.getByText("Compared 3 servers")).toBeVisible();
  await expect(dns.getByText("Cloudflare · 1.1.1.1 · fastest", { exact: true })).toBeVisible();
  const server = await openTool(page, "Check a server");
  await expect(server.getByRole("combobox", { name: "HTTPS host" })).toHaveValue("https://1.1.1.1/");
  await expect((await openTool(page, "Active connections")).getByText("Xcode (9921)")).toBeVisible();
});

test("process actions sit behind More", async ({ page }) => {
  await page.goto("/index.html#mock-proc");
  const proc = page.locator("#p-proc");
  await expect(proc.getByRole("button", { name: "Pause for 5 min" })).toHaveCount(0);
  await proc.getByRole("button", { name: /More actions for/ }).first().click();
  for (const name of ["Pause for 5 min", "Resume", "Force quit", "Lower priority"]) await expect(proc.getByRole("button", { name })).toBeVisible();
  // Only ever lower: raising a priority needs an administrator.
  await page.evaluate(() => { const f = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = (n, a) => { if (a?.cmd === "proc_renice") window.__nice = a.args.nice; return f(n, a); }; });
  await proc.getByRole("button", { name: "Lower priority" }).click();
  await expect(page.locator("#toast")).toHaveText("WindowServer now gives way to other apps");
  expect(await page.evaluate(() => window.__nice)).toBe(10);
});

test("theme gallery install selects installed theme", async ({ page }) => {
  await page.goto("/index.html?theme-test=1#mock-settings");
  await page.getByRole("button", { name: "Appearance" }).click();
  await expand(page, "More options");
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
  await expand(page, "More options");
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
  await expand(page, "More options");
  await page.getByRole("checkbox", { name: "Snow" }).check();
  await expect.poll(() => page.evaluate(() => localStorage.getItem("bw-snow"))).toBe("on");
  await expect.poll(() => page.locator(".snow i").count()).toBeGreaterThan(10);
  await page.getByRole("button", { name: "Reset section" }).click();
  await page.getByRole("dialog", { name: "Reset this section?" }).getByRole("button", { name: "Reset", exact: true }).click();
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
  await expect(page.locator("details.tool summary", { hasText: "DNS" })).toBeVisible();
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
    await expect(page.locator("summary", { hasText: "Past results" })).toBeHidden();
    expect(errors).toEqual([]);
  });
}

test("network tools remember the port between opens", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  const port = page.getByRole("spinbutton", { name: "Port", exact: true });
  await openTool(page, "Check a server");
  await expect(port).toHaveValue("443");
  await port.fill("22");
  await port.press("Tab");
  await page.reload();
  await openTool(page, "Check a server");
  await expect(port).toHaveValue("22");
});

test("the menu bar app finder moves a highlight with the arrow keys", async ({ page }) => {
  await page.goto("/index.html#mock-tools");
  await openTool(page, "Menu bar icons");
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
  await expect((await openTool(page, "Check a server")).getByRole("textbox", { name: "Host", exact: true })).toHaveValue("example.com");
  const dns = await openTool(page, "DNS");
  await dns.getByRole("button", { name: "Find the fastest" }).click();
  await dns.getByRole("button", { name: "Use the fastest" }).click();
  await expect(dns.getByText("DNS for Wi-Fi: cloudflare")).toBeVisible();
});

test("flushing DNS reports success when the command answers null", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  await openTool(page, "DNS");
  await page.getByRole("button", { name: "Flush DNS cache" }).click();
  await expect(page.getByText("DNS cache flushed")).toBeVisible();
});

test("system history power card has an icon", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "History", exact: true }).click();
  await expect(page.locator("#tf-icon-bolt")).toHaveCount(1);
});

test("quiet hours can end at midnight", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Alerts", exact: true }).click();
  await page.getByRole("checkbox", { name: "Quiet hours" }).check();
  const until = page.getByRole("combobox", { name: "Quiet until" });
  await expect(until).toBeVisible();
  await until.selectOption("24");
  await expect.poll(() => page.evaluate(() => window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" }).then((s) => s.alerts.quiet_to))).toBe(24);
});

test("settings search finds a row by the words people use, and starts nothing while typing", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.evaluate(() => { window.__calls = []; const f = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = (n, a) => { window.__calls.push(a?.cmd); return f(n, a); }; });
  const find = page.getByRole("searchbox", { name: "Search settings" });
  for (const [words, row] of [["caffeine", "Keep awake"], ["hide clock", "Hide icons"], ["bartender", "Hide icons"], ["celsius", "Temperature"], ["wifi", "Metered Wi-Fi"], ["font size", "Text size"], ["start at login", "Open at login"]]) {
    await find.fill(words);
    await expect(page.locator(".content")).toContainText(row);
  }
  await find.fill("plugins");
  await expect(page.locator(".content")).toContainText("Plugins");
  const live = await page.evaluate(() => window.__calls.filter((c) => ["plugin_list", "plugin_store", "dvr", "lid_status", "battery_history", "running_apps"].includes(c)));
  expect(live).toEqual([]);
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
  const filter = page.getByRole("searchbox", { name: "Filter by name" });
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
  await expect(page.locator("#p-proc").getByText("Xcode").first()).toBeVisible();
  await expect(page.locator("#p-proc").getByText("WindowServer")).toHaveCount(0);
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
  await expect(page.getByRole("searchbox", { name: "Filter by name" })).toBeVisible();
});

test("an Overview arranged before 5.0 keeps its tiles, cards and order", async ({ page }) => {
  await page.addInitScript(() => { if (!localStorage.getItem("bw-modules")) { localStorage.setItem("bw-view", "simple"); localStorage.setItem("bw-tiles", "swap,batt,vpn,cpu"); localStorage.setItem("bw-tile-order", "vpn,cpu,swap,batt"); } });
  await page.goto("/index.html#mock");
  const mods = page.locator("#p-ov .grid .mod");
  await expect(mods.first()).toBeVisible();
  expect(await mods.evaluateAll((n) => n.map((x) => x.dataset.m))).toEqual(["vpn", "cpu", "mem", "batt"]);
});

test("DNS latency rows switch to a public resolver in one click", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  const dns = await openTool(page, "DNS");
  await dns.getByRole("button", { name: "Use Cloudflare as DNS" }).click();
  await expect(page.locator("#toast")).toHaveText("DNS: Cloudflare");
});

test("hide icons keeps apps you have not placed shown and hides only the picked ones", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons", exact: true }).click();
  const lanes = page.locator(".lanes .lane");
  await expect(lanes.nth(0).getByText("Tailscale")).toBeVisible();
  await expect(lanes.nth(2).getByText("Spotify")).toBeVisible();
  await lanes.nth(0).locator(".achip", { hasText: "Tailscale" }).getByRole("button", { name: /^Move/ }).click();
  await expect(lanes.nth(1).getByText("Tailscale")).toBeVisible();
});

const modules = (page) => page.locator("#p-ov .grid .mod");
const moduleOrder = (page) => modules(page).evaluateAll((n) => n.map((x) => x.dataset.m));

test("Overview modules move by dragging and with ⌥ and the arrow keys", async ({ page }) => {
  await page.goto("/index.html#mock");
  await expect(modules(page).first()).toBeVisible();
  const before = await moduleOrder(page);
  const from = await modules(page).nth(0).boundingBox(), to = await modules(page).nth(3).boundingBox();
  await page.mouse.move(from.x + from.width / 2, from.y + 20);
  await page.mouse.down();
  await page.mouse.move(from.x + from.width / 2 + 12, from.y + 26, { steps: 3 });
  await page.mouse.move(to.x + to.width * 0.8, to.y + to.height / 2, { steps: 10 });
  await page.mouse.up();
  const want = [...before.slice(1, 4), before[0], ...before.slice(4)];
  await expect.poll(() => moduleOrder(page)).toEqual(want);
  expect(await page.evaluate(() => localStorage.getItem("bw-modules"))).toBe(want.join());
  // The click that ends a drag does not open the module.
  await expect(page.locator("#p-ov .mod.open")).toHaveCount(0);
  await modules(page).nth(1).locator(".mod-h").focus();
  await page.keyboard.press("Alt+ArrowLeft");
  await expect.poll(async () => (await moduleOrder(page))[0]).toBe(want[1]);
  // The moved module keeps the focus, so it can be moved on.
  await page.keyboard.press("Alt+ArrowRight");
  await expect.poll(() => moduleOrder(page)).toEqual(want);
});

test("Customize shows and hides modules, and Reset brings the first arrangement back", async ({ page }) => {
  await page.goto("/index.html#mock");
  await expect(modules(page).first()).toBeVisible();
  const before = await moduleOrder(page), opener = page.getByRole("button", { name: "Customize" });
  await opener.click();
  const panel = page.locator("#ov-custom");
  await panel.getByRole("checkbox", { name: "CPU" }).uncheck();
  await panel.getByRole("checkbox", { name: "GPU" }).check();
  await expect.poll(() => moduleOrder(page)).toEqual([...before.filter((id) => id !== "cpu"), "gpu"]);
  await panel.getByRole("checkbox", { name: "Quick switches" }).uncheck();
  await expect(page.getByRole("region", { name: "Quick switches" })).toBeHidden();
  await panel.getByRole("button", { name: "Reset", exact: true }).click();
  await expect.poll(() => moduleOrder(page)).toEqual(before);
  await expect(page.getByRole("region", { name: "Quick switches" })).toBeVisible();
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel).toBeHidden();
  await expect(opener).toHaveAttribute("aria-expanded", "false");
});

test("a module opens in place, stays open after a restart, and closes again", async ({ page }) => {
  await page.goto("/index.html#mock");
  const cpu = page.locator('.mod[data-m="cpu"]'), head = cpu.locator(".mod-h");
  await head.click();
  await expect(head).toHaveAttribute("aria-expanded", "true");
  await expect(cpu.locator(".mod-b")).toContainText("Running for");
  await page.reload();
  await expect(cpu.locator(".mod-b")).toBeVisible();
  await head.focus();
  await page.keyboard.press("Enter");
  await expect(cpu.locator(".mod-b")).toBeHidden();
});

test("every module opens without an error and has something to show", async ({ page }) => {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.addInitScript(() => localStorage.setItem("bw-modules", "cpu,mem,net,ping,disk,batt,temp,wifi,gpu,power,vpn,bt,audio,clock,weather,timemachine,countdown,personal"));
  await page.goto("/index.html#mock");
  await expect(modules(page)).toHaveCount(18);
  for (const id of await moduleOrder(page)) {
    const m = page.locator(`.mod[data-m="${id}"]`);
    await m.locator(".mod-h").click();
    await expect(m.locator(".mod-b"), id).toContainText(/\S/);
  }
  expect(errors).toEqual([]);
});

test("the palette opens a module, also one that is not on the Overview", async ({ page }) => {
  await page.goto("/index.html#mock-net");
  for (const [words, id] of [["overview memory", "mem"], ["overview weather", "weather"]]) {
    await page.keyboard.press("Meta+k");
    const cmd = page.getByRole("combobox", { name: "Search commands" });
    await cmd.fill(words);
    await cmd.press("Enter");
    await expect(page.locator(`.mod[data-m="${id}"] .mod-b`)).toBeVisible();
    await expect(page.locator(`.mod[data-m="${id}"] .mod-h`)).toBeFocused();
  }
  // Shown for now, not added to the user's arrangement.
  expect(await page.evaluate(() => localStorage.getItem("bw-modules") || "")).not.toContain("weather");
});

test("saved layouts keep, apply and remove an Overview arrangement", async ({ page }) => {
  await page.goto("/index.html#mock");
  await page.getByRole("button", { name: "Customize" }).click();
  const panel = page.locator("#ov-custom"), cpu = panel.getByRole("checkbox", { name: "CPU" }), mod = page.locator('.mod[data-m="cpu"]');
  await cpu.uncheck();
  await expect(mod).toHaveCount(0);
  await panel.getByText("Saved layouts").click();
  await panel.getByLabel("Layout name").fill("Travel");
  await panel.getByRole("button", { name: "Save layout" }).click();
  await cpu.check();
  await expect(mod).toHaveCount(1);
  await panel.getByRole("button", { name: "Travel", exact: true }).click();
  await expect(mod).toHaveCount(0);
  await panel.getByRole("button", { name: "Remove layout Travel" }).click();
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

test("scheduled appearance flips light/dark by the two times", async ({ page }) => {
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

test("Focus theme switches to the chosen theme while a Focus is on", async ({ page }) => {
  await page.addInitScript(() => { localStorage.setItem("bw-theme", "system"); localStorage.setItem("bw-appearance", "light"); localStorage.setItem("bw-focus-theme", "graphite"); });
  await page.goto("/index.html#mock");
  // The mock reports Focus "Work" as active, so the rule replaces the light System theme with Graphite.
  await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme)).toBe("graphite");
  await page.goto("/index.html?focus2#mock-settings");
  // Settings follows the Focus theme rule too while the window is open.
  await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme)).toBe("graphite");
  await page.getByRole("button", { name: "Appearance" }).click();
  await expand(page, "More options");
  await expect(page.getByLabel("Theme during a Focus", { exact: true })).toHaveValue("graphite");
  await page.getByLabel("Theme during a Focus", { exact: true }).selectOption("");
  await expect(page.getByLabel("Theme during a Focus", { exact: true })).toHaveValue("");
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
  const launcher = page.getByRole("button", { name: "Search commands" });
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

test("changing where unplaced apps go redraws the lists at once", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Hide icons", exact: true }).click();
  const lanes = page.locator(".lanes .lane"), policy = page.getByRole("combobox", { name: "Apps you have not placed" });
  await expect(lanes.nth(0).getByText("Tailscale")).toBeVisible();
  await policy.selectOption({ label: "Hidden" });
  await expect(lanes.nth(1).getByText("Tailscale")).toBeVisible();
  await policy.selectOption({ label: "Shown" });
  await expect(lanes.nth(0).getByText("Tailscale")).toBeVisible();
});

test("folder and layout names use in-app dialogs without browser prompts", async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 2400 }); // the lists and the folder on one screen, for the drag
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
  await page.getByText("Options for Work").click();
  await page.getByRole("button", { name: "Rename" }).click();
  dialog = page.getByRole("dialog", { name: "Folder name" });
  await expect(dialog.getByRole("textbox", { name: "Folder name" })).toHaveValue("Work");
  await dialog.getByRole("textbox", { name: "Folder name" }).fill("Projects");
  await dialog.getByRole("button", { name: "Save" }).click();
  await page.getByRole("button", { name: "Save current layout" }).click();
  dialog = page.getByRole("dialog", { name: "Layout name" });
  await dialog.getByRole("textbox", { name: "Layout name" }).fill("Desk");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("button", { name: "Use Desk" })).toBeVisible();

  const layout = page.locator(".lanes");
  await page.getByRole("searchbox", { name: "Find an app to add to Projects" }).fill("tailscale");
  await page.getByRole("searchbox", { name: "Find an app to add to Projects" }).press("Enter");
  await expect(layout.getByText("Tailscale")).toHaveCount(0);
  await page.getByRole("button", { name: "Remove Tailscale" }).click();
  await expect(layout.getByText("Tailscale")).toBeVisible();
  // An app can also be dragged from the lists into a folder.
  await layout.locator(".achip", { hasText: "Tailscale" }).dragTo(page.locator(".folder"));
  await expect(page.locator(".folder").getByText("Tailscale")).toBeVisible();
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
  let dialog = page.getByRole("dialog", { name: "Force quit?" });
  await expect(dialog.getByText(/Unsaved work in it is lost/)).toBeVisible();
  await dialog.getByRole("button", { name: "Force quit" }).click();
  await expect(page.locator("#toast")).toHaveText("Xcode: forced to quit");

  await page.goto("/index.html?dialog-test=1#mock-settings");
  await page.getByRole("button", { name: "Reset everything" }).click();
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
  const lanes = page.locator(".lanes .lane");
  await lanes.nth(0).locator(".achip", { hasText: "Tailscale" }).getByRole("button", { name: /^Move/ }).click();
  await expect.poll(() => page.evaluate(() => window.__writes.length)).toBe(1);
  await lanes.nth(1).locator(".achip", { hasText: "Tailscale" }).getByRole("button", { name: /^Move/ }).click();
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

test("rules read as sentences, start from an example and take conditions", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Automation", exact: true }).click();
  await expect(page.getByText(/only on battery, on Wi-Fi "Office"/)).toBeVisible();
  await page.getByRole("combobox", { name: /example/i }).selectOption({ label: "Work hours: memory above 85%" });
  await expect(page.getByText(/Mon, Tue, Wed, Thu, Fri, 09:00/)).toBeVisible();
  await expand(page, "Only at certain times or places");
  await page.getByRole("textbox", { name: "Wi-Fi" }).fill("Office");
  await page.getByRole("button", { name: "Add rule" }).click();
  await expect(page.getByText(/When CPU load is above 90 % for 1 min, notify me · only on Wi-Fi "Office"/)).toBeVisible();
});

test("webhooks can be added, tested and removed", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.getByRole("button", { name: "Automation", exact: true }).click();
  const url = page.getByRole("textbox", { name: "Webhook 1 address" });
  await expect(url).toHaveValue("https://example.com/hook");
  await page.getByRole("button", { name: "Test webhook 1" }).click();
  await expect(page.getByText(/Delivered/)).toBeVisible();
  await page.getByRole("button", { name: "Add webhook" }).click();
  await expect(page.getByRole("textbox", { name: "Webhook 2 address" })).toHaveValue("");
  await url.fill("https://bad url/$(x)");
  await url.blur();
  await expect(page.getByText(/without spaces/)).toBeVisible();
  // The rejected address is put back to the last good one, so a later save cannot hand the app a
  // row it would silently drop, and Test still has a working address.
  await expect(url).toHaveValue("https://example.com/hook");
  await page.getByRole("button", { name: "Remove webhook 2" }).click();
  await expect(page.getByRole("textbox", { name: "Webhook 2 address" })).toHaveCount(0);
  // The plain format is saved with the hook.
  await page.locator(".hook summary").click();
  await page.locator(".hook").getByRole("combobox", { name: "Format" }).selectOption("simple");
  await expect.poll(() => page.evaluate(() => window.__TAURI__.core.invoke("rpc", { cmd: "settings_get" }).then((x) => x.webhooks[0].format))).toBe("simple");
});

test("every control in Settings has an accessible name", async ({ page }) => {
  await page.goto("/index.html#mock-settings");
  await page.waitForSelector(".nav");
  const unnamed = [];
  for (const nav of await page.locator(".nav").all()) {
    await nav.click();
    await page.waitForTimeout(150);
    await page.$$eval(".content details", (all) => all.forEach((d) => (d.open = true)));
    for (const c of await page.locator(".content :is(button, input, select, textarea):visible").all()) {
      try { await expect(c).toHaveAccessibleName(/\S/, { timeout: 200 }); } catch { unnamed.push(await c.evaluate((n) => n.outerHTML.slice(0, 110))); }
    }
  }
  expect(unnamed).toEqual([]);
});

test("action feedback and the saved state are polite live regions", async ({ page }) => {
  await page.goto("/index.html#mock");
  await expect(page.locator("#toast")).toHaveAttribute("role", "status");
  await expect(page.locator("#toast")).toHaveAttribute("aria-live", "polite");
  // A query string forces a real navigation: a hash-only change would not reload the mock's view.
  await page.goto("/index.html?saved-live=1#mock-settings");
  await expect(page.locator("#saved")).toHaveAttribute("role", "status");
});

test("the Battery page draws its charge limit and smart charging without errors", async ({ page }) => {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/index.html#mock-settings");
  await page.locator('.nav[data-id="battery"]').click();
  await expect(page.locator(".set", { hasText: "Charge limit" }).first()).toBeVisible();
  await expect(page.getByRole("checkbox", { name: "Full by a set time" })).toBeVisible();
  expect(errors).toEqual([]);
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

test("the tab lens lands without lingering, and not at all when animation is off", async ({ page }) => {
  await page.goto("/index.html#mock");
  const thumb = page.locator("#tabs .thumb");
  await page.locator("#tab-net").click();
  const seconds = () => thumb.evaluate((el) => parseFloat(getComputedStyle(el).transitionDuration));
  expect(await seconds()).toBeLessThanOrEqual(0.25);
  await page.evaluate(() => { document.documentElement.dataset.motion = "off"; });
  expect(await seconds()).toBeLessThan(0.01);
});
