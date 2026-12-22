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
  await at(0.4);
  await expect.poll(poses).not.toBe(words);
  await page.waitForTimeout(1300); // every letter has let go
  await resting();
  const floor = page.viewportSize().height;
  // The topmost letter: lift it, let go, and it drops back onto the heap.
  const top = await letters.evaluateAll((all) => all.reduce((best, l, i) => l.getBoundingClientRect().y < all[best].getBoundingClientRect().y ? i : best, 0));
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
