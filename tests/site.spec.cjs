const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test, expect } = require("@playwright/test");

const web = (file) => readFileSync(join(__dirname, "../web", file), "utf8");

// The templates need Zola, so the test keeps only their HTML: the demos themselves use no template values.
async function open(page) {
  const main = web("templates/top-frame-2.html").split("{% block main %}")[1]
    .replace('{% include "tf2-replay.html" %}', web("templates/tf2-replay.html"))
    .replace(/\{\{.*?\}\}/g, "#").replace(/\{%.*?%\}/g, "");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setContent(main);
  await page.addScriptTag({ content: web("static/tf2.js") });
}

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
