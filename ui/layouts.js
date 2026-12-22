/* Settings › Hide icons: folders in the menu bar and saved layouts. Uses the settings page's save queue. */
(() => {
  const make = (tag, text, cls) => {
    const node = document.createElement(tag);
    if (text) node.textContent = text;
    if (cls) node.className = cls;
    return node;
  };
  const button = (label, action) => {
    const node = make("button", label, "btn");
    node.type = "button";
    node.addEventListener("click", action);
    return node;
  };
  const select = (values, value, label, onChange) => {
    const node = make("select");
    node.setAttribute("aria-label", label);
    // A stored value that is none of the offered choices (a hand-edited file, an older build) is shown as it is, not left blank.
    const shown = value == null || values.some(([key]) => String(key) === String(value)) ? values : [...values, [value, String(value)]];
    for (const [key, title] of shown) {
      const option = make("option", title);
      option.value = key;
      node.append(option);
    }
    node.value = value;
    node.addEventListener("change", () => onChange(node.value));
    return node;
  };
  const row = (title, sub, ...controls) => {
    const node = make("div", "", "set"), t = make("div", "", "t");
    t.append(make("span", title));
    if (sub) t.append(make("small", sub));
    node.append(t, ...controls);
    return node;
  };
  const input = (label, value, onChange) => {
    const node = make("input");
    node.type = "text";
    node.value = value;
    node.setAttribute("aria-label", label);
    node.addEventListener("change", () => onChange(node.value));
    return node;
  };

  function editor(settings, installed, save, onChange = () => {}) {
    const view = make("div"), folders = make("div"), profiles = make("div");
    const layout = settings.layouts ??= { folders: [], snapshots: {}, internal: "", external: "" };
    const status = make("p", "", "msg");
    status.setAttribute("role", "status");
    const name = async (label, used, initial = "") => {
      const value = (await window.TopFrameDialogs.text(label, initial))?.trim();
      if (!value) return null;
      if ([...value].length > 32 || used.some((n) => n.toLowerCase() === value.toLowerCase())) {
        status.textContent = "Choose a unique name of up to 32 characters.";
        return null;
      }
      return value;
    };
    // A deletion can be undone for ten seconds, through the status line. Any other change commits it.
    let undo = null, undoTimer = 0;
    const clearUndo = () => { if (!undo) return; undo = null; clearTimeout(undoTimer); status.replaceChildren(); };
    const offerUndo = (text, restore) => {
      undo = restore; clearTimeout(undoTimer); undoTimer = setTimeout(clearUndo, 10000);
      const again = button("Undo", () => { const r = undo; clearUndo(); r(); change(); status.textContent = "Restored."; });
      status.replaceChildren(make("span", text + " "), again);
    };
    const change = () => { clearUndo(); save(); draw(); onChange(); };
    // The app list is built once per editor; each folder's picker filters it as the user types.
    const catalog = installed.map((app) => ({ app, key: `${app.name} ${app.id}`.toLowerCase() }));
    function appPicker(folder) {
      const wrap = make("div", "", "names"), input = make("input"), results = make("div", "", "pill");
      input.type = "search"; input.placeholder = "Find an app to add"; input.setAttribute("aria-label", "Find an app to add to " + folder.name);
      const matches = () => {
        const q = input.value.trim().toLowerCase();
        return q ? catalog.filter((c) => c.key.includes(q) && !folder.apps.includes(c.app.id)).slice(0, 8).map((c) => c.app) : [];
      };
      const draw = () => results.replaceChildren(...matches().map((app) => button("Add " + app.name, () => moveApp(app.id, folder))));
      input.addEventListener("input", draw);
      input.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); const first = matches()[0]; if (first) moveApp(first.id, folder); } });
      wrap.append(input, results);
      return wrap;
    }
    const moveApp = (id, to) => {
      if (!id) return;
      for (const folder of layout.folders) folder.apps = folder.apps.filter((app) => app !== id);
      if (to) {
        to.apps.push(id);
        settings.hide.visible = settings.hide.visible.filter((app) => app !== id);
        settings.hide.always_hidden = settings.hide.always_hidden.filter((app) => app !== id);
        settings.hide.hidden = (settings.hide.hidden || []).filter((app) => app !== id);
      }
      change();
    };
    const names = new Map(installed.map((app) => [app.id, app.name]));
    // Apps are dragged here from the three lists above, which hand over the app's id.
    function dropHere(node, folder) {
      node.addEventListener("dragover", (e) => { e.preventDefault(); node.classList.add("over"); });
      node.addEventListener("dragleave", (e) => { if (!node.contains(e.relatedTarget)) node.classList.remove("over"); });
      node.addEventListener("drop", (e) => {
        e.preventDefault();
        node.classList.remove("over");
        const id = e.dataTransfer.getData("text/plain");
        if (names.has(id)) moveApp(id, folder);
      });
    }
    function appChip(id) {
      const title = names.get(id) || id, chip = make("span", title, "chip name"), x = make("button", "×", "btn mini");
      x.type = "button";
      x.setAttribute("aria-label", "Remove " + title);
      x.addEventListener("click", () => moveApp(id, null));
      chip.append(x);
      return chip;
    }
    const opened = new Set();
    function draw() {
      folders.replaceChildren();
      layout.folders.forEach((folder, i) => {
        const lane = make("div", "", "folder"), chips = make("div", "", "pill"), fold = make("details", "", "more"), sum = make("summary"), chev = make("i", "", "chev");
        chev.setAttribute("aria-hidden", "true");
        sum.append(chev, "Options for " + folder.name);
        fold.open = opened.has(folder.name);
        fold.addEventListener("toggle", () => (fold.open ? opened.add(folder.name) : opened.delete(folder.name)));
        chips.append(...folder.apps.map(appChip));
        lane.append(row(folder.name, folder.apps.length ? null : "Drag an app here from a list above, or find one"), chips, appPicker(folder), fold);
        fold.append(sum, row("In the menu bar", null, select([["pill", "Name"], ["symbol", "Symbol"], ["count", "Number of apps"], ["dot", "Dot"]], folder.style, folder.name + " style", (style) => { folder.style = style; change(); })));
        if (folder.style === "symbol") {
          const symbol = input(folder.name + " symbol", folder.symbol || "▤", (v) => { folder.symbol = v; save(); });
          symbol.maxLength = 3;
          fold.append(row("Symbol", null, symbol));
        }
        const shortcut = input(folder.name + " shortcut", folder.hotkey || "", (v) => { folder.hotkey = v.trim(); save(); });
        shortcut.placeholder = "Ctrl+Alt+Cmd+KeyN";
        // Settings refuses a shortcut that is invalid or already used.
        fold.append(row("Open when the pointer rests on it", null, select([[0, "Off"], [150, "After 0.15 s"], [300, "After 0.3 s"], [500, "After 0.5 s"], [800, "After 0.8 s"]], String(folder.peek_ms), folder.name + " hover preview", (ms) => { folder.peek_ms = Number(ms); save(); })), row("Shortcut", null, shortcut));
        const move = (to) => { const [item] = layout.folders.splice(i, 1); layout.folders.splice(to, 0, item); change(); };
        const controls = make("div", "", "pill");
        if (i) controls.append(button("Move up", () => move(i - 1)));
        if (i < layout.folders.length - 1) controls.append(button("Move down", () => move(i + 1)));
        controls.append(button("Rename", async () => {
          const value = await name("Folder name", layout.folders.filter((f) => f !== folder).map((f) => f.name), folder.name);
          if (value) { if (opened.delete(folder.name)) opened.add(value); folder.name = value; change(); }
        }), button("Delete folder", () => {
          const [gone] = layout.folders.splice(i, 1); change();
          offerUndo(`Deleted folder ${gone.name}.`, () => layout.folders.splice(Math.min(i, layout.folders.length), 0, gone));
        }));
        fold.append(controls);
        dropHere(lane, folder);
        folders.append(lane);
      });
      const names = Object.keys(layout.snapshots);
      profiles.replaceChildren(row("Saved layouts", "What is in the menu bar and what is hidden, to go back to later", button("Save current layout", async () => {
        const value = await name("Layout name", names);
        if (!value) return;
        if (!(value in layout.snapshots) && names.length >= 24) { status.textContent = "Up to 24 saved layouts."; return; }
        Object.defineProperty(layout.snapshots, value, { enumerable: true, configurable: true, writable: true,
          value: { bar: [...settings.bar], visible: [...settings.hide.visible], always_hidden: [...settings.hide.always_hidden], hidden: [...(settings.hide.hidden || [])] } });
        change();
      })));
      for (const title of names) {
        const pill = make("div", "", "pill");
        pill.append(button("Use", () => {
          const snap = layout.snapshots[title];
          settings.bar = [...snap.bar];
          settings.hide.visible = [...snap.visible];
          settings.hide.always_hidden = [...snap.always_hidden];
          // Snapshots from before 2.1 have no hidden list; like layouts.rs, they leave the Hidden section alone.
          if (Array.isArray(snap.hidden)) settings.hide.hidden = [...snap.hidden];
          change();
          status.textContent = title + " is in use.";
        }), button("Delete", () => {
          // Deleting a snapshot also clears any display rule that pointed at it; undo puts those back too.
          const snap = layout.snapshots[title], cleared = ["internal", "external"].filter((key) => layout[key] === title);
          delete layout.snapshots[title];
          for (const key of cleared) layout[key] = "";
          change();
          offerUndo(`Deleted layout ${title}.`, () => {
            Object.defineProperty(layout.snapshots, title, { enumerable: true, configurable: true, writable: true, value: snap });
            for (const key of cleared) layout[key] = title;
          });
        }));
        pill.querySelectorAll("button").forEach((b) => b.setAttribute("aria-label", `${b.textContent} ${title}`));
        profiles.append(row(title, null, pill));
      }
      if (!names.length) return;
      const opts = [["", "Leave as it is"], ...names.map((n) => [n, n])];
      for (const [key, title, sub] of [["internal", "On the built-in display alone", "Switches to this layout by itself"], ["external", "With an external display", "Switches to this layout by itself"]]) {
        profiles.append(row(title, sub, select(opts, layout[key], title, (value) => { layout[key] = value; save(); })));
      }
    }
    view.append(row("Folders", "One menu bar item that opens a list of apps", button("New folder", async () => {
      if (layout.folders.length >= 12) { status.textContent = "Up to 12 folders."; return; }
      const value = await name("Folder name", layout.folders.map((f) => f.name));
      if (!value) return;
      layout.folders.push({ name: value, style: "pill", symbol: "▤", peek_ms: 0, apps: [] });
      change();
    })), folders, status, profiles);
    draw();
    return view;
  }
  window.TopFrameLayouts = { editor };
})();
