const { chromium } = require("playwright");
const { once } = require("node:events");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");
const zlib = require("node:zlib");

const root = path.resolve(process.argv[2], "ui");
const mime = { ".js": "text/javascript", ".css": "text/css", ".html": "text/html", ".png": "image/png" };
const server = http.createServer((req, res) => {
  const file = path.join(root, new URL(req.url, "http://localhost").pathname);
  if (!file.startsWith(root + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
    res.writeHead(404).end();
    return;
  }
  res.setHeader("Content-Type", mime[path.extname(file)] || "application/octet-stream");
  fs.createReadStream(file).pipe(res);
});

const median = values => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];

async function main() {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const browser = await chromium.launch({
    executablePath: process.env.TOPFRAME_TEST_EXECUTABLE || undefined,
    args: ["--disable-gpu"],
  });
  try {
    const page = await browser.newPage({ viewport: { width: 420, height: 560 } });
    await page.addInitScript(() => localStorage.setItem("bw-view", "detailed"));
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html#mock`);
    await page.locator("#p-ov .card").first().waitFor();
    const series = await page.evaluate(async () => {
      const pane = document.getElementById("p-ov");
      if (!pane || pane.scrollHeight <= pane.clientHeight) throw Error("Overview fixture cannot scroll");
      const nextFrame = () => new Promise(requestAnimationFrame);
      async function sample(count, scroll) {
        const deltas = [];
        let previous = await nextFrame();
        for (let i = 0; i < count; i++) {
          if (scroll) pane.scrollTop = (i * 10) % (pane.scrollHeight - pane.clientHeight + 1);
          const now = await nextFrame();
          deltas.push(now - previous);
          previous = now;
        }
        return deltas.sort((a, b) => a - b);
      }
      await sample(20, true);
      const idle = await sample(40, false);
      const interval = idle[20];
      if (interval < 4 || interval > 34) throw Error("Unusable idle frame cadence");
      const trials = [];
      for (let i = 0; i < 3; i++) {
        const frames = await sample(120, true);
        trials.push({
          p95: frames[Math.ceil(frames.length * 0.95) - 1],
          slow: 100 * frames.filter(time => time > interval * 1.5).length / frames.length,
        });
      }
      return trials;
    });
    const bytes = fs.readdirSync(root).filter(name => /\.(js|css|html)$/.test(name))
      .reduce((size, name) => size + zlib.gzipSync(fs.readFileSync(path.join(root, name))).length, 0);
    console.log(JSON.stringify({ metrics: {
      dashboard_gzip_bytes: bytes,
      scroll_p95_ms: median(series.map(trial => trial.p95)),
      slow_frame_pct: median(series.map(trial => trial.slow)),
    }, trials: series }));
  } finally {
    await browser.close();
  }
}

main().catch(error => {
  console.error(error);
  process.exitCode = 1;
}).finally(() => server.close());
