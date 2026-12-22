// Renders the pictures used by the website and the README from the app's own interface (ui/ in demo mode,
// sample data), headless. Run it from the repository root after the interface changed:
//   node web/shots.cjs            all pictures
//   node web/shots.cjs hide       only those whose name contains "hide"
// UI=<folder> renders another copy of ui/. The menu bar strip (menubar.webp) is a real photo, not made here.
const { chromium } = require("@playwright/test");
const fs = require("fs");
const http = require("http");
const path = require("path");

const ui = path.resolve(process.env.UI || path.join(__dirname, "../ui"));
const out = path.join(__dirname, "static/shots");
const DASH = [440, 780], SETTINGS = [900, 640];
// name, mock page, Settings section, window size, themes
const SHOTS = [
  ["overview", "mock", "", DASH, ["light", "dark"]],
  ["network", "mock-net", "", DASH, ["light", "dark"]],
  ["processes", "mock-proc", "", DASH, ["light", "dark"]],
  ["tools", "mock-tools", "", DASH, ["light", "dark"]],
  ["settings-menubar", "mock-settings", "menubar", SETTINGS, ["light", "dark"]],
  ["settings-hide", "mock-settings", "hide", SETTINGS, ["light", "dark"]],
  ["settings-awake", "mock-settings", "awake", SETTINGS, ["light", "dark"]],
  ["settings-battery", "mock-settings", "battery", SETTINGS, ["light", "dark"]],
  ["settings-plugins", "mock-settings", "plugins", SETTINGS, ["light", "dark"]],
];
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".png": "image/png" };

(async () => {
  const server = http.createServer((req, res) => {
    const file = path.join(ui, path.normalize(new URL(req.url, "http://x").pathname));
    fs.readFile(file, (err, body) => {
      res.writeHead(err ? 404 : 200, { "content-type": TYPES[path.extname(file)] || "application/octet-stream" });
      res.end(err ? "" : body);
    });
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  const origin = `http://127.0.0.1:${server.address().port}`;
  const browser = await chromium.launch({ headless: true });
  const encoder = await browser.newPage();
  for (const [name, hash, section, [width, height], themes] of SHOTS) {
    if (process.argv[2] && !name.includes(process.argv[2])) continue;
    for (const theme of themes) {
      const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 2, colorScheme: theme, reducedMotion: "reduce" });
      const page = await context.newPage();
      // The same sample curve every time, so an unchanged interface gives an unchanged picture.
      await page.addInitScript((s) => {
        let seed = 7;
        Math.random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
        if (s) sessionStorage.setItem("bw-section", s);
      }, section);
      await page.goto(`${origin}/index.html#${hash}`);
      await page.waitForTimeout(1800);
      const png = (await page.screenshot()).toString("base64");
      // Chromium also writes WebP; the window's round corners are cut here.
      const webp = await encoder.evaluate(async (data) => {
        const img = new Image();
        img.src = `data:image/png;base64,${data}`;
        await img.decode();
        const canvas = Object.assign(document.createElement("canvas"), { width: img.width, height: img.height });
        const c = canvas.getContext("2d");
        c.roundRect(0, 0, img.width, img.height, 28);
        c.clip();
        c.drawImage(img, 0, 0);
        return canvas.toDataURL("image/webp", 0.86).split(",")[1];
      }, png);
      const bytes = Buffer.from(webp, "base64");
      fs.writeFileSync(path.join(out, `${name}-${theme}.webp`), bytes);
      console.log(`${name}-${theme}.webp ${Math.round(bytes.length / 1024)} KB`);
      await context.close();
    }
  }
  await browser.close();
  server.close();
})();
