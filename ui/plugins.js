"use strict";
(() => {
  const el = (tag, cls, value) => { const n = document.createElement(tag); if (cls) n.className = cls; if (value != null) n.textContent = value; return n; };
  const button = (label, action, danger = false) => { const b = el("button", danger ? "btn danger" : "btn", label); b.type = "button"; b.addEventListener("click", action); return b; };
  const callOk = (v) => v != null && !v.__error;
  // Commands that return nothing on success answer null; only an explicit __error is a failure.
  const callDone = (v) => !(v && v.__error);
  const size = (b) => { let v = Math.max(0, b || 0), i = 0; while (v >= 1023.5 && i < 4) { v /= 1024; i++; } return v.toFixed(i > 2 ? 1 : v >= 100 || i === 0 ? 0 : 1) + " " + ["B", "KB", "MB", "GB", "TB"][i]; };
  const err = (v) => v && v.__error ? v.__error : "Request failed";
  // View preferences shared with the dashboard (web storage). "" is off.
  const pref = (k, d) => { try { return localStorage.getItem("bw-" + k) || d; } catch (_) { return d; } };
  const setPref = (k, v) => { try { localStorage.setItem("bw-" + k, v); } catch (_) { /* private mode */ } };
  // The same rule the dropdown rows already follow: an explicit `open` target, or the first row that
  // carries an href. Shared with the dashboard surfaces so a button can never open more than a row could.
  const hasOpen = (p) => !!(p && (p.open || (Array.isArray(p.items) && p.items.some((line) => line.options && line.options.href))));
  const hasGuide = (p) => !!(p && p.guide);
  async function render(container, call) {
    container.replaceChildren();
    const heading = el("div", "plugin-head");
    const intro = el("p", "muted", "Type an app's code (e.g. kiosk) to write its menu-bar bridge locally — nothing is downloaded. Or install from a local folder, the gallery, or pasted JSON. Plugins stay off until enabled. Enabling schedules runs at the configured interval, even with the dashboard closed; Run now triggers an extra immediate run. Network-enabled plugins can make requests during those runs.");
    const refresh = button("Refresh", load);
    const browse = button("Gallery", loadGallery);
    // The developer guide for wrapping your own app lives on GitHub; open it in the browser.
    const guide = button("App guide", () => call("open_url", { url: "https://github.com/top-frame/top-frame/blob/main/docs/MAKING-YOUR-APP-COMPATIBLE.md" }));
    const pasteToggle = button("Paste plugin", () => { pasteBox.hidden = !pasteBox.hidden; if (!pasteBox.hidden) pasteArea.focus(); });
    const installRow = el("div", "plugin-install");
    const path = el("input", "input"); path.type = "text"; path.placeholder = "App code (e.g. kiosk), or a folder / plugin JSON"; path.setAttribute("aria-label", "Plugin source");
    const install = button("Install", async () => {
      message.textContent = "Installing…";
      const r = await call("plugin_install", { source: path.value.trim() });
      if (!callOk(r)) { message.textContent = err(r); message.className = "msg err"; return; }
      path.value = ""; message.textContent = `${r.name} installed disabled`; message.className = "msg"; await load();
    });
    installRow.append(path, install);
    // A plugin can be pasted as one JSON blob: the manifest fields plus a "script". Nothing to prepare on disk.
    const pasteBox = el("div", "plugin-paste"); pasteBox.hidden = true;
    const pasteArea = el("textarea", "input"); pasteArea.rows = 9;
    pasteArea.setAttribute("aria-label", "Plugin JSON to paste");
    pasteArea.placeholder = '{"id":"kiosk","name":"Kiosk","entry":"kiosk.sh","refreshSeconds":60,"timeoutSeconds":5,"render":"menu-bar","script":"#!/bin/sh\nkiosk state --json\n"}';
    const pasteInstall = button("Install pasted plugin", async () => {
      message.className = "msg"; message.textContent = "Installing…";
      const r = await call("plugin_install", { source: pasteArea.value.trim() });
      if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); return; }
      pasteArea.value = ""; pasteBox.hidden = true; message.className = "msg";
      message.textContent = `${r.name} installed disabled`; await load();
    });
    pasteBox.append(pasteArea, el("p", "muted", "Pasted plugins cannot ask for network access. The script is written into the plugin folder like any other install."), pasteInstall);
    heading.append(el("h2", "", "Plugins"), pasteToggle, browse, guide, refresh); container.append(heading, intro, installRow, pasteBox);
    // Optional: the same plugins on the dashboard, off by default. Both switches live in one place.
    const surfaceRow = (key, label, sub) => {
      const r = el("div", "set"), t = el("div", "t", label), on = pref(key, "") === "1";
      t.append(el("small", "", sub));
      const mark = el("span", "modified-mark", "Shown"); mark.hidden = !on;
      if (on) r.classList.add("modified");
      const i = el("input", "sw"); i.type = "checkbox"; i.checked = on; i.setAttribute("aria-label", label);
      i.addEventListener("change", () => { setPref(key, i.checked ? "1" : ""); r.classList.toggle("modified", i.checked); mark.hidden = !i.checked; });
      t.append(mark); r.append(t, i); return r;
    };
    const surfaces = el("section", "group");
    surfaces.append(el("h2", "", "On the dashboard"),
      surfaceRow("ov-plugins", "Plugins on the Overview", "A card on the Overview tab with each enabled plugin and its Open or Guide button."),
      surfaceRow("tools-plugins", "Plugins in the Tools tab", "The same plugins as rows in the Tools tab, next to the other tools."));
    container.append(surfaces);
    const message = el("p", "msg"); container.append(message);
    const gallery = el("section", "plugin-gallery"); gallery.hidden = true; container.append(gallery);
    const cards = el("div", "plugin-list"); container.append(cards);
    async function load() {
      cards.replaceChildren(el("p", "muted", "Loading plugins…"));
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
        row.append(copy, button("Install disabled", async () => { const r = await call("plugin_install", { source: "gallery:" + entry.id }); if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); } else { message.className = "msg"; message.textContent = `${entry.name} installed disabled`; load(); } }));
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
          try { localStorage.setItem("bw-theme", theme.id); localStorage.removeItem("bw-theme-install"); location.reload(); } catch (_) { message.className = "msg err"; message.textContent = "Could not save theme preference"; }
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
        if (plugin.guide) links.append(button("Guide", () => call("open_url", { url: plugin.guide })));
        item.append(links);
      }
      if (plugin.lastRunMs) item.append(el("p", "plugin-meta", `Last run ${new Date(plugin.lastRunMs).toLocaleString()} · ${plugin.durationMs || 0} ms · exit ${plugin.exitCode == null ? "timeout" : plugin.exitCode}${plugin.paused ? " · paused" : ""}`));
      if (plugin.stderr) { const details = el("details", "plugin-error"); details.append(el("summary", "", "Last stderr"), el("pre", "", plugin.stderr)); item.append(details); }
      if (["dashboard", "both"].includes(plugin.render) && Array.isArray(plugin.items) && plugin.items.length) { const preview = el("div", "plugin-output"); plugin.items.forEach((line) => preview.append(line.separator ? el("hr") : el("div", "", line.title || ""))); item.append(preview); }
      if (Array.isArray(plugin.envKeys) && plugin.envKeys.length) {
        const details = el("details", "plugin-env"); details.append(el("summary", "", "Environment variables"));
        const fields = el("div", "plugin-env-fields"), values = {};
        plugin.envKeys.forEach((key) => {
          const label = el("label", "", key), input = el("input", "input"), clear = el("input"); input.type = "password"; input.autocomplete = "new-password"; input.placeholder = "Leave blank to keep saved value"; input.setAttribute("aria-label", key);
          clear.type = "checkbox"; clear.setAttribute("aria-label", `Clear ${key}`); clear.addEventListener("change", () => { input.disabled = clear.checked; input.placeholder = clear.checked ? "Will be cleared" : "Leave blank to keep saved value"; });
          const c = el("span", "plugin-env-clear"); c.append(clear, document.createTextNode("Clear"));
          label.append(input, c); fields.append(label); values[key] = input; values[key].clear = clear;
        });
        details.append(fields, button("Save environment", async () => { const env = Object.fromEntries(Object.entries(values).filter(([,input]) => input.clear.checked || input.value !== "").map(([key,input]) => [key, input.clear.checked ? null : input.value])); const r = await call("plugin_set_env", { id: plugin.id, values: env }); if (!callDone(r)) { message.className = "msg err"; message.textContent = err(r); } else { message.className = "msg"; message.textContent = "Environment saved"; Object.values(values).forEach((input) => { input.value = ""; input.clear.checked = false; input.disabled = false; }); } })); item.append(details);
      }
      const actions = el("div", "plugin-actions");
      actions.append(button("Run now", async () => { message.className = "msg"; message.textContent = `Running ${plugin.name}…`; const r = await call("plugin_run", { id: plugin.id }); if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); } else { const out = r.output || "Plugin ran with no output"; message.textContent = out.slice(0, 2000); load(); } }), button("Remove", async () => {
        if (!(await window.TopFrameDialogs.confirm(`Remove ${plugin.name}? Its script, saved environment values and history will be permanently deleted.`, { title: "Remove plugin?", confirmLabel: "Remove", danger: true }))) return;
        const r = await call("plugin_remove", { id: plugin.id }); if (!callOk(r)) { message.className = "msg err"; message.textContent = err(r); } else { message.textContent = `${plugin.name} removed`; load(); }
      }, true));
      item.append(actions); return item;
    }
    await load();
  }
  window.TopFramePlugins = Object.freeze({ render, hasOpen, hasGuide });
})();
