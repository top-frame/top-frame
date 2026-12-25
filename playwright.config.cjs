const { defineConfig } = require("@playwright/test");

// TOPFRAME_TEST_PORT: another checkout (or the mock preview) may already hold the default port.
const origin = `http://127.0.0.1:${process.env.TOPFRAME_TEST_PORT || 8791}`;

module.exports = defineConfig({
  testDir: "tests",
  use: {
    baseURL: origin,
    launchOptions: {
      // A pre-built Chromium binary (e.g. TOPFRAME_TEST_EXECUTABLE=/tmp/chromium) so the suite
      // runs where Playwright's own browser downloads are not available.
      executablePath: process.env.TOPFRAME_TEST_EXECUTABLE || undefined,
      args: process.env.TOPFRAME_TEST_EXECUTABLE ? ["--no-sandbox"] : undefined,
    },
  },
  // WebKit is the engine WKWebView uses in the app, so the same specs run under both.
  projects: [
    {
      name: "chromium",
      use: { browserName: "chromium", channel: process.env.TOPFRAME_TEST_BROWSER || undefined },
    },
    { name: "webkit", use: { browserName: "webkit" } },
  ],
  webServer: {
    command: `python3 -m http.server --bind 127.0.0.1 --directory ui ${new URL(origin).port}`,
    url: origin,
  },
});
