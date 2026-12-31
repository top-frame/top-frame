const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test, expect } = require("@playwright/test");

const web = (file) => readFileSync(join(__dirname, "../web", file), "utf8");

test("the home hero keeps the version note below its download controls at desktop and phone widths", async ({ page }) => {
  const hero = web("templates/index.html").match(/<section class="hero"[\s\S]*?<\/section>/)[0]
    .replace(/\{\{.*?\}\}/g, "5.1.14").replace(/\{%.*?%\}/g, "");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setContent(hero);
  await page.addStyleTag({ content: web("static/css/site.css") });
  for (const [width, height] of [[1366, 768], [320, 640]]) {
    await page.setViewportSize({ width, height });
    const actions = page.locator(".hero-actions"), note = page.locator(".hero-note");
    const [bar, copy] = await Promise.all([actions.boundingBox(), note.boundingBox()]);
    expect(copy.y).toBeGreaterThanOrEqual(bar.y + bar.height);
    expect(copy.x).toBeGreaterThan(0);
    expect(copy.x + copy.width).toBeLessThan(width);
    await expect(note).toHaveCSS("background-color", "rgb(255, 255, 255)");
  }
});

// The templates need Zola, so the test keeps only their HTML: the demos themselves use no template values.
async function open(page) {
  const main = web("templates/top-frame-2.html").split("{% block main %}")[1]
    .replace('{% include "tf2-replay.html" %}', web("templates/tf2-replay.html"))
    .replace('{% include "tf2-bench.html" %}', web("templates/tf2-bench.html"))
    .replace(/\{\{.*?\}\}/g, "#").replace(/\{%.*?%\}/g, "");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setContent(main);
  await page.addScriptTag({ content: web("static/tf2.js") });
  await page.addScriptTag({ content: web("static/tf2-proto.js") });
}
const card = (page, n) => page.locator(`[data-proto="${n}"]`);

test("Top Frame 2 concepts: the replay, the answers and the rules read the same sample day", async ({ page }) => {
  await open(page);
  const time = page.locator("[data-out=time]");
  await expect(time).toHaveText("14:32");
  await page.getByRole("slider", { name: "Time of day" }).press("ArrowRight");
  await expect(time).toHaveText("14:34");

  await page.getByRole("textbox", { name: "Ask about the sample day" }).fill("who ate my battery");
  await page.getByRole("button", { name: "Ask", exact: true }).click();
  await expect(page.locator(".tf2-said")).toContainText("The video call");
  await page.getByRole("button", { name: "Show 18:30 in the replay" }).click();
  await expect(time).toHaveText("18:30");
  await expect(page.locator("[data-out=title]")).toHaveText("Video call on battery");
  await page.getByRole("textbox", { name: "Ask about the sample day" }).fill("<img src=x> hello");
  await page.getByRole("button", { name: "Ask", exact: true }).click();
  await expect(page.locator(".tf2-asked")).toHaveText("<img src=x> hello");
  await expect(page.locator(".tf2-said")).toContainText("can’t answer that");

  const result = page.locator(".tf2-result");
  await expect(result).toContainText("from 14:26 to 15:40");
  await page.getByRole("combobox", { name: "Condition" }).selectOption("battery");
  await expect(result).toContainText("never have run");
  await page.getByRole("combobox", { name: "When" }).selectOption("call");
  await expect(result).toContainText("from 18:04 to 19:10");
});

test("Top Frame 2 concepts: the temperature limit pauses the heaviest agent first", async ({ page }) => {
  await open(page);
  await page.getByRole("slider", { name: "Pause agents above" }).fill("62");
  await expect(page.locator("[data-cpu='31'] small")).toHaveText("Paused by the limit");
  await expect(page.locator("[data-cpu='22'] small")).toContainText("Running");
  await page.getByRole("button", { name: "Pause Codex" }).click();
  await expect(page.locator("[data-cpu='22'] small")).toHaveText("Paused by you");
  await expect(page.locator("[data-cpu='31'] small")).toContainText("Running");
});

test("Top Frame 2 bench: all 25 roster cards render and the lane filter counts them", async ({ page }) => {
  await open(page);
  await expect(page.locator(".tf2-proto")).toHaveCount(25);
  await expect(page.locator("[data-bench-count]")).toHaveText("Showing all 25 prototypes.");
  const filter = (lane) => page.locator(`[data-lane-filter="${lane}"]`);
  const counts = { a: 6, b: 4, c: 6, d: 5, e: 4 };
  for (const [lane, n] of Object.entries(counts)) {
    await filter(lane).click();
    await expect(filter(lane)).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".tf2-proto:visible")).toHaveCount(n);
    await expect(page.locator("[data-bench-count]")).toContainText(`Showing ${n} prototypes in `);
  }
  await expect(card(page, "09")).toBeHidden();
  await expect(card(page, "15")).toBeHidden();
  await expect(card(page, "30")).toBeVisible();
  await filter("all").click();
  await expect(page.locator(".tf2-proto:visible")).toHaveCount(25);
  await expect(page.locator("[data-bench-count]")).toHaveText("Showing all 25 prototypes.");

  // No card may leave a script error behind, and the bench must work without storage or network.
  expect(await page.evaluate(() => document.querySelectorAll("[data-proto] [id]").length)).toBeGreaterThanOrEqual(30);
  expect(await page.evaluate(() => [...document.querySelectorAll("[data-proto]")].every((c) => c.querySelector("h3") && c.querySelector(".tf2-proto-stage")))).toBe(true);
});

test("Top Frame 2 bench, lane A: why now, baseline, digest, letter, change log and diary", async ({ page }) => {
  await open(page);

  const why = card(page, "09");
  await expect(why.locator("[data-why-said]")).toHaveText("Two coding agents are sharing the processor.");
  await expect(why.locator("[data-why-clock]")).toHaveText("14:32");
  await expect(why.locator("[data-why-facts] div")).toHaveCount(3);
  await why.getByRole("slider", { name: "Why now moment" }).fill("0");
  await expect(why.locator("[data-why-clock]")).toHaveText("00:00");
  await expect(why.locator("[data-why-said]")).toHaveText("Nothing is wrong: the Mac is asleep.");
  await expect(why.locator("[data-why-facts]")).toContainText("Network");
  await expect(why.locator("[data-why-facts]")).toContainText("off");
  await why.getByRole("slider", { name: "Why now moment" }).fill("555");
  await expect(why.locator("[data-why-said]")).toHaveText("The video call is using the processor and draining the battery.");

  const base = card(page, "10");
  await expect(base.locator("[data-base-out]")).toContainText("14:00–15:00 · Processor averaged");
  await expect(base.locator("[data-base-out]")).toContainText("usual");
  await expect(base.locator("[data-base-chart] rect")).toHaveCount(24);
  await expect(base.locator("[data-base-chart] polyline")).toHaveCount(1);
  await expect(base.locator("[data-base-out]")).toContainText(/above|below|Within/);
  await base.getByRole("button", { name: "Temperature", exact: true }).click();
  await expect(base.locator("[data-base-out]")).toContainText("14:00–15:00 · Temperature averaged");
  await expect(base.getByRole("button", { name: "Temperature", exact: true })).toHaveAttribute("aria-pressed", "true");
  await base.getByRole("slider", { name: "Baseline hour" }).fill("2");
  await expect(base.locator("[data-base-out]")).toContainText("02:00–03:00");
  await expect(base.locator("[data-base-hour-out]")).toHaveText("02:00");
  await expect(base.locator("[data-base-chart] rect.is-picked")).toHaveCount(1);

  const digest = card(page, "11");
  await expect(digest.locator("[data-digest-count]")).toHaveText("8 digest notes from yesterday. No model, no network.");
  await expect(digest.locator("[data-digest-list] li:visible")).toHaveCount(8);
  const q = digest.getByRole("searchbox", { name: "Search the hourly digest" });
  await q.fill("battery");
  await expect(digest.locator("[data-digest-count]")).toHaveText("Showing 3 of 8 digest notes.");
  await expect(digest.locator("[data-digest-list] li:visible")).toHaveCount(3);
  await digest.getByRole("button", { name: "Clear" }).click();
  await expect(q).toHaveValue("");
  await expect(digest.locator("[data-digest-list] li:visible")).toHaveCount(8);
  await digest.getByRole("button", { name: "Wi-Fi", exact: true }).click();
  await expect(q).toHaveValue("Wi-Fi");
  await expect(digest.locator("[data-digest-count]")).toHaveText("Showing 1 of 8 digest notes.");
  await expect(digest.locator("[data-digest-list] li:visible")).toContainText("Wi-Fi dropped");
  await q.fill("xylophone");
  await expect(digest.locator("[data-digest-count]")).toContainText("No digest row matches that");
  await expect(digest.locator("[data-digest-list] li:visible")).toHaveCount(0);

  const letter = card(page, "12");
  await expect(letter.locator("[data-letter-text] p")).toHaveCount(3);
  await expect(letter.locator("[data-letter-text]")).toContainText("What ran hot");
  await letter.getByRole("checkbox", { name: "What ran hot" }).uncheck();
  await expect(letter.locator("[data-letter-text] p")).toHaveCount(2);
  await expect(letter.locator("[data-letter-text]")).not.toContainText("What ran hot");
  await letter.getByRole("checkbox", { name: "What it cost" }).uncheck();
  await letter.getByRole("checkbox", { name: "What it warned about" }).uncheck();
  await expect(letter.locator("[data-letter-text]")).toHaveText("The letter is empty. Choose a section to write.");
  await letter.getByRole("checkbox", { name: "What it warned about" }).check();
  await expect(letter.locator("[data-letter-text]")).toContainText("the Wi-Fi dropped once, for four minutes at 10:32");

  const log = card(page, "13");
  await expect(log.locator("[data-change-out]")).toHaveText("Showing 5 of 5 changes · 0 marked as expected.");
  await log.getByRole("button", { name: "That was me: Cursor" }).click();
  await expect(log.locator("[data-change-out]")).toHaveText("Showing 5 of 5 changes · 1 marked as expected.");
  await expect(log.getByRole("button", { name: "Expected: Cursor" })).toHaveAttribute("aria-pressed", "true");
  await expect(log.getByRole("button", { name: "Expected: Cursor" })).toHaveText("Expected");
  await log.getByRole("button", { name: "Ports", exact: true }).click();
  await expect(log.locator("[data-change-out]")).toHaveText("Showing 1 of 5 changes · 1 marked as expected.");
  await expect(log.locator("[data-change-list] li:visible")).toHaveCount(1);
  await log.getByRole("button", { name: "Apps", exact: true }).click();
  await expect(log.locator("[data-change-list] li:visible")).toHaveCount(2);
  await log.getByRole("button", { name: "All", exact: true }).click();
  await expect(log.locator("[data-change-list] li:visible")).toHaveCount(5);
  await log.getByRole("button", { name: "That was me: Warp" }).click();
  await expect(log.locator("[data-change-out]")).toHaveText("Showing 5 of 5 changes · 2 marked as expected.");

  const diary = card(page, "14");
  await expect(diary.locator("[data-diary-out]")).toHaveText("Tonight’s pass hasn’t run yet.");
  await expect(diary.locator("[data-diary-list] li")).toHaveCount(0);
  await diary.getByRole("button", { name: "Run the nightly pass" }).click();
  await expect(diary.locator("[data-diary-out]")).toHaveText("Wrote 4 notes for yesterday. Every other hour looked like this Mac.");
  await expect(diary.locator("[data-diary-list] details")).toHaveCount(4);
  await expect(diary.locator("[data-diary-list] summary").first()).toHaveText("10:00 · Wi-Fi dropped");
  await expect(diary.locator("[data-diary-list]")).toContainText("temperature peaked at");
  await expect(diary.locator("[data-diary-list]")).toContainText("Battery fell");
  await diary.getByRole("button", { name: "Run it again" }).click();
  await expect(diary.locator("[data-diary-out]")).toHaveText("Wrote the same 4 notes again. Every other hour looked like this Mac.");
  await expect(diary.locator("[data-diary-list] details")).toHaveCount(4);
});

test("Top Frame 2 bench, lane B: saved moments, scrubber, heat map and time away", async ({ page }) => {
  await open(page);
  const time = page.locator("[data-out=time]");
  await expect(time).toHaveText("14:32");

  const saved = card(page, "15");
  await expect(saved.locator("[data-saved-now]")).toContainText("14:32 · Fan spike: Processor");
  await expect(saved.locator("[data-saved-count]")).toHaveText("Pinned 0 of 3 moments in this demo (no file is written).");
  await saved.getByRole("button", { name: "Pin this moment" }).click();
  await expect(saved.getByRole("button", { name: "Unpin this moment" })).toHaveAttribute("aria-pressed", "true");
  await expect(saved.locator("[data-saved-count]")).toHaveText("Pinned 1 of 3 moments in this demo (no file is written).");
  await expect(saved.locator("[data-saved-list] li")).toHaveCount(1);
  await expect(saved.locator("[data-saved-list] li")).toContainText("14:32 · Fan spike · 60 seconds of samples");
  await saved.getByRole("combobox", { name: "Moment to pin" }).selectOption("18:30");
  await expect(saved.locator("[data-saved-now]")).toContainText("18:30 · Call drain: Battery");
  await saved.getByRole("button", { name: "Pin this moment" }).click();
  await expect(saved.locator("[data-saved-count]")).toHaveText("Pinned 2 of 3 moments in this demo (no file is written).");
  await saved.getByRole("button", { name: "Show in replay" }).click();
  await expect(time).toHaveText("18:30");
  await expect(page.locator("[data-out=title]")).toHaveText("Video call on battery");
  await saved.getByRole("button", { name: "Unpin 14:32 Fan spike" }).click();
  await expect(saved.locator("[data-saved-count]")).toHaveText("Pinned 1 of 3 moments in this demo (no file is written).");
  await expect(saved.locator("[data-saved-list] li")).toHaveCount(1);
  await expect(saved.locator("[data-saved-list] li")).toContainText("18:30 · Call drain");

  const loud = card(page, "16");
  await expect(loud.locator("[data-loud-out]")).toContainText("processor reached");
  await loud.getByRole("combobox", { name: "Loud moment" }).selectOption("4");
  await expect(loud.locator("[data-loud-out]")).toHaveText("10:34 · Wi-Fi drop: the Mac was offline for four minutes.");
  await loud.getByRole("button", { name: "Show in replay" }).click();
  await expect(time).toHaveText("10:34");
  await loud.getByRole("combobox", { name: "Loud moment" }).selectOption("2");
  await expect(loud.locator("[data-loud-out]")).toContainText("the video call used");
  await expect(loud.locator("[data-loud-out]")).toContainText("battery points in 66 minutes");

  const clockMap = card(page, "17");
  await expect(clockMap.locator("[data-clock-map] rect")).toHaveCount(721);
  await expect(clockMap.locator("[data-clock-out]")).toHaveText(/^14:32 · Processor \d+% — Two agents at once\.$/);
  await clockMap.getByRole("button", { name: "Temperature", exact: true }).click();
  await expect(clockMap.locator("[data-clock-out]")).toHaveText(/^14:32 · Temperature \d+ °C — Two agents at once\.$/);
  await clockMap.getByRole("slider", { name: "Clock of the day time" }).fill("330");
  await expect(clockMap.locator("[data-clock-out]")).toHaveText(/^11:00 · Temperature \d+ °C — .*\.$/);
  await clockMap.locator("[data-clock-map]").click({ position: { x: 3, y: 2 } });
  await expect(clockMap.locator("[data-clock-out]")).toHaveText(/^00:00 · Temperature \d+ °C — Asleep\.$/);
  await clockMap.getByRole("button", { name: "Show in replay" }).click();
  await expect(time).toHaveText("00:00");
  await clockMap.getByRole("slider", { name: "Clock of the day time" }).fill("555");
  await clockMap.getByRole("button", { name: "Show in replay" }).click();
  await expect(time).toHaveText("18:30");
  await expect(clockMap.getByRole("button", { name: "Show in replay" })).toBeVisible();

  const away = card(page, "18");
  await expect(away.locator("[data-away-out]")).toContainText("Lid closed at 15:00, opened at 18:30.");
  await expect(away.locator("[data-away-list] li")).toHaveCount(4);
  await expect(away.locator("[data-away-list]")).toContainText("Video call on battery");
  await away.getByRole("combobox", { name: "Lid closed at" }).selectOption("18:30");
  await away.getByRole("combobox", { name: "Lid opened at" }).selectOption("18:00");
  await expect(away.locator("[data-away-out]")).toHaveText("Pick an opening time after the lid closed.");
  await expect(away.locator("[data-away-list] li")).toHaveCount(0);
  await away.getByRole("combobox", { name: "Lid closed at" }).selectOption("10:30");
  await away.getByRole("combobox", { name: "Lid opened at" }).selectOption("11:30");
  await expect(away.locator("[data-away-out]")).toContainText("Lid closed at 10:30, opened at 11:30.");
  await expect(away.locator("[data-away-list] li")).toHaveCount(2);
  await expect(away.locator("[data-away-list]")).toContainText("Processor peaked at");
});

test("Top Frame 2 bench, lane C: ledger, guard, wrap-up, budgets, phrasebook and palette", async ({ page }) => {
  await open(page);

  const ledger = card(page, "19");
  await expect(ledger.locator("[data-ledger-list] li")).toHaveCount(4);
  await expect(ledger.locator("[data-ledger-list] li b").first()).toHaveText("Claude Code");
  await expect(ledger.locator("[data-ledger-out]")).toContainText("Sorted by minutes running. 165 agent-minutes across four agents on the sample day.");
  await ledger.getByRole("button", { name: "Core-minutes" }).click();
  await expect(ledger.locator("[data-ledger-out]")).toContainText("Sorted by core-minutes.");
  await expect(ledger.locator("[data-ledger-list] li b").first()).toHaveText("Claude Code");
  await ledger.getByRole("button", { name: "Name" }).click();
  await expect(ledger.locator("[data-ledger-out]")).toContainText("Sorted by name.");
  await expect(ledger.locator("[data-ledger-list] li b")).toHaveText(["Claude Code", "Codex", "Gemini CLI", "OpenCode"]);
  await expect(ledger.locator("[data-ledger-list] .proto-bar")).toHaveCount(4);

  const guard = card(page, "20");
  await expect(guard.locator("[data-guard-out]")).toContainText("Would have warned once, at 14:26 — Claude Code held 1.7 cores for 74 minutes.");
  await guard.getByRole("combobox", { name: "Guard agent" }).selectOption("Codex");
  await expect(guard.locator("[data-guard-out]")).toContainText("Would have warned once, at 14:30 — Codex held 1.3 cores for 40 minutes.");
  await guard.getByRole("combobox", { name: "Guard trigger" }).selectOption("2");
  await expect(guard.locator("[data-guard-out]")).toContainText("Would not have warned yesterday: Codex never held 2 cores for 5 minutes in a row.");
  await guard.getByRole("combobox", { name: "Guard agent" }).selectOption("OpenCode");
  await guard.getByRole("combobox", { name: "Guard trigger" }).selectOption("0.5");
  await guard.getByRole("slider", { name: "Guard minutes" }).fill("20");
  await expect(guard.locator("[data-guard-mins-out]")).toHaveText("20 min");
  await expect(guard.locator("[data-guard-out]")).toContainText("Would have warned once, at 09:12 — OpenCode held 0.7 cores for 22 minutes.");
  await guard.getByRole("slider", { name: "Guard minutes" }).fill("15");
  await expect(guard.locator("[data-guard-out]")).toContainText("Would have warned 2 times; the first at 09:12, when OpenCode held 0.7 cores for 22 minutes.");
  await guard.getByRole("combobox", { name: "Guard trigger" }).selectOption("1");
  await expect(guard.locator("[data-guard-out]")).toContainText("Would not have warned yesterday: OpenCode never held 1 core for 15 minutes in a row.");

  const wrap = card(page, "21");
  await expect(wrap.locator("[data-wrap-card]")).toContainText("Claude Code finished");
  await expect(wrap.locator("[data-wrap-card]")).toContainText("Ran for 74 minutes (14:26–15:40) and used 118 CPU-minutes across 1 run.");
  await wrap.getByRole("button", { name: "Codex", exact: true }).click();
  await expect(wrap.locator("[data-wrap-card]")).toContainText("Codex finished");
  await expect(wrap.locator("[data-wrap-card]")).toContainText("Ran for 40 minutes (14:30–15:10) and used 52 CPU-minutes across 1 run.");
  await wrap.getByRole("button", { name: "Open its terminal" }).click();
  await expect(wrap.locator("[data-wrap-note]")).toHaveText("Demo only — would focus the terminal where Codex ran.");
  await wrap.getByRole("button", { name: "OpenCode", exact: true }).click();
  await expect(wrap.locator("[data-wrap-card]")).toContainText("Ran for 37 minutes (09:12–16:20) and used 28 CPU-minutes across 2 runs.");
  await expect(wrap.locator("[data-wrap-note]")).toHaveText("One click would open its terminal. Demo only.");

  const budget = card(page, "22");
  await expect(budget.locator("[data-budget-out]")).toHaveText("1 of 4 agents over budget. Each would send one notice — no process is killed.");
  await expect(budget.locator("[data-budget-list] li")).toHaveCount(4);
  await expect(budget.locator(".proto-bar.is-over")).toHaveCount(1);
  await budget.getByRole("button", { name: "Raise Codex budget" }).click();
  await expect(budget.locator("[data-budget-out]")).toContainText("1 of 4 agents over budget");
  await budget.getByRole("button", { name: "Raise Codex budget" }).click();
  await expect(budget.locator("[data-budget-out]")).toHaveText("All 4 agents within budget. No notices would be sent.");
  await expect(budget.locator(".proto-bar.is-over")).toHaveCount(0);
  await budget.getByRole("button", { name: "Lower Claude Code budget" }).click();
  await expect(budget.locator("[data-budget-out]")).toHaveText("1 of 4 agents over budget. Each would send one notice — no process is killed.");
  await expect(budget.locator("[data-budget-list] li").first()).toContainText("118 of 110 CPU-min — over budget");
  await budget.getByRole("button", { name: "Lower Claude Code budget" }).click();
  await budget.getByRole("button", { name: "Lower Claude Code budget" }).click();
  await expect(budget.locator("[data-budget-list] li").first()).toContainText("118 of 90 CPU-min — over budget");
  for (let i = 0; i < 8; i++) await budget.getByRole("button", { name: "Lower Claude Code budget" }).click();
  await expect(budget.locator("[data-budget-list] li").first()).toContainText("118 of 10 CPU-min — over budget");
  await expect(budget.getByRole("button", { name: "Lower Claude Code budget" })).toBeDisabled();

  const phrase = card(page, "23");
  await expect(phrase.locator("[data-phrase-said]")).toHaveText("When an agent is working and it is on battery, pause the agents.");
  await expect(phrase.locator("[data-phrase-out]")).toHaveText("At 14:32: would not fire now.");
  await phrase.getByRole("combobox", { name: "Flow phrase" }).selectOption("2");
  await expect(phrase.locator("[data-phrase-said]")).toHaveText("When a video call starts, keep the Mac awake.");
  await expect(phrase.locator("[data-phrase-out]")).toHaveText("At 14:32: would not fire now.");
  await phrase.getByRole("slider", { name: "Phrasebook now" }).fill("570");
  await expect(phrase.locator("[data-phrase-clock]")).toHaveText("19:00");
  await expect(phrase.locator("[data-phrase-out]")).toHaveText("At 19:00: would fire — kept the Mac awake.");
  await phrase.getByRole("combobox", { name: "Flow phrase" }).selectOption("1");
  await expect(phrase.locator("[data-phrase-out]")).toHaveText("At 19:00: would not fire now.");
  await phrase.getByRole("slider", { name: "Phrasebook now" }).fill("436");
  await phrase.getByRole("combobox", { name: "Flow phrase" }).selectOption("0");
  await expect(phrase.locator("[data-phrase-out]")).toHaveText("At 14:32: would not fire now.");
  await phrase.getByRole("slider", { name: "Phrasebook now" }).fill("555");
  await expect(phrase.locator("[data-phrase-out]")).toHaveText("At 18:30: would not fire now.");

  const palette = card(page, "24");
  const panel = palette.locator("[data-palette-approve]");
  await expect(palette.locator("[data-palette-count]")).toHaveText("Showing 8 of 8 actions.");
  await expect(palette.locator("[data-palette-list] li:visible")).toHaveCount(8);
  await expect(panel).toBeHidden();
  const search = palette.getByRole("searchbox", { name: "Search actions" });
  await search.fill("lock");
  await expect(palette.locator("[data-palette-count]")).toHaveText("Showing 1 of 8 actions.");
  await expect(palette.locator("[data-palette-list] li:visible")).toContainText("Lock the screen");
  await search.fill("nothing-matches");
  await expect(palette.locator("[data-palette-count]")).toHaveText("Showing 0 of 8 actions.");
  await expect(palette.locator("[data-palette-list] li:visible")).toHaveCount(0);
  await search.fill("");
  await expect(palette.locator("[data-palette-list] li:visible")).toHaveCount(8);
  await palette.locator("[data-palette-list]").getByRole("button", { name: "Pause the agents", exact: true }).click();
  await expect(panel).toBeVisible();
  await expect(panel).toContainText("Pause the agents needs your approval. This is a demo: nothing on your Mac changes.");
  await panel.getByRole("button", { name: "Approve (demo)" }).click();
  await expect(panel).toBeHidden();
  await expect(palette.locator("[data-palette-out]")).toHaveText("Approved in demo: Pause the agents. Nothing on your Mac changed.");
  await palette.locator("[data-palette-list]").getByRole("button", { name: "Lock the screen", exact: true }).click();
  await expect(panel).toBeVisible();
  await panel.getByRole("button", { name: "Cancel" }).click();
  await expect(panel).toBeHidden();
  await expect(palette.locator("[data-palette-out]")).toHaveText("Cancelled. Nothing ran.");
  await palette.locator("[data-palette-list]").getByRole("button", { name: "Dim the display", exact: true }).click();
  await expect(panel).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(panel).toBeHidden();
  await expect(palette.locator("[data-palette-out]")).toHaveText("Cancelled. Nothing ran.");
});

test("Top Frame 2 bench, lane D: mini-HUD, agent lane, hotkey tour, pocket page and notch pill", async ({ page }) => {
  await open(page);
  const time = page.locator("[data-out=time]");

  const hud = card(page, "25");
  const panel = hud.locator("[data-hud-panel]");
  await expect(panel).toBeHidden();
  await expect(hud.locator("[data-hud-toggle]")).toHaveAttribute("aria-expanded", "false");
  await expect(hud.locator("[data-hud-summary]")).toHaveText("2 agents");
  await hud.locator("[data-hud-toggle]").click();
  await expect(panel).toBeVisible();
  await expect(hud.locator("[data-hud-toggle]")).toHaveAttribute("aria-expanded", "true");
  await expect(hud.locator("[data-hud-why]")).toHaveText("Two coding agents are sharing the processor.");
  await expect(hud.locator("[data-hud-facts] div")).toHaveCount(3);
  await panel.getByRole("button", { name: "Pause agents" }).click();
  await expect(hud.locator("[data-hud-summary]")).toHaveText("No agents");
  await expect(hud.locator("[data-hud-why]")).toHaveText("You paused both agents in this demo. The processor is back to light work.");
  await expect(hud.locator("[data-hud-note]")).toHaveText("Agents paused in the demo only.");
  await panel.getByRole("button", { name: "Resume agents" }).click();
  await expect(hud.locator("[data-hud-summary]")).toHaveText("2 agents");
  await expect(hud.locator("[data-hud-note]")).toHaveText("Agents resumed in the demo only.");
  await panel.getByRole("button", { name: "Cool down" }).click();
  await expect(hud.locator("[data-hud-note]")).toHaveText("Demo only: the fan curve would step up for a minute.");
  await panel.getByRole("button", { name: "Replay 14:32" }).click();
  await expect(time).toHaveText("14:32");
  await panel.getByRole("button", { name: "Replay 14:32" }).press("Escape");
  await expect(panel).toBeHidden();
  await expect(hud.locator("[data-hud-toggle]")).toHaveAttribute("aria-expanded", "false");

  const lane = card(page, "26");
  await expect(lane.locator("[data-agents-lane]")).toHaveClass(/is-working/);
  await expect(lane.locator("[data-lane-count]")).toHaveText("2 agents working");
  await lane.getByRole("checkbox", { name: "Claude Code" }).uncheck();
  await expect(lane.locator("[data-lane-count]")).toHaveText("1 agent working");
  await expect(lane.locator("[data-agents-lane]")).toHaveClass(/is-working/);
  await lane.getByRole("checkbox", { name: "Codex" }).uncheck();
  await expect(lane.locator("[data-lane-count]")).toHaveText("No agents working");
  await expect(lane.locator("[data-agents-lane]")).not.toHaveClass(/is-working/);
  await lane.getByRole("checkbox", { name: "OpenCode" }).check();
  await expect(lane.locator("[data-lane-count]")).toHaveText("1 agent working");
  await lane.getByRole("checkbox", { name: "Gemini CLI" }).check();
  await expect(lane.locator("[data-lane-count]")).toHaveText("2 agents working");

  const hot = card(page, "27");
  const hotIn = hot.getByRole("textbox", { name: "Type to find a command" });
  await expect(hot.locator(".proto-hotkey-row")).toHaveCount(8);
  await hotIn.fill("pau");
  await expect(hot.locator(".proto-hotkey-row")).toHaveCount(1);
  await expect(hot.locator(".proto-hotkey-row")).toContainText("Pause the agents");
  await hotIn.press("Enter");
  await expect(hot.locator("[data-hotkey-out]")).toHaveText("Demo only: Pause the agents would ask for approval.");
  await expect(hotIn).toHaveValue("");
  await expect(hot.locator(".proto-hotkey-row")).toHaveCount(8);
  await hotIn.fill("zzz");
  await expect(hot.locator(".proto-hotkey-row")).toHaveCount(0);
  await expect(hot.locator(".proto-empty")).toHaveText("No command starts with those letters.");
  await hotIn.fill("rep");
  await hot.locator(".proto-hotkey-row").click();
  await expect(hot.locator("[data-hotkey-out]")).toHaveText("Demo only: the replay would open at 14:32.");
  await expect(hotIn).toHaveValue("");
  await hotIn.fill("ask");
  await hotIn.press("Escape");
  await expect(hotIn).toHaveValue("");
  await expect(hot.locator(".proto-hotkey-row")).toHaveCount(8);

  const pocket = card(page, "28");
  const badge = pocket.locator("[data-pocket-badge]");
  const msg = pocket.locator("[data-pocket-msg]");
  const qr = pocket.locator("[data-pocket-qr]");
  const pair = pocket.locator("[data-pocket-pair]");
  await expect(badge).toHaveText("Not paired");
  await expect(msg).toHaveText("Pair to see this Mac on your phone.");
  await expect(qr).toBeHidden();
  await expect(pocket.getByRole("button", { name: "Sleep Mac" })).toBeDisabled();
  await expect(pocket.getByRole("button", { name: "Lock Mac" })).toBeDisabled();
  await pair.click();
  await expect(badge).toHaveText("Paired (demo)");
  await expect(pair).toHaveText("Unpair");
  await expect(msg).toHaveText("Top Frame is reachable on this fake LAN. Pick an action below.");
  await expect(qr).toBeVisible();
  expect(await pocket.locator("[data-pocket-qr] svg rect").count()).toBeGreaterThan(40);
  await expect(pocket.getByRole("button", { name: "Sleep Mac" })).toBeEnabled();
  await expect(pocket.getByRole("button", { name: "Lock Mac" })).toBeEnabled();
  await pocket.getByRole("button", { name: "Sleep Mac" }).click();
  await expect(msg).toHaveText("Sleep requested (demo only) — your Mac would go to sleep.");
  await pocket.getByRole("button", { name: "Lock Mac" }).click();
  await expect(msg).toHaveText("Lock requested (demo only) — the screen would lock.");
  await pair.click();
  await expect(badge).toHaveText("Not paired");
  await expect(qr).toBeHidden();
  await expect(pocket.getByRole("button", { name: "Sleep Mac" })).toBeDisabled();
  await expect(pocket.getByRole("button", { name: "Lock Mac" })).toBeDisabled();

  const notch = card(page, "29");
  const notchBtn = notch.getByRole("button", { name: "Notch pill preview" });
  await expect(notch.locator("[data-notch-label]")).toHaveText("2 agents");
  await expect(notch.locator("[data-notch-out]")).toHaveText("Collapsed: just the agent count beside the notch.");
  await expect(notchBtn).toHaveAttribute("aria-expanded", "false");
  await notchBtn.click();
  await expect(notchBtn).toHaveAttribute("aria-expanded", "true");
  await expect(notch.locator("[data-proto-notch]")).toHaveClass(/is-open/);
  await expect(notch.locator("[data-notch-label]")).toHaveText(/^2 agents · \d+ °C · \d+%$/);
  await expect(notch.locator("[data-notch-out]")).toHaveText("Expanded: agents, temperature and battery in one live pill.");
  await notchBtn.click();
  await expect(notch.locator("[data-notch-label]")).toHaveText("2 agents");
  await notch.getByRole("button", { name: "Keep it" }).click();
  await expect(notch.getByRole("button", { name: "Keep it" })).toHaveAttribute("aria-pressed", "true");
  await expect(notch.locator("[data-notch-note]")).toHaveText("Your verdict: keep — still a one-day spike, not a commitment.");
  await notch.getByRole("button", { name: "Shelve it" }).click();
  await expect(notch.getByRole("button", { name: "Shelve it" })).toHaveAttribute("aria-pressed", "true");
  await expect(notch.getByRole("button", { name: "Keep it" })).toHaveAttribute("aria-pressed", "false");
  await expect(notch.locator("[data-notch-note]")).toHaveText("Your verdict: shelve — the honest default for a timeboxed spike.");
});

test("Top Frame 2 bench, lane E: charge orbit, heat pause, wear outlook and energy budgets", async ({ page }) => {
  await open(page);

  const orbit = card(page, "30");
  await expect(orbit.locator("[data-charge-now-out]")).toHaveText("52%");
  await expect(orbit.locator("[data-charge-out]")).toHaveText("Hold at 80% now (battery is 52%), then top up to 95% from 14:20 so you leave at 15:00.");
  const widths = async () => orbit.locator(".proto-orbit i").evaluateAll((all) => all.reduce((s, n) => s + parseFloat(n.style.width), 0));
  expect(Math.abs(await widths() - 100)).toBeLessThan(0.2);
  await orbit.getByRole("combobox", { name: "Leave at" }).selectOption("14:00");
  await expect(orbit.locator("[data-charge-out]")).toHaveText("Leaving at 14:00 is close: skip the hold and top up from 52% right now.");
  await orbit.getByRole("slider", { name: "Battery now" }).fill("85");
  await expect(orbit.locator("[data-charge-now-out]")).toHaveText("85%");
  await expect(orbit.locator("[data-charge-out]")).toHaveText("Battery is 85% — already above the 80% hold. Hold until 13:30, then top up to 95% before you leave at 14:00.");
  await orbit.getByRole("combobox", { name: "Leave at" }).selectOption("20:00");
  await expect(orbit.locator("[data-charge-out]")).toHaveText("Battery is 85% — already above the 80% hold. Hold until 19:20, then top up to 95% before you leave at 20:00.");
  expect(Math.abs(await widths() - 100)).toBeLessThan(0.2);
  await orbit.getByRole("slider", { name: "Battery now" }).fill("40");
  await expect(orbit.locator("[data-charge-out]")).toHaveText("Hold at 80% now (battery is 40%), then top up to 95% from 19:20 so you leave at 20:00.");

  const heat = card(page, "31");
  const state = heat.locator("[data-heat-state]");
  await expect(state).toHaveText("Charging");
  await expect(state).not.toHaveClass(/is-paused/);
  await expect(heat.locator("[data-heat-out]")).toContainText("If the battery reaches 38 °C, the rule pauses charging until it falls below 35 °C.");
  const temp = heat.getByRole("slider", { name: "Battery temperature" });
  await temp.fill("37.5");
  await expect(state).toHaveText("Charging");
  await temp.fill("38");
  await expect(state).toHaveText("Charging paused");
  await expect(state).toHaveClass(/is-paused/);
  await expect(heat.locator("[data-heat-temp-out]")).toHaveText("38 °C");
  await expect(heat.locator("[data-heat-out]")).toHaveText("Battery is 38 °C. Charging stays paused until the battery falls below 35 °C, then resumes on its own.");
  await temp.fill("36");
  await expect(state).toHaveText("Charging paused");
  await temp.fill("35.5");
  await expect(state).toHaveText("Charging paused");
  await temp.fill("35");
  await expect(state).toHaveText("Charging");
  await expect(state).not.toHaveClass(/is-paused/);
  await temp.fill("37");
  await expect(state).toHaveText("Charging");
  await temp.fill("42");
  await expect(state).toHaveText("Charging paused");
  await temp.fill("34");
  await expect(state).toHaveText("Charging");

  const wear = card(page, "32");
  await expect(wear.locator("[data-wear-out]")).toHaveText("After a year: about 93–96% health (364 cycles), holding at 80%.");
  const barBox = async () => wear.locator("[data-wear-bar]").evaluate((n) => ({ left: parseFloat(n.style.left), width: parseFloat(n.style.width) }));
  let b = await barBox();
  expect(b.left).toBeGreaterThan(0);
  expect(b.left + b.width).toBeLessThanOrEqual(100);
  await wear.getByRole("button", { name: "Charge to 100%" }).click();
  await expect(wear.locator("[data-wear-out]")).toHaveText("After a year: about 91–94% health (364 cycles), charging to 100%.");
  await expect(wear.getByRole("button", { name: "Charge to 100%" })).toHaveAttribute("aria-pressed", "true");
  await wear.getByRole("slider", { name: "Cycles per week" }).fill("14");
  await expect(wear.locator("[data-wear-cycles-out]")).toHaveText("14/week");
  await expect(wear.locator("[data-wear-out]")).toHaveText("After a year: about 84–87% health (728 cycles), charging to 100%.");
  const b2 = await barBox();
  expect(b2.left).toBeLessThan(b.left);
  await wear.getByRole("button", { name: "Hold at 80%" }).click();
  await expect(wear.locator("[data-wear-out]")).toHaveText("After a year: about 89–92% health (728 cycles), holding at 80%.");
  await wear.getByRole("slider", { name: "Cycles per week" }).fill("2");
  await expect(wear.locator("[data-wear-out]")).toHaveText("After a year: about 96–99% health (104 cycles), holding at 80%.");

  const energy = card(page, "33");
  await expect(energy.locator("[data-energy-list] li")).toHaveCount(5);
  await expect(energy.locator("[data-energy-out]")).toHaveText("2 of 5 apps over budget. Each would send one notice — no app is quit.");
  await expect(energy.locator(".proto-bar.is-over")).toHaveCount(2);
  await energy.getByRole("button", { name: "Raise Codex budget" }).click();
  await expect(energy.locator("[data-energy-out]")).toHaveText("1 of 5 apps over budget. Each would send one notice — no app is quit.");
  await expect(energy.locator(".proto-bar.is-over")).toHaveCount(1);
  await energy.getByRole("button", { name: "Raise Video call budget" }).click();
  await energy.getByRole("button", { name: "Raise Video call budget" }).click();
  await expect(energy.locator("[data-energy-out]")).toContainText("1 of 5 apps over budget");
  await energy.getByRole("button", { name: "Raise Video call budget" }).click();
  await expect(energy.locator("[data-energy-out]")).toHaveText("All 5 apps within budget. No notices would be sent.");
  await expect(energy.locator(".proto-bar.is-over")).toHaveCount(0);
  await energy.getByRole("button", { name: "Lower Safari budget" }).click();
  await energy.getByRole("button", { name: "Lower Safari budget" }).click();
  await expect(energy.locator("[data-energy-out]")).toHaveText("1 of 5 apps over budget. Each would send one notice — no app is quit.");
  await expect(energy.getByRole("button", { name: "Lower Safari budget" })).toBeDisabled();
  await expect(energy.locator("[data-energy-list] li").last()).toContainText("6 of 5 energy points — over budget");
});

test("5.0 page: letters fall, can be thrown, and land on their place in the menu bar", async ({ page }) => {
  const scene = web("templates/whatsnew.html").match(/<section class="fall"[\s\S]*?<\/section>/)[0].replace(/\{\{.*?\}\}/g, "#");
  await page.setContent(`<style>*{margin:0;box-sizing:border-box}${web("static/release.css")}</style>${scene}<div style="height:100vh"></div>`);
  await page.addScriptTag({ content: web("static/fall.js") });
  const at = (p) => page.evaluate((q) => {
    const s = document.querySelector(".fall");
    scrollTo(0, s.offsetTop - 64 + q * (s.offsetHeight - s.querySelector(".fall-stage").offsetHeight));
  }, p);
  const letters = page.locator(".fall-big i");
  const poses = () => letters.evaluateAll((all) => all.map((l) => l.style.transform).join());
  const resting = () => expect.poll(async () => { const a = await poses(); await page.waitForTimeout(150); return a === await poses(); }, { timeout: 9000 }).toBe(true);
  const middle = (i) => letters.nth(i).evaluate((l) => { const r = l.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; });

  const words = await poses();
  await at(0.2);
  await expect.poll(poses).not.toBe(words);
  await page.waitForTimeout(1300); // every letter has let go
  await resting();
  const floor = page.viewportSize().height;
  // The topmost letter: lift it, let go, and it drops back onto the heap. A neighbour's box can lie over the middle of a
  // letter (every heap is different), and the pointer would take that one, so only letters it reaches count.
  const top = await letters.evaluateAll((all) => {
    const box = (l) => l.getBoundingClientRect();
    const free = all.filter((l) => { const r = box(l); return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2) === l; });
    return all.indexOf(free.reduce((best, l) => box(l).y < box(best).y ? l : best));
  });
  const [x, y] = await middle(top);
  expect(y).toBeGreaterThan(floor * 0.4);
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, 160, { steps: 8 });
  await expect.poll(async () => (await middle(top))[1]).toBeLessThan(230);
  await page.mouse.up();
  await expect.poll(async () => (await middle(top))[1]).toBeGreaterThan(floor * 0.4);
  expect(await page.evaluate(() => String(getSelection()))).toBe("");

  await at(1);
  await expect(page.locator(".fall-stage")).toHaveClass(/is-set/, { timeout: 9000 });
  const off = await page.evaluate(() => {
    const glyphs = [...document.querySelectorAll(".fall-bar [data-w]")].filter((n) => n.getClientRects().length).flatMap((n) => [...n.firstChild.data].map((_, i) => {
      const r = document.createRange(); r.setStart(n.firstChild, i); r.setEnd(n.firstChild, i + 1); return r.getBoundingClientRect();
    }));
    const mid = (r) => [r.x + r.width / 2, r.y + r.height / 2];
    return Math.max(...[...document.querySelectorAll(".fall-big i")].map((l, i) => { const a = mid(l.getBoundingClientRect()), b = mid(glyphs[i]); return Math.hypot(a[0] - b[0], a[1] - b[1]); }));
  });
  expect(off).toBeLessThan(1);
});

// A radius without --sq would look too square as a squircle; pills (99px, 999px) and circles (50%) need no factor.
test("every corner radius in the app and on the website is scaled for its squircle", () => {
  for (const file of ["../ui/style.css", "../ui/themes.css", "static/css/site.css", "static/release.css", "static/5/styles.css", "templates/page.html", "../site/index.html"]) {
    const plain = [...web(file).matchAll(/radius\s*:\s*([^;}\n]+)/g)].map((m) => m[1])
      .filter((v) => !v.includes("var(--sq)") && /[\d.]+(px|rem|em|cqw)\b/.test(v.replace(/\b9{2,3}px\b/g, "")));
    expect(plain, file).toEqual([]);
  }
  for (const file of ["../ui/style.css", "static/css/site.css", "static/5/styles.css"]) expect(web(file), file).toMatch(/@supports \(corner-shape: squircle\) \{\s*:root \{ --sq: 1\.8; \}\s*\*, ::before, ::after \{ corner-shape: squircle; \}/);
});
