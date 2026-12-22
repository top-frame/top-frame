# UI notes

How the webview UI is put together, and what its texts must not claim. The look is in DESIGN.md
("The app"). The notes that described edits still to be made are gone: those features are built, and
the notes are in the git history.

## Parts

- `ui/app.js`: both windows. `VIEW` is `popover` (the dashboard) or `settings`; every backend call
  goes through `call(cmd, args)`, and an error comes back as `{ __error }`.
- `ui/plugins.js`, `ui/layouts.js`, `ui/dialogs.js`: installed plugins, menu bar folders and saved
  layouts, and the dialogs (WKWebView has no `prompt` or `confirm`).
- `ui/mock.js`: a stand-in backend. Serve `ui/` and open `index.html#mock`, `#mock-net`, `#mock-proc`,
  `#mock-tools`, `#mock-settings` or `#mock-welcome` in a browser.
- The Overview is one list, `MODULES`: a module has a name, a reading and a body that is built when it
  is opened. The Network and Tools tabs are `tool(...)` rows that load when they are opened.
- A settings page is a function that returns `group(title, ...rows)`. Use `row`, `limitRow`, `under`
  (rows that only matter while a switch is on), `more` (folded options) and `kw` (other words the
  search should find). While `indexing` is true, a page is built only for the search: read nothing.
- A new setting needs a control, or a line in `tests/settings.spec.cjs` that says where it is edited.

## What the texts must not claim

- Charging: macOS holds the limit, and it cannot go below 80%. The heat hold only stops a top-up that
  Top Frame started.
- Energy per app is a share of CPU time, scaled to the measured battery drop. It does not count the
  graphics chip or the disk, and it is not exact.
- Data per app is what `nettop` attributes. Short connections between two samples show as "Other".
  Top Frame measures and does not block.
- History recording: off means nothing is recorded, and it keeps only the days chosen.
- Items per display: macOS puts a status item on every menu bar. Top Frame changes the list when
  another display becomes active, so there are never two independent menu bars.
- Shutting down with the lid is off until it is switched on. Installing the power helper for another
  feature does not switch it on.
- Plugins can use the network if they ask for it and the user switches them on: do not say that
  nothing leaves the Mac.

## Power helper: what SMAppService still needs (#263)

The power helper can now be installed two ways, chosen at runtime by one pure function
(`tools::helper_backend(bundled, signed, macos13plus)`):

- **SMAppService** (macOS 13+) — a daemon that ships **inside the app bundle** and is registered with
  `ServiceManagement`; no administrator password.
- **LaunchDaemon** (unchanged) — the root plist + shell script written by the one-password
  `osascript` prompt in `/Library`. This is the fallback and still the default.

`helper_install()` / `helper_uninstall()` / `helper_installed()` / `helper_current()` /
`helper_supports()` / `helper_send()` all keep working for both. `helper_send()` is unchanged: both
backends end in the same root daemon listening on `/var/run/io.github.ollama123.barwatch.power.fifo`.

**Nothing is different today, and that is expected.** Top Frame is ad-hoc signed
(`tauri.conf.json` → `signingIdentity: "-"`, see #262), so the capability check reports
`signed = false` and every build keeps using the LaunchDaemon path. The SMAppService arm compiles
and is exercised only through the unit-tested `helper_backend` decision; it is not faked and not
claimed to work.

### What SMAppService still needs (all missing in this repo)

1. **A Developer ID signature.** The check accepts only a bundle that passes
   `codesign --verify --deep --strict` *and* whose `codesign -dv` report contains
   `Authority=Developer ID Application`. Ad-hoc and unsigned builds are refused (that is the
   honest part of this change). This is exactly what #262 (sign & notarize) would provide, and it
   is deferred — no Apple Developer ID is available yet.

2. **The daemon plist inside the bundle.** Nothing builds
   `Top Frame.app/Contents/Library/LaunchDaemons/io.github.ollama123.barwatch.power.plist` today.
   It has to be added to the bundle (a Tauri `bundle.resources` entry, or a build step), and its
   `ProgramArguments` must point at a helper **inside the bundle** (a `BundleProgram` relative to
   `Contents/…`), not at `/Library/PrivilegedHelperTools/…`.

3. **The helper program/script inside the bundle.** The current `HELPER` script is written into
   `/Library` by the password path. For SMAppService the same script (or a built helper) must ship
   in the app bundle and be signed with the **same identity** as the app — SMAppService refuses a
   daemon whose signature does not match the app's.

4. **The `$1` uid argument cannot be baked into a static, bundled plist.** The LaunchDaemon install
   passes the installing user's uid as `$1` (the script `chown`s the fifo to it). A plist shipped in
   the signed bundle is fixed at build time, so the bundled helper must work out the allowed user
   itself (or the fifo ownership scheme must change). This is a real design change to `HELPER` and
   is **not implemented** here.

5. **Admin approval in System Settings.** Registering a *daemon* via SMAppService does not run it
   immediately: an administrator approves it under System Settings › General › Login Items &
   Extensions. `helper_installed()` already counts the `RequiresApproval` status as installed, so the
   app will not re-register in a loop while it waits.

6. **Uninstall differs.** `helper_uninstall()` unregisters the service instead of deleting files
   from `/Library`; there is no password prompt on that path.
