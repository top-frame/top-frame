"use strict";
(() => {
  const el = (tag, cls, value) => { const n = document.createElement(tag); if (cls) n.className = cls; if (value != null) n.textContent = value; return n; };
  const button = (label, action, danger = false) => { const b = el("button", danger ? "btn danger" : "btn", label); b.type = "button"; b.addEventListener("click", action); return b; };
  const callOk = (v) => v != null && !v.__error;
  // Commands that return nothing on success answer null; only an explicit __error is a failure.
  const callDone = (v) => !(v && v.__error);
  const size = (b) => { let v = Math.max(0, b || 0), i = 0; while (v >= 1023.5 && i < 4) { v /= 1024; i++; } return v.toFixed(i > 2 ? 1 : v >= 100 || i === 0 ? 0 : 1) + " " + ["B", "KB", "MB", "GB", "TB"][i]; };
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
  const every = (s) => (s >= 3600 ? Math.round(s / 3600) + " h" : s >= 120 ? Math.round(s / 60) + " min" : (s || 0) + " s");
  const ASKS = { network: "network access", data: "reading Top Frame's data" };
  const asks = (names) => names.map((n) => ASKS[n] || n).join(" and ");
  // Names the unknown manifest keys the install reported, so a misspelt key is not silently ignored.
  const installedText = (r) => `${r.name} installed, switched off.` + (Array.isArray(r.warnings) && r.warnings.length ? ` Check the manifest: ${r.warnings.join("; ")}` : "");
  const row = (title, sub, ...controls) => { const r = el("div", "set"), t = el("div", "t"); t.append(el("span", "", title)); if (sub) t.append(el("small", "", sub)); r.append(t, ...controls); return r; };
  const fold = (label, ...kids) => { const d = el("details", "more"), s = el("summary"), c = el("i", "chev"); c.setAttribute("aria-hidden", "true"); s.append(c, label); d.append(s, ...kids); return d; };
  const group = (title, ...kids) => { const s = el("section", "group"), box = el("div", "box"); box.append(...kids); s.append(el("h2", "", title), box); return s; };
  const pill = (...kids) => { const p = el("div", "pill"); p.append(...kids.filter(Boolean)); return p; };

  async function render(container, call) {
    const message = el("div", "msg"); message.setAttribute("role", "status");
    const say = (text, bad) => { message.className = bad ? "msg err" : "msg"; message.textContent = text; };
    /** Runs a command: shows its error, or `good` (a text, or a function of the answer). True when it worked. */
    const run = async (cmd, args, good) => { const r = await call(cmd, args); if (!callDone(r)) { say(err(r), true); return null; } if (good) say(typeof good === "function" ? good(r) : good); return r || {}; };
    const install = async (source) => { say("Installing…"); const r = await run("plugin_install", { source }, installedText); if (r) await load(); return !!r; };
    const list = el("div", "plugin-list");

    // ---- from somewhere else than the store
    const path = el("input"); path.type = "text"; path.placeholder = "App code such as kiosk, or a folder"; path.setAttribute("aria-label", "Plugin source");
    // A bare app code writes its bridge script on this Mac. Show that exact script first; nothing is written until Install.
    const review = el("div", "plugin-paste"); review.hidden = true;
    const showReview = (p) => {
      review.replaceChildren(el("p", "msg", `Top Frame will write this script as ${p.entry} on your Mac. Nothing is written until you press Install.`), el("pre", "code", p.script), pill(
        button("Install", async () => { if (await install(p.id)) { review.hidden = true; path.value = ""; } }),
        button("Copy script", () => navigator.clipboard.writeText(p.script).then(() => say("Script copied"), () => say("Could not copy the script", true))),
        button("Cancel", () => { review.hidden = true; })));
      review.hidden = false;
    };
    const fromSource = async () => {
      const source = path.value.trim(); if (!source) { path.focus(); return; }
      if (/^[a-z][a-z0-9+.-]{1,31}$/i.test(source)) { const p = await run("plugin_code_preview", { code: source }); if (p) { say(""); showReview(p); } return; }
      if (await install(source)) path.value = "";
    };
    path.addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.isComposing) fromSource(); });
    const area = el("textarea"); area.rows = 8; area.setAttribute("aria-label", "Plugin JSON to paste");
    area.placeholder = '{"id":"kiosk","name":"Kiosk","entry":"kiosk.sh","refreshSeconds":60,"timeoutSeconds":5,"render":"menu-bar","script":"#!/bin/sh\\nkiosk state --json\\n"}';
    const paste = el("div", "plugin-paste"); paste.hidden = true;
    paste.append(area, el("p", "msg", "A pasted plugin cannot ask for network access."), button("Install pasted plugin", async () => { if (await install(area.value.trim())) { area.value = ""; paste.hidden = true; } }));
    const source = el("div", "pill"); source.append(path, button("Install", fromSource));
    const gallery = el("div"); gallery.hidden = true;
    const elsewhere = fold("Install from somewhere else", row("From an app or a folder", "An app code writes a small script that shows that app's state. You see it first"), source, review,
      row("From JSON", "A whole plugin in one piece of text", button("Paste plugin", () => { paste.hidden = !paste.hidden; if (!paste.hidden) area.focus(); })), paste,
      row("From the online gallery", "Downloaded from GitHub and checked against a known fingerprint", button("Show gallery", loadGallery)), gallery,
      row("Make your own", "How to connect your app to Top Frame", button("App guide", () => call("open_url", { url: "https://github.com/top-frame/top-frame/blob/main/docs/MAKING-YOUR-APP-COMPATIBLE.md" }))));

    container.replaceChildren(group("Installed", list, message, elsewhere));

    async function load() {
      const r = await call("plugin_list");
      if (!callOk(r) || !Array.isArray(r)) { list.replaceChildren(el("p", "msg err", err(r))); return; }
      const open = new Set([...list.querySelectorAll("details[open]")].map((d) => d.dataset.id));
      list.replaceChildren(...(r.length ? r.map(card) : [el("p", "msg", "None yet. Pick one from the store below.")]));
      list.querySelectorAll("details").forEach((d) => { if (open.has(d.dataset.id)) d.open = true; });
    }
    async function loadGallery() {
      gallery.hidden = false; gallery.replaceChildren(el("p", "msg", "Loading…"));
      const data = await call("plugin_gallery");
      if (!callOk(data)) { gallery.replaceChildren(el("p", "msg err", err(data))); return; }
      const entries = data.plugins || [];
      gallery.replaceChildren(...(entries.length ? entries.map((e) => row(e.name, [e.description, e.license].filter(Boolean).join(" · "),
        !e.installed ? button("Install", () => install("gallery:" + e.id))
          : e.updateAvailable ? button("Update", async () => { if (await run("plugin_update", { source: "gallery:" + e.id }, `${e.name} updated. Its settings and history were kept.`)) { load(); loadGallery(); } })
          : el("span", "sub", "Installed"))) : [el("p", "msg", "The gallery is empty right now.")]));
    }
    const remove = (p) => button("Remove", async () => {
      if (!(await window.TopFrameDialogs.confirm(`Remove ${p.name || p.id}? Its script, saved settings and history will be permanently deleted.`, { title: "Remove plugin?", confirmLabel: "Remove", danger: true }))) return;
      if (await run("plugin_remove", { id: p.id }, `${p.name || p.id} removed`)) load();
    }, true);

    /** The values a plugin needs. Names in `plainSettings` are not secret, so their saved value is shown; the rest stay hidden and the page never receives them. */
    function settingsForm(p) {
      const plain = new Set(p.plainSettings || []), stored = p.settings || {}, saved = new Set(p.envSaved || []), form = el("div", "plugin-env"), read = [];
      for (const key of p.envKeys) {
        const label = el("label", "", key), input = el("input"); input.setAttribute("aria-label", key);
        if (plain.has(key)) {
          const was = stored[key] ?? ""; input.type = "text"; input.value = was; label.append(input);
          read.push(() => (input.value.trim() === was ? [] : [[key, input.value.trim() || null]]));
        } else {
          const clear = el("input"), c = el("span", "plugin-env-clear"), hint = () => { input.placeholder = clear.checked ? "Will be cleared" : saved.has(key) ? "Saved. Leave blank to keep it" : "Not set"; };
          input.type = "password"; input.autocomplete = "new-password"; clear.type = "checkbox"; clear.setAttribute("aria-label", `Clear ${key}`); clear.addEventListener("change", () => { input.disabled = clear.checked; hint(); }); hint();
          c.append(clear, "Clear"); c.hidden = !saved.has(key); label.append(input, c);
          read.push(() => (clear.checked ? [[key, null]] : input.value ? [[key, input.value]] : []));
        }
        form.append(label);
      }
      form.append(pill(button("Save", async () => { const values = Object.fromEntries(read.flatMap((f) => f())); if (await run("plugin_set_env", { id: p.id, values }, "Saved")) load(); })));
      return form;
    }

    function card(p) {
      const item = el("article", "plugin-card"), name = p.name || p.id;
      // A folder whose plugin.json or entry will not load is still listed, with the reason and only a Remove button.
      if (p.broken) { item.append(row(name, "Cannot be loaded: " + (p.error || "invalid plugin.json"), remove({ id: p.id }))); return item; }
      const sw = el("input", "sw"); sw.type = "checkbox"; sw.setAttribute("role", "switch"); sw.checked = !!p.enabled; sw.setAttribute("aria-label", `Enable ${name}`);
      sw.addEventListener("change", async () => { if (!(await run("plugin_set_enabled", { id: p.id, enabled: sw.checked }))) sw.checked = !sw.checked; else load(); });
      item.append(row(name, p.description || null, p.updateAvailable ? button("Update", async () => {
        const more = p.newPermissions || [], r = await run("plugin_install", { source: p.id }, more.length ? `${name} updated and switched off: it now asks for ${asks(more)}. Switch it on to allow that.` : `${name} updated. Its settings were kept.`); if (r) load();
      }) : "", sw));
      if (p.updateAvailable && (p.newPermissions || []).length) item.append(el("p", "msg", `The update asks for ${asks(p.newPermissions)}. You switch it on again yourself afterwards.`));
      if (p.paused) item.append(el("p", "msg err", "Paused: the last run took too long or crashed. Switch it off and on to try again."));
      const facts = [`Runs every ${every(p.refreshSeconds)}`, p.permissions?.network ? "can use the network" : "no network access", p.permissions?.data ? "reads Top Frame's data" : "",
        p.lastRunMs ? `last run ${new Date(p.lastRunMs).toLocaleString()}, ${p.durationMs || 0} ms, ${lastEnd(p)}` : ""].filter(Boolean).join(" · ");
      // Preview runs a plugin once in the same sandbox and shows the result here only.
      const out = el("div", "plugin-output"); out.hidden = true;
      const move = (up) => button(up ? "Move left" : "Move right", async () => { const r = await run("plugin_move", { id: p.id, up }); if (!r) return; if (r.moved) load(); else say(`${name} is already ${up ? "first" : "last"} in the menu bar.`); });
      const d = fold(p.envKeys?.length ? "Settings and details" : "Details");
      d.dataset.id = p.id;
      if (p.envKeys?.length) d.append(settingsForm(p));
      d.append(el("p", "msg", facts));
      if (p.truncated) d.append(el("p", "msg", p.droppedLines ? `Output cut at 500 lines: ${p.droppedLines} not shown.` : "Output cut at 32 KB: the rest is not shown."));
      if (p.stderr) d.append(fold("Error output", el("pre", "code", p.stderr)));
      if (["dashboard", "both"].includes(p.render) && p.items?.length) { const o = el("div", "plugin-output"); p.items.forEach((line) => o.append(line.separator ? el("hr") : el("div", "", line.title || ""))); d.append(o); }
      d.append(pill(
        button("Run now", async () => { say(`Running ${name}…`); const r = await run("plugin_run", { id: p.id }, (x) => (x.output || `${name} ran, with no output`).slice(0, 2000)); if (r) load(); }),
        button("Preview", async () => {
          say(`Previewing ${name}…`); const r = await run("plugin_preview", { id: p.id }); if (!r) return;
          say(""); out.hidden = false;
          out.replaceChildren(el("p", "sub", r.timedOut ? `Stopped after ${p.timeoutSeconds} s. Nothing was scheduled.` : `Finished in ${r.durationMs || 0} ms. Nothing was scheduled and the menu bar is unchanged.`), el("pre", "", r.output || "(no output)"), ...(r.stderr ? [el("pre", "", r.stderr)] : []));
        }),
        hasOpen(p) && button("Open", () => run("plugin_open", { id: p.id })), hasGuide(p) && button("Guide", () => call("open_url", { url: p.guide })),
        ["menu-bar", "both"].includes(p.render) && move(true), ["menu-bar", "both"].includes(p.render) && move(false),
        button("Copy as JSON", async () => {
          const r = await run("plugin_export", { id: p.id }); if (!r) return;
          try { await navigator.clipboard.writeText(r.json); say(r.network ? `${name} copied. Pasting refuses network access, so share the folder instead.` : `${name} copied as JSON`); } catch (_) { say("Could not copy to the clipboard", true); }
        }),
        p.cacheBytes > 0 && button(`Clear ${size(p.cacheBytes)} cache`, async () => { if (await run("plugin_clear_cache", { id: p.id }, (r) => `Cleared ${size(r.cleared_bytes || 0)}`)) load(); }),
        remove(p)), out);
      item.append(d);
      return item;
    }
    await load();
  }
  window.TopFramePlugins = Object.freeze({ render, hasOpen, hasGuide });
})();
