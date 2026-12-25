"use strict";
(() => {
  const el = (tag, cls, value) => { const n = document.createElement(tag); if (cls) n.className = cls; if (value != null) n.textContent = value; return n; };
  const button = (label, action, danger = false) => { const b = el("button", danger ? "btn danger" : "btn", label); b.type = "button"; b.addEventListener("click", action); return b; };
  const callOk = (v) => v != null && !v.__error;
  // Commands that return nothing on success answer null; only an explicit __error is a failure.
  const callDone = (v) => !(v && v.__error);
  const size = (b) => { let v = Math.max(0, b || 0), i = 0; while (v >= 1023.5 && i < 4) { v /= 1024; i++; } return v.toFixed(i > 2 ? 1 : v >= 100 || i === 0 ? 0 : 1) + " " + ["B", "KB", "MB", "GB", "TB"][i]; };
  const ASKS = { network: "network access", data: "your Top Frame readings" };
  const err = (v) => v && v.__error ? v.__error : "Request failed";
  // The record's `openTarget` is the rule the backend applies on Open (plugins.rs open_url): the button
  // is drawn only when that target exists. Shared with the dashboard surfaces.
  const hasOpen = (p) => !!(p && p.openTarget);
  const hasGuide = (p) => !!(p && p.guide);
  // How the last run ended. A timeout is killed with SIGKILL, so it also has a signal: it counts as a
  // timeout when it ran for the whole limit; any other signal is a crash (e.g. a segmentation fault).
  const lastEnd = (p) => {
    if (p.exitCode != null) return "exit " + p.exitCode;
    if (p.signal != null && !(p.durationMs >= p.timeoutSeconds * 1000)) return "signal " + p.signal;
    return "timeout";
  };
  // Names the unknown manifest keys the install reported, so a misspelt key is not silently ignored.
  const installedText = (r) => `${r.name} installed disabled` + (Array.isArray(r.warnings) && r.warnings.length ? ` — check the manifest: ${r.warnings.join("; ")}` : "");
  async function render(container, call) {
    container.replaceChildren();
    const heading = el("div", "plugin-head");
    const intro = el("p", "muted", "Type an app's code (e.g. kiosk), or install from a folder, the gallery or pasted JSON. Plugins stay off until enabled, then run on their schedule even with the dashboard closed. Those with network permission can make requests.");
    const refresh = button("Refresh", load);
    const browse = button("Gallery", loadGallery);
    // The developer guide for wrapping your own app lives on GitHub; open it in the browser.
    const openUrl = async (url) => { const r = await call("open_url", { url }); if (!callDone(r)) { message.className = "msg err"; message.textContent = err(r); } };
    const guide = button("App guide", () => openUrl("https://github.com/top-frame/top-frame/blob/main/docs/MAKING-YOUR-APP-COMPATIBLE.md"));
    const pasteToggle = button("Paste plugin", () => { pasteBox.hidden = !pasteBox.hidden; if (!pasteBox.hidden) pasteArea.focus(); });
    const installRow = el("div", "plugin-install");
    const path = el("input", "input"); path.type = "text"; path.placeholder = "App code (e.g. kiosk), or a folder / plugin JSON"; path.setAttribute("aria-label", "Plugin source");
    // A bare app code writes its bridge script on this Mac. Show that exact script first; nothing is written until Install.
    const codeReview = el("div", "plugin-paste"); codeReview.hidden = true;
    const showCodeReview = (p) => {
      const copy = button("Copy script", async () => {
        const yes = await window.__copyText(p.script);
        message.className = yes ? "msg" : "msg err"; message.textContent = yes ? "Script copied" : "Could not copy the script";
      });
      const confirmInstall = button("Install", async () => {
        message.className = "msg"; message.textContent = "Installing…";
        const r = await call("plugin_install", { source: p.id });
        if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); return; }
        codeReview.hidden = true; path.value = ""; message.className = "msg"; message.textContent = installedText(r); await load();
      });
      const cancel = button("Cancel", () => { codeReview.hidden = true; });
      codeReview.replaceChildren(el("p", "muted", `Top Frame will write this script as ${p.entry} on your Mac. Nothing is written until you press Install.`), el("pre", "", p.script), copy, confirmInstall, cancel);
      codeReview.hidden = false;
    };
    const install = button("Install", async () => {
      const source = path.value.trim();
      if (!source) { message.className = "msg err"; message.textContent = "Enter an app code, folder path or plugin JSON first"; path.focus(); return; }
      if (/^[a-z][a-z0-9+.-]{1,31}$/i.test(source)) {
        const p = await call("plugin_code_preview", { code: source });
        if (!callOk(p)) { message.className = "msg err"; message.textContent = err(p); return; }
        message.className = "msg"; message.textContent = ""; showCodeReview(p); return;
      }
      message.className = "msg"; message.textContent = "Installing…";
      const r = await call("plugin_install", { source });
      if (!callOk(r)) { message.textContent = err(r); message.className = "msg err"; return; }
      path.value = ""; message.className = "msg"; message.textContent = installedText(r); await load();
    });
    installRow.append(path, install);
    // A plugin can be pasted as one JSON blob: the manifest fields plus a "script". Nothing to prepare on disk.
    const pasteBox = el("div", "plugin-paste"); pasteBox.hidden = true;
    const pasteArea = el("textarea", "input"); pasteArea.rows = 9;
    pasteArea.setAttribute("aria-label", "Plugin JSON to paste");
    pasteArea.placeholder = '{"id":"kiosk","name":"Kiosk","entry":"kiosk.sh","refreshSeconds":60,"timeoutSeconds":5,"render":"menu-bar","script":"#!/bin/sh\nkiosk state --json\n"}';
    const pasteInstall = button("Install pasted plugin", async () => {
      const source = pasteArea.value.trim();
      if (!source) { message.className = "msg err"; message.textContent = "Paste plugin JSON first"; pasteArea.focus(); return; }
      message.className = "msg"; message.textContent = "Installing…";
      const r = await call("plugin_install", { source });
      if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); return; }
      pasteArea.value = ""; pasteBox.hidden = true; message.className = "msg";
      message.textContent = installedText(r); await load();
    });
    pasteBox.append(pasteArea, el("p", "muted", "Pasted plugins cannot ask for network access. The script is written into the plugin folder like any other install."), pasteInstall);
    heading.append(el("h2", "", "Plugins"), pasteToggle, browse, guide, refresh); container.append(heading, intro, installRow, codeReview, pasteBox);
    // Optional: the same plugins on the dashboard, off by default. Both switches live in one place
    // and are settings (plugins_ov / plugins_tools): the dashboard is another process with its own
    // web storage, so it reads them from the settings, not from a preference written here.
    const surfaceRow = (key, label, sub) => {
      const r = el("div", "set"), t = el("div", "t", label);
      t.append(el("small", "", sub));
      const mark = el("span", "modified-mark", "Shown"); mark.hidden = true;
      const i = el("input", "sw"); i.type = "checkbox"; i.checked = false; i.setAttribute("aria-label", label);
      const show = (on) => { i.checked = on; r.classList.toggle("modified", on); mark.hidden = !on; };
      call("settings_get").then((s) => { if (callOk(s)) show(!!s[key]); });
      i.addEventListener("change", async () => {
        const s = await call("settings_get");
        if (!callOk(s)) { show(!i.checked); return; }
        const x = await call("settings_set", { settings: { ...s, [key]: i.checked } });
        if (!callDone(x)) { show(!i.checked); message.className = "msg err"; message.textContent = err(x); } else show(i.checked);
      });
      t.append(mark); r.append(t, i); return r;
    };
    const surfaces = el("section", "group");
    surfaces.append(el("h2", "", "On the dashboard"),
      surfaceRow("plugins_ov", "Plugins on the Overview", "A card on the Overview tab with each enabled plugin and its Open or Guide button."),
      surfaceRow("plugins_tools", "Plugins in the Tools tab", "The same plugins as rows in the Tools tab, next to the other tools."));
    container.append(surfaces);
    const message = el("p", "msg"); container.append(message);
    const gallery = el("section", "plugin-gallery"); gallery.hidden = true; container.append(gallery);
    const cards = el("div", "plugin-list"); container.append(cards);
    async function load() {
      // Only the first time: emptying a long list for a moment would scroll the page away from it.
      if (!cards.children.length) cards.replaceChildren(el("p", "muted", "Loading plugins…"));
      const r = await call("plugin_list");
      if (!callOk(r) || !Array.isArray(r)) { cards.replaceChildren(el("p", "msg err", err(r))); return; }
      if (!r.length) { cards.replaceChildren(el("p", "muted", "No plugins installed")); return; }
      cards.replaceChildren(...r.map(card));
    }
    async function loadGallery() {
      gallery.hidden = false; gallery.replaceChildren(el("p", "muted", "Verifying pinned gallery index…"));
      const data = await call("plugin_gallery");
      if (!callOk(data)) { gallery.replaceChildren(el("p", "msg err", err(data))); return; }
      const plugins = el("div", "gallery-group"); plugins.append(el("h3", "", "Plugins"));
      (data.plugins || []).forEach((entry) => {
        const row = el("article", "gallery-item"), copy = el("div", "gallery-copy");
        copy.append(el("strong", "", entry.name), el("p", "", entry.description || ""), el("small", "", `License: ${entry.license} · SHA-256 verified`));
        // Installed entries show their state; an update is offered only when the installed script's hash differs from the pinned one.
        const action = !entry.installed ? button("Install disabled", async () => { const r = await call("plugin_install", { source: "gallery:" + entry.id }); if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); } else { message.className = "msg"; message.textContent = installedText(r); load(); loadGallery(); } })
          : entry.updateAvailable ? button("Update", async () => { const r = await call("plugin_update", { source: "gallery:" + entry.id }); if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); } else { message.className = "msg"; message.textContent = `${entry.name} updated. Its settings and history were kept.`; load(); loadGallery(); } })
          : el("span", "muted", "Installed");
        row.append(copy, action);
        plugins.append(row);
      });
      const themes = el("div", "gallery-group"); themes.append(el("h3", "", "Themes"));
      (data.themes || []).forEach((theme) => {
        const row = el("article", "gallery-item"), copy = el("div", "gallery-copy");
        copy.append(el("strong", "", theme.name), el("small", "", `License: ${theme.license} · ${theme.builtIn ? "Built in" : "Verified JSON"}`));
        row.append(copy, button("Use theme", async () => {
          if (!theme.builtIn) {
            const r = await call("theme_install", { source: theme.id });
            if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); return; }
            if (window.__applyInstalledTheme) { window.__applyInstalledTheme(r.theme_install || r); message.className = "msg"; message.textContent = `${theme.name} applied`; return; }
          }
          try { localStorage.setItem("bw-theme", theme.id); location.reload(); } catch (_) { message.className = "msg err"; message.textContent = "Could not save theme preference"; }
        }));
        themes.append(row);
      });
      gallery.replaceChildren(plugins, themes);
    }
    function card(plugin) {
      const item = el("article", "plugin-card");
      // A folder whose plugin.json or entry will not load is still listed (#B17): dimmed, with the
      // reason and only a Remove button, so it does not silently vanish from the store.
      if (plugin.broken) {
        item.classList.add("broken");
        const top = el("div", "plugin-card-top"), title = el("div", "plugin-title");
        title.append(el("strong", "", plugin.name || plugin.id), el("small", "", `${plugin.id} · broken plugin`));
        top.append(title); item.append(top);
        item.append(el("p", "plugin-desc", "This plugin folder could not be loaded: " + (plugin.error || "invalid plugin.json")));
        const bActions = el("div", "plugin-actions");
        bActions.append(button("Remove", async () => {
          if (!(await window.TopFrameDialogs.confirm(`Remove the broken plugin folder ${plugin.id}?`, { title: "Remove plugin?", confirmLabel: "Remove", danger: true }))) return;
          const r = await call("plugin_remove", { id: plugin.id }); if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); } else { message.className = "msg"; message.textContent = `${plugin.id} removed`; load(); }
        }, true));
        item.append(bActions); return item;
      }
      const top = el("div", "plugin-card-top"), title = el("div", "plugin-title");
      title.append(el("strong", "", plugin.name || plugin.id), el("small", "", `${plugin.id} · ${plugin.refreshSeconds}s refresh · ${plugin.timeoutSeconds}s timeout`));
      const toggle = el("input", ""); toggle.type = "checkbox"; toggle.checked = !!plugin.enabled; toggle.setAttribute("aria-label", `Enable ${plugin.name}`);
      toggle.addEventListener("change", async () => { const r = await call("plugin_set_enabled", { id: plugin.id, enabled: toggle.checked }); if (!callDone(r)) { toggle.checked = !toggle.checked; message.className = "msg err"; message.textContent = err(r); } else load(); });
      const label = el("label", "plugin-toggle"); label.append(toggle, document.createTextNode("Enabled")); top.append(title,label); item.append(top);
      if (plugin.description) item.append(el("p", "plugin-desc", plugin.description));
      const meta = [];
      if (plugin.render) meta.push(`Display: ${plugin.render}`);
      meta.push(plugin.permissions && plugin.permissions.network ? "Network permission granted" : "Network blocked");
      item.append(el("p", "plugin-meta", meta.join(" · ")));
      // The copy that ships with Top Frame differs from the installed one: say what it newly asks for.
      if (plugin.updateAvailable) {
        const asks = (plugin.newPermissions || []).map((n) => ASKS[n] || n).join(" and ");
        const u = el("p", "plugin-update"); u.append(el("strong", "", "Update available"), el("span", "", asks ? `It also asks for ${asks}. You switch it on again yourself afterwards.` : "Your settings are kept."),
          button("Update", async () => {
            const r = await call("plugin_install", { source: plugin.id });
            message.className = callOk(r) ? "msg" : "msg err"; message.textContent = callOk(r) ? `${plugin.name} updated` : err(r); if (callOk(r)) load();
          }));
        item.append(u);
      }
      if (plugin.cacheBytes != null) {
        const cacheRow = el("p", "plugin-meta", `Cache: ${size(plugin.cacheBytes)}`);
        if (plugin.cacheBytes > 0) cacheRow.append(" ", button("Clear cache", async () => {
          const r = await call("plugin_clear_cache", { id: plugin.id });
          if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); }
          else { message.className = "msg"; message.textContent = `Cleared ${size(r.cleared_bytes || 0)} of cache`; load(); }
        }));
        item.append(cacheRow);
      }
      // A plugin can say where its "Open" button goes (its manifest `open`), or the first dropdown
      // row that carries an href is used. If neither exists, there is nothing to open.
      const canOpen = hasOpen(plugin);
      if (hasGuide(plugin) || canOpen) {
        const links = el("div", "plugin-links");
        if (canOpen) links.append(button("Open", async () => { message.className = "msg"; const r = await call("plugin_open", { id: plugin.id }); if (!callDone(r)) { message.className = "msg err"; message.textContent = err(r); } }));
        if (plugin.guide) links.append(button("Guide", () => openUrl(plugin.guide)));
        item.append(links);
      }
      if (plugin.truncated) item.append(el("p", "msg", plugin.droppedLines ? `Output cut at 500 lines: ${plugin.droppedLines} line(s) not shown.` : "Output cut at 32 KiB: the rest is not shown."));
      if (plugin.lastRunMs) item.append(el("p", "plugin-meta", `Last run ${new Date(plugin.lastRunMs).toLocaleString()} · ${plugin.durationMs || 0} ms · ${lastEnd(plugin)}${plugin.paused ? " · paused" : ""}`));
      if (plugin.stderr) { const details = el("details", "plugin-error"); details.append(el("summary", "", "Last stderr"), el("pre", "", plugin.stderr)); item.append(details); }
      if (["dashboard", "both"].includes(plugin.render) && Array.isArray(plugin.items) && plugin.items.length) { const preview = el("div", "plugin-output"); plugin.items.forEach((line) => preview.append(line.separator ? el("hr") : el("div", line.options?.color === "red" ? "is-bad" : "", line.title || ""))); item.append(preview); }
      if (Array.isArray(plugin.envKeys) && plugin.envKeys.length) {
        const details = el("details", "plugin-env"); details.append(el("summary", "", "Settings"));
        const fields = el("div", "plugin-env-fields"), values = {}, savedKeys = new Set(plugin.envSaved || []);
        // Names in plainSettings are not secret (a city, a host): their field and value are readable.
        const plain = new Set(plugin.plainSettings || []), info = plugin.settingInfo || {};
        plugin.envKeys.forEach((key) => {
          const named = (info[key] || {}).label || key, hint = (info[key] || {}).hint;
          const label = el("label"), head = el("span", "plugin-env-name", named), input = el("input", "input"), clear = el("input"); input.type = "password"; input.autocomplete = "new-password"; input.placeholder = savedKeys.has(key) ? "Saved: leave blank to keep it" : "Leave blank to keep saved value"; input.setAttribute("aria-label", named);
          if (plain.has(key)) { input.type = "text"; input.autocomplete = "off"; input.value = input.dataset.saved = (plugin.settings || {})[key] || ""; if (!savedKeys.has(key)) input.placeholder = "Not set"; }
          // The record names the keys that hold a value; the value itself never reaches the page.
          if (savedKeys.has(key)) head.append(el("span", "modified-mark", "Saved"));
          clear.type = "checkbox"; clear.setAttribute("aria-label", `Clear ${named}`); clear.addEventListener("change", () => { input.disabled = clear.checked; input.placeholder = clear.checked ? "Will be cleared" : savedKeys.has(key) ? "Saved: leave blank to keep it" : "Leave blank to keep saved value"; });
          const c = el("span", "plugin-env-clear"); c.append(clear, document.createTextNode("Clear"));
          if (hint) { const note = el("small", "", hint); note.id = `plugin-hint-${plugin.id}-${key}`; input.setAttribute("aria-describedby", note.id); head.append(note); }
          label.append(head, input); fields.append(label);
          if (savedKeys.has(key)) label.append(c); // there is nothing to clear before that
          // The variable's own name stays findable: the README and the command line use it.
          label.title = key;
          values[key] = input; values[key].clear = clear;
        });
        details.append(fields, button("Save settings", async () => { const env = Object.fromEntries(Object.entries(values).filter(([,input]) => input.clear.checked || (input.value !== (input.dataset.saved || ""))).map(([key,input]) => [key, input.clear.checked || input.value === "" ? null : input.value])); /* a readable field that was emptied is cleared */ if (!Object.keys(env).length) { message.className = "msg"; message.textContent = "No changes to save"; return; } const r = await call("plugin_set_env", { id: plugin.id, values: env }); if (!callDone(r)) { message.className = "msg err"; message.textContent = err(r); } else { message.className = "msg"; message.textContent = plugin.enabled ? "Settings saved. The plugin runs again now" : "Settings saved"; Object.values(values).forEach((input) => { input.value = ""; input.clear.checked = false; input.disabled = false; }); load(); } })); item.append(details);
      }
      const actions = el("div", "plugin-actions");
      // Preview runs a disabled plugin once, in the same sandbox, and shows the result here only.
      const previewBox = el("div", "plugin-output"); previewBox.hidden = true;
      const extra = [button("Preview", async () => {
        message.className = "msg"; message.textContent = `Previewing ${plugin.name}…`;
        const r = await call("plugin_preview", { id: plugin.id });
        if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); return; }
        message.textContent = "";
        previewBox.hidden = false;
        previewBox.replaceChildren(el("p", "muted", r.timedOut ? `Stopped after ${plugin.timeoutSeconds}s. The plugin was not paused and nothing was scheduled.` : `Preview finished in ${r.durationMs} ms. Nothing was scheduled and the menu bar is unchanged.`), el("pre", "", r.output || "(no output)"), el("pre", r.stderr ? "plugin-error" : "muted", r.stderr || "(no stderr)"));
      }), button("Copy as JSON", async () => {
        const r = await call("plugin_export", { id: plugin.id });
        if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); return; }
        if (await window.__copyText(r.json)) {
          message.className = "msg";
          message.textContent = r.network ? `${plugin.name} copied. It asks for network access, and pasting refuses that: share the folder instead.` : `${plugin.name} copied as JSON`;
        } else { message.className = "msg err"; message.textContent = "Could not copy to the clipboard"; }
      })];
      if (["menu-bar", "both"].includes(plugin.render)) {
        const move = (up, label) => button(label, async () => {
          const r = await call("plugin_move", { id: plugin.id, up });
          if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); }
          else if (!r.moved) { message.className = "msg"; message.textContent = `${plugin.name} is already ${up ? "first" : "last"} on the menu bar`; }
          else load();
        });
        extra.push(move(true, "Move up"), move(false, "Move down"));
      }
      actions.append(button("Run now", async () => { message.className = "msg"; message.textContent = `Running ${plugin.name}…`; const r = await call("plugin_run", { id: plugin.id }); if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); } else { const out = r.output || "Plugin ran with no output"; message.textContent = out.slice(0, 2000); load(); } }), ...extra, button("Remove", async () => {
        if (!(await window.TopFrameDialogs.confirm(`Remove ${plugin.name}? Its script, saved environment values and history will be permanently deleted.`, { title: "Remove plugin?", confirmLabel: "Remove", danger: true }))) return;
        const r = await call("plugin_remove", { id: plugin.id }); if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); } else { message.className = "msg"; message.textContent = `${plugin.name} removed`; load(); }
      }, true));
      item.append(actions, previewBox); return item;
    }
    await load();
  }
  window.TopFramePlugins = Object.freeze({ render, hasOpen, hasGuide });
})();
