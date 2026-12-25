# Contributing

Thanks for helping. Top Frame stays small on purpose: **every feature has to justify its memory and
CPU.** Ideas are welcome; the smallest version of an idea is the one that ships.

## Setup

You need **Rust (stable)** and the **Xcode command line tools** on macOS. The oldest supported Rust is the
`rust-version` in `src-tauri/Cargo.toml`; CI also checks the code on that toolchain, so code that
needs a newer compiler fails the step "Check on the minimum Rust version". Windows and Linux build
from the same tree; see [docs/PLATFORMS.md](docs/PLATFORMS.md) for what each one supports.

```bash
git clone https://github.com/top-frame/top-frame && cd top-frame
npm install                      # the Tauri CLI and the browser tests
cargo test --manifest-path src-tauri/Cargo.toml --features custom-protocol
cargo run  --manifest-path src-tauri/Cargo.toml --features custom-protocol      # the tray process
```

**Windows:** Rust with the MSVC toolchain and the Visual Studio C++ build tools. Run the same commands
in PowerShell. `cargo check --target x86_64-pc-windows-msvc` cross-checks from another machine (it
needs LLVM's `llvm-rc` on the path for the resource step).

**Linux:** Rust plus the WebKitGTK 4.1, GTK 3 and libayatana-appindicator development packages. The
exact `apt` list is in `.github/workflows/platforms.yml`. Put `pkg-config` on the path, or the
GTK-based crates fail to build.

Platform code lives in `src-tauri/src/platform/`. Unix calls go through `platform::proc`, and a
macOS-only module gets a Windows/Linux stand-in in `platform/stubs/`. Keep the macOS path compiling:
`cargo clippy --features custom-protocol -- -D warnings` must pass on every platform you touch.

Debug build with a visible window and status-item logs:

```bash
TOPFRAME_DEBUG=1 cargo run --manifest-path src-tauri/Cargo.toml --features custom-protocol -- --show
```

## Design the UI without the app

The UI is plain HTML, CSS and JS — no framework and no build step. Serve it and open the mock:

```bash
python3 -m http.server -d ui 8000
```

Then open <http://localhost:8000/#mock> (popover), `#mock-settings`, `#mock-welcome`, or
`#mock-net` / `#mock-proc` / `#mock-tools`. The mock backend in `ui/mock.js` returns fake data and is
never active inside the app.

## Preview the website

The website is built from `web/` with [Zola](https://www.getzola.org/documentation/getting-started/installation/)
**0.23.6**, the version `.github/workflows/pages.yml` pins. Install that exact version, then serve the
site with live reload (it listens on <http://127.0.0.1:1111>):

```bash
zola --root web serve
zola --root web build        # the same build CI runs; output goes to web/public
```

Guide and page text lives in [`web/content/`](web/content/), and templates in `web/templates/`.
The `/app` demo is not part of `zola serve`: the Pages job copies `ui/` into `web/public/app` after the
build. To see it locally, run `mkdir -p web/public/app && cp -r ui/. web/public/app/` after `build`.
Do not commit `web/public`.

## Layout

| Path | What |
| --- | --- |
| `src-tauri/src/app.rs` | tray process: state, sampler thread, menu, hide logic, command dispatcher |
| `src-tauri/src/bar.rs`, `widget.rs` | status items and the tiny template-image renderer |
| `src-tauri/src/stats.rs`, `mach.rs`, `iokit.rs`, `wifi.rs` | system sampling |
| `src-tauri/src/ping.rs`, `dns.rs`, `history.rs`, `alerts.rs`, `tools.rs` | network monitor and on-demand tools |
| `src-tauri/src/hide.rs`, `switches.rs`, `mouse.rs` | hide menu bar icons (tested on macOS 27 by `scripts/hide-test/run.sh`) |
| `src-tauri/src/ui.rs`, `rpc.rs` | UI process and the socket between both processes |
| `ui/` | plain HTML, CSS and JS (the dashboard and settings) |

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) first, and
[docs/SECURITY_ARCHITECTURE.md](docs/SECURITY_ARCHITECTURE.md) before touching anything privileged.

## Rules of thumb

- **Memory and wake-ups matter more than features.** Measure with `scripts/measure-ram.sh` before and
  after; explain any cost.
- **New logic gets a unit test.** Parsers of system-tool output get a sample of the real output.
- **Prefer the standard library, an existing dependency, or a system tool** over a new crate.
- **Keep the frozen identifiers.** The on-disk executable is `barwatch`, the bundle id is
  `io.github.ollama123.barwatch`, and the update ZIP holds `Barwatch.app`. Installed copies match on
  all three to update themselves, and login items and the cask zap paths depend on them. Do not
  rename them in a normal change: `scripts/check-frozen-identity.sh` fails the build if you do.
- `cargo fmt`, `cargo clippy -- -D warnings` and `cargo test` must pass (CI runs them).
- `for f in ui/*.js; do node --check "$f" || break; done` (every UI script).
- `npm run test:ui` runs the dashboard and website tests in a browser (`npx playwright install` once), and
  `python3 -m unittest discover -s scripts -p 'test_*.py'` tests the scripts and the bundled plugins.
- **The UI runs on WebKit 15.0**, the one macOS 12.0 ships (`minimumSystemVersion` in
  `src-tauri/tauri.conf.json`). `structuredClone`, `Object.hasOwn` and `Array.prototype.at` only arrived in
  15.4, so a Mac at 12.0–12.2 has no such method and a call throws: use the `clone`/`hasOwn`/`at` helpers at
  the top of `ui/app.js`. CSS from a later WebKit (`color-mix()`, `:focus-visible`) needs a fallback in
  `ui/style.css`. `scripts/test_ui_webkit_compat.py` checks both.

## Making a change

1. Open an issue first for anything larger than a small fix, so we agree on the shape.
2. Branch from `main`, keep the change focused, and add a test where it makes sense.
3. Open a pull request using the template — include screenshots for UI changes.
4. One of the maintainers reviews and squash-merges.

## Releasing (maintainers)

The website is built only from `web/` (Zola, deployed by `pages.yml`). Merge the version bump, then run the Release workflow on `main`:

```sh
gh workflow run release.yml --ref main
```

It builds the universal `.dmg`, creates the `v<version>` tag and the GitHub release from
`CHANGELOG.md`, and bumps `Casks/top-frame.rb` on `main`. The Windows and Linux packages are added
to the release a few minutes later. Running it on `main` (rather than pushing a tag) also saves the
compiled dependencies, so the next release builds faster; pushing a tag that matches the version
in `src-tauri/tauri.conf.json` (for example `v2.7.0`) still works.

If the Mac job is dropped after 15 minutes ("not acquired by Runner"), GitHub has no free Apple
silicon Mac. Add `-f runner=macos-26-intel`: same macOS and Xcode, and the app is universal either way.

### Matching a crash to its symbols

The shipped binaries are stripped. Each release also attaches the debug symbols of exactly that
build, and the Release workflow fails if they are missing:

- **macOS:** `Top-Frame-<version>-macOS-dSYM.zip` holds one `.dSYM` per architecture. Check that the
  UUID in the crash report's *Binary Images* line matches `dwarfdump --uuid barwatch-aarch64.dSYM`
  (or `barwatch-x86_64.dSYM`), then resolve the frames with
  `atos -arch arm64 -o barwatch-aarch64.dSYM/Contents/Resources/DWARF/barwatch -l <load address> <address>…`.
- **Windows:** `Top-Frame-<version>-Windows-x64-symbols.zip` holds `barwatch.pdb`; put it next to
  `barwatch.exe` or add its folder to the symbol path in WinDbg or Visual Studio.
- **Linux:** `Top-Frame-<version>-Linux-x86_64-symbols.tar.gz` holds the `.dwp` file; resolve
  addresses with `llvm-symbolizer --obj=barwatch --dwp=<file>.dwp <address>` or load it in `gdb`.

### Telling people about it

[docs/LAUNCH.md](docs/LAUNCH.md) has checked facts, channel rules and ready posts.
[docs/OUTREACH-SETUP.md](docs/OUTREACH-SETUP.md) covers the first official social profile.
