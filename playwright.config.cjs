const { defineConfig } = require("@playwright/test");

module.exports = defineConfig({
  testDir: "tests",
  use: {
    baseURL: "http://127.0.0.1:8791",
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
    command: "python3 -m http.server --bind 127.0.0.1 --directory ui 8791",
    url: "http://127.0.0.1:8791",
  },
});
