const { test, expect } = require("@playwright/test");
const fs = require("node:fs"), path = require("node:path");

// The settings the core reads and writes, from its own source: nested structs become dotted keys.
function coreKeys() {
  const src = fs.readFileSync(path.join(__dirname, "../src-tauri/src/settings.rs"), "utf8"), structs = {};
  for (const m of src.matchAll(/pub struct (\w+) \{([\s\S]*?)\n\}/g)) structs[m[1]] = [...m[2].matchAll(/^\s*pub (\w+): (.+),\s*$/gm)].map((x) => [x[1], x[2]]);
  const walk = (s, prefix) => structs[s].flatMap(([name, type]) => (structs[type] ? walk(type, prefix + name + ".") : [prefix + name]));
  return walk("Settings", "");
}
// Read once by the core to migrate an older file; it never writes them again.
const RETIRED = ["alerts.webhook_url", "charge_hot_pause", "full_by", "profiles", "profiles.auto"];
// Kept by the core for itself: nothing to choose.
const INTERNAL = ["schema", "material", "theme_install", "alerts.weekly_sent", "lid.armed"];
// Edited by something other than a single bound control: where.
const EDITORS = {
  menubar: ["bar", "widgets", "menu_hide", "bar_templates", "bar_displays", "bar_icons", "bar_history", "bar_priority", "countdowns", "bt_device", "clock_12h", "ping_loss_in_bar", "power_full_w", "temp_full_c"],
  hide: ["hide.visible", "hide.hidden", "hide.always_hidden", "hide.system_items", "hide.system_always_hidden", "layouts"],
  keys: ["hotkeys"], awake: ["awake.lid", "awake.agent_lid", "awake.bluetooth_devices", "awake.schedule_days"], lid: ["lid.hook", "lid.page_url", "schedule.enabled"], battery: ["charge_limit"], ping: ["dns_custom"],
  alerts: ["alerts.mode_groups", "alerts.rule_cooldown", "alert_sounds", "app_quotas_mb"], automation: ["mode_auto", "webhooks"], dvr: ["dvr_enabled", "timeline_enabled"], plugins: ["plugins_ov", "plugins_tools"],
  "the dashboard": ["paused", "clipboard_enabled", "clipboard_clear_on_quit", "clipboard_remember_n"],
};
const openSettings = async (page) => { await page.goto("/index.html#mock-settings"); await page.waitForSelector(".nav"); };
const rpc = (page, cmd, args) => page.evaluate(([c, a]) => window.__TAURI__.core.invoke("rpc", { cmd: c, args: a }), [cmd, args]);

test("every setting the core knows can be reached in the settings", async ({ page }) => {
  await openSettings(page);
  const bound = new Set();
  for (const nav of await page.locator(".nav").all()) {
    await nav.click();
    for (const key of await page.$$eval("*", (nodes) => nodes.filter((n) => n._settingPath).map((n) => n._settingPath.join(".")))) bound.add(key);
  }
  const known = new Set([...bound, ...RETIRED, ...INTERNAL, ...Object.values(EDITORS).flat()]);
  expect(coreKeys().filter((k) => !known.has(k) && !known.has(k.split(".")[0]))).toEqual([]);
});

test("opening every section and changing one switch leaves all other settings as they were", async ({ page }) => {
  await openSettings(page);
  // No value is the default, some are not among the offered choices, and one key is from a newer version.
  const before = await rpc(page, "settings_get").then((s) => {
    const odd = (v) => (typeof v === "boolean" ? !v : typeof v === "number" ? v + 1 : v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, odd(x)])) : v);
    return { ...odd(s), from_a_newer_version: { keep: "me" } };
  });
  await page.addInitScript((s) => { window.__SEED = s; }, before);
  await page.addInitScript(() => {
    // The mock hands out its own object, so filling it before the page reads it is enough.
    let t; Object.defineProperty(window, "__TAURI__", { configurable: true, get: () => t, set: (v) => { t = v; v.core.invoke("rpc", { cmd: "settings_set", args: { settings: structuredClone(window.__SEED) } }); } });
  });
  await page.reload(); await page.waitForSelector(".nav");
  for (const nav of await page.locator(".nav").all()) { await nav.click(); await page.waitForTimeout(60); }
  await page.getByRole("button", { name: "Hide icons", exact: true }).click();
  const sw = page.getByRole("checkbox", { name: "Middle click in the menu bar" }), was = await sw.isChecked();
  await sw.click();
  await expect.poll(async () => (await rpc(page, "settings_get")).hide.middle_click).toBe(!was);
  const after = await rpc(page, "settings_get");
  after.hide.middle_click = was;
  expect(after).toEqual(before);
});

test("shutting down when the lid closes is off until it is switched on, also after installing the power helper", async ({ page }) => {
  await openSettings(page);
  await page.getByRole("button", { name: "Shut down", exact: true }).click();
  const atStart = page.getByRole("checkbox", { name: "Turn on when Top Frame starts" });
  await expect(atStart).not.toBeChecked();
  await expect(page.getByText("Off. Closing the lid puts the Mac to sleep as usual.", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "General", exact: true }).click();
  await rpc(page, "lid_helper_install");
  await page.getByRole("button", { name: "Shut down", exact: true }).click();
  await expect(atStart).not.toBeChecked();
  await expect(page.getByText("Off. Closing the lid puts the Mac to sleep as usual.", { exact: true })).toBeVisible();
  expect((await rpc(page, "settings_get")).lid.arm_at_launch).toBe(false);
});
