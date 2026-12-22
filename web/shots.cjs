// Renders the pictures used by the website and the README from the app's own interface (ui/ in demo mode,
// sample data), headless. Run it from the repository root after the interface changed:
//   node web/shots.cjs            all pictures
//   node web/shots.cjs hide       only those whose name contains "hide"; "social" is the link preview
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
  ["settings-hide", "mock-settings", "hide", SETTINGS, ["light", "dark"]],
  ["settings-awake", "mock-settings", "awake", SETTINGS, ["light", "dark"]],
  ["settings-battery", "mock-settings", "battery", SETTINGS, ["light", "dark"]],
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
  if (!process.argv[2] || "social".includes(process.argv[2])) {
    const file = (name) => `data:image/${path.extname(name).slice(1)};base64,${fs.readFileSync(path.join(__dirname, "static", name)).toString("base64")}`;
    const page = await browser.newPage({ viewport: { width: 1280, height: 640 } });
    await page.setContent(`<style>
      body { margin: 0; height: 640px; overflow: hidden; position: relative; color: #fff; font-family: -apple-system, sans-serif; background: linear-gradient(200deg, #55719d 0, #3c4f7c 45%, #2c2f52 100%); }
      .bar { height: 42px; background: url(${file("shots/menubar.webp")}) right / auto 42px no-repeat; }
      .say { position: absolute; left: 80px; top: 150px; width: 560px; }
      h1 { margin: 26px 0 16px; font-size: 76px; line-height: 1; letter-spacing: -.03em; }
      p { margin: 0; font-size: 32px; line-height: 1.35; } p + p { margin-top: 24px; font-size: 24px; opacity: .85; }
      .window { position: absolute; left: 760px; top: 66px; width: 420px; border-radius: 14px; box-shadow: 0 24px 60px rgb(10 12 40 / .5); }
    </style><div class="bar"></div><div class="say"><img src="${file("icons/icon-192.png")}" width="88"><h1>Top Frame</h1>
    <p>Hide menu bar icons, watch your Mac, keep it awake.</p><p>Free and open source</p></div><img class="window" src="${file("shots/overview-light.webp")}">`);
    await page.waitForTimeout(300);
    for (const to of ["static/images/social.png", "../docs/social-preview.png"]) await page.screenshot({ path: path.join(__dirname, to) });
    console.log("social.png");
  }
  await browser.close();
  server.close();
})();
