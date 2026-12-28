cask "top-frame" do
  version "5.1.11"
  sha256 "4d7dbbb8086fc6c1a4109fee6b5b8d3e0554b605381db7eb34721d9cf8c4782f"

  url "https://github.com/top-frame/top-frame/releases/download/v#{version}/Top-Frame-#{version}-macOS.dmg"
  name "Top Frame"
  desc "Hides menu bar icons and monitors system stats, network and ping"
  homepage "https://github.com/top-frame/top-frame"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on macos: :monterey

  app "Top Frame.app"

  # The app is ad-hoc signed, not notarized. Clear the download quarantine so Gatekeeper does not
  # block the first launch ("Top Frame is damaged" / "cannot be opened").
  # Homebrew 7 uses the postflight_steps DSL for install steps; `run` is the same command as
  # `system_command`.
  postflight_steps do
    run "/usr/bin/xattr",
        args: ["-dr", "com.apple.quarantine", "{{appdir}}/Top Frame.app"],
        sudo: false
  end

  zap trash: [
    "~/Library/Application Support/io.github.ollama123.barwatch",
    "~/Library/Caches/io.github.ollama123.barwatch",
    "~/Library/Preferences/io.github.ollama123.barwatch.plist",
    "~/Library/WebKit/io.github.ollama123.barwatch",
  ]
end
