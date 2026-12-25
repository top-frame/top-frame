/* Editable folder and display profiles. Uses the settings page's existing save queue. */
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
  const field = (label, input) => {
    const node = make("label", "", "set");
    node.append(make("span", label), input);
    return node;
  };

  function editor(settings, installed, save, onChange = () => {}, nameOf = (id) => id, call = null) {
    const view = make("div", "", "set col"), folders = make("div", "", "lanes"), profiles = make("div", "", "set col");
    const layout = settings.layouts ??= { folders: [], snapshots: {}, internal: "", external: "", auto: [] };
    layout.auto ??= [];
    const status = make("p", "", "mut small");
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
    let adding = null; // the folder an app was just picked for: its picker takes the focus back
    function appPicker(folder) {
      const wrap = make("div", "", "app-pick"), input = make("input"), results = make("div", "", "pill");
      input.type = "search"; input.placeholder = "Find an app to add"; input.setAttribute("aria-label", "Find an app to add to " + folder.name);
      const matches = () => {
        const q = input.value.trim().toLowerCase();
        return q ? catalog.filter((c) => c.key.includes(q) && !folder.apps.includes(c.app.id)).slice(0, 8).map((c) => c.app) : [];
      };
      const draw = () => results.replaceChildren(...matches().map((app) => button("Add " + app.name, () => { adding = folder; moveApp(app.id, folder); })));
      input.addEventListener("input", draw);
      input.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); const first = matches()[0]; if (first) { adding = folder; moveApp(first.id, folder); } } });
      wrap.append(input, results);
      if (adding === folder) { adding = null; setTimeout(() => input.focus({ preventScroll: true })); } // the next app can be typed at once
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
    let from = null; // the box a dragged app or folder comes from: it does not light up, and neither does any for a file or text
    const dragFrom = (node, type, value) => {
      node.draggable = true;
      node.addEventListener("dragstart", (e) => { e.dataTransfer.setData(type, value); e.dataTransfer.effectAllowed = "move"; from = node.closest(".lane"); });
      node.addEventListener("dragend", () => { from = null; });
    };
    function dropHere(node, action) {
      node.addEventListener("dragover", (e) => { if (!from || from === node) return; e.preventDefault(); e.dataTransfer.dropEffect = "move"; node.classList.add("over"); });
      node.addEventListener("dragleave", (e) => { if (!node.contains(e.relatedTarget)) node.classList.remove("over"); });
      node.addEventListener("drop", (e) => {
        e.preventDefault();
        from = null;
        node.classList.remove("over");
        action(e.dataTransfer);
      });
    }
    function appChip(id, canRemove) {
      const title = names.get(id) || nameOf(id);
      const chip = make("div", title, "achip");
      chip.title = id;
      dragFrom(chip, "application/x-topframe-app", id);
      if (canRemove) {
        const remove = button("×", () => moveApp(id, null));
        remove.classList.add("mini");
        remove.title = "Remove " + title; remove.setAttribute("aria-label", remove.title);
        chip.append(remove);
      }
      return chip;
    }
    function draw() {
      const grouped = new Set(layout.folders.flatMap((folder) => folder.apps));
      const unused = make("div", "", "lane lane-f");
      unused.append(make("strong", "Other apps"));
      const chips = (ids, canRemove) => { const box = make("div", "", "lane-chips"); box.append(...ids.map((id) => appChip(id, canRemove))); return box; };
      unused.append(chips(installed.filter((a) => !grouped.has(a.id)).map((a) => a.id), false));
      dropHere(unused, (data) => moveApp(data.getData("application/x-topframe-app"), null));
      folders.replaceChildren(unused);
      layout.folders.forEach((folder, i) => {
        const lane = make("div", "", "lane lane-f"), title = make("strong", folder.name, "lane-h");
        dragFrom(title, "application/x-topframe-folder", String(i));
        lane.append(title);
        if (folder.apps.length) lane.append(chips(folder.apps, true));
        lane.append(appPicker(folder));
        lane.append(field("Shows as", select([["pill", "Name"], ["symbol", "Symbol"], ["count", "Count"], ["dot", "Status dot"]], folder.style, folder.name + " style", (style) => { folder.style = style; change(); })));
        if (folder.style === "symbol") {
          const symbol = make("input");
          symbol.value = folder.symbol || "▤";
          symbol.maxLength = 3;
          symbol.addEventListener("change", () => { folder.symbol = symbol.value; save(); });
          lane.append(field("Symbol", symbol));
        }
        lane.append(field("Preview on hover", select([[0, "Off"], [150, "After 150 ms"], [300, "After 300 ms"], [500, "After 500 ms"], [800, "After 800 ms"]],
          String(folder.peek_ms), folder.name + " hover preview", (ms) => { folder.peek_ms = Number(ms); save(); })));
        // Optional global shortcut that opens this folder's menu. Settings refuses one that is invalid or already used.
        const shortcut = make("input", "", "input"); shortcut.type = "text"; shortcut.value = folder.hotkey || ""; shortcut.placeholder = "e.g. Ctrl+Alt+Cmd+KeyN";
        shortcut.setAttribute("aria-label", folder.name + " shortcut");
        shortcut.addEventListener("change", () => { folder.hotkey = shortcut.value.trim(); save(); });
        lane.append(field("Shortcut", shortcut));
        const reposition = (from, to) => {
          if (!Number.isInteger(from) || from < 0 || from >= layout.folders.length || to < 0 || to >= layout.folders.length || from === to) return;
          const [item] = layout.folders.splice(from, 1);
          layout.folders.splice(to, 0, item);
          change();
        };
        const controls = make("div", "", "pill");
        if (i) controls.append(button("Move up", () => reposition(i, i - 1)));
        if (i < layout.folders.length - 1) controls.append(button("Move down", () => reposition(i, i + 1)));
        controls.append(button("Rename", async () => {
          const value = await name("Folder name", layout.folders.filter((f) => f !== folder).map((f) => f.name), folder.name);
          if (value) { folder.name = value; change(); }
        }), button("Delete folder", () => {
          const [gone] = layout.folders.splice(i, 1); change();
          offerUndo(`Deleted folder ${gone.name}.`, () => layout.folders.splice(Math.min(i, layout.folders.length), 0, gone));
        }));
        lane.append(controls);
        dropHere(lane, (data) => {
          const other = data.getData("application/x-topframe-folder");
          if (other !== "") reposition(Number(other), i);
          else moveApp(data.getData("application/x-topframe-app"), folder);
        });
        folders.append(lane);
      });
      const names = Object.keys(layout.snapshots);
      profiles.replaceChildren(make("strong", "Layout snapshots"), button("Save current layout", async () => {
        const value = await name("Snapshot name", names);
        if (!value) return;
        if (!Object.prototype.hasOwnProperty.call(layout.snapshots, value) && names.length >= 24) { status.textContent = "Up to 24 layout snapshots are supported."; return; }
        Object.defineProperty(layout.snapshots, value, { enumerable: true, configurable: true, writable: true,
          value: { bar: [...settings.bar], visible: [...settings.hide.visible], always_hidden: [...settings.hide.always_hidden], hidden: [...(settings.hide.hidden || [])] } });
        change();
      }));
      for (const title of names) {
        const row = make("div", "", "pill");
        const use = button("Use", () => useLayout(title));
        use.title = "Switches to it now. Your settings stay as they are"; use.setAttribute("aria-label", "Use " + title);
        row.append(make("span", title), ...(call ? [use] : []), button("Restore", () => {
          const snap = layout.snapshots[title];
          settings.bar = [...snap.bar];
          settings.hide.visible = [...snap.visible];
          settings.hide.always_hidden = [...snap.always_hidden];
          // Snapshots from before 2.1 have no hidden list; like layouts.rs, they leave the Hidden section alone.
          if (Array.isArray(snap.hidden)) settings.hide.hidden = [...snap.hidden];
          change();
          status.textContent = "Restored " + title + ".";
        }), button("Delete", () => {
          // Deleting a snapshot also clears any rule that pointed at it; undo puts those back too.
          const snap = layout.snapshots[title], cleared = ["internal", "external"].filter((key) => layout[key] === title), rules = [...layout.auto];
          layout.auto = layout.auto.filter((rule) => rule.layout !== title);
          delete layout.snapshots[title];
          for (const key of cleared) layout[key] = "";
          change();
          offerUndo(`Deleted snapshot ${title}.`, () => {
            Object.defineProperty(layout.snapshots, title, { enumerable: true, configurable: true, writable: true, value: snap });
            for (const key of cleared) layout[key] = title;
            layout.auto = rules;
          });
        }));
        profiles.append(row);
      }
      const opts = [["", "Current layout"], ...names.map((n) => [n, n])];
      for (const [key, label] of [["internal", "Built-in display only"], ["external", "External display connected"]]) {
        profiles.append(field(label, select(opts, layout[key], label, (value) => { layout[key] = value; save(); })));
      }
      if (window.TopFrameWhen) profiles.append(rulesView(names));
      void drawNow();
    }
    // Layouts that switch by themselves: the first rule whose conditions all hold wins, before the display's layout.
    function rulesView(names) {
      const box = make("div", "", "set col"), title = make("div", "Switch by itself", "t");
      title.append(make("small", "The first rule that fits wins, before the two displays above. Several conditions in one rule all have to be true. Your settings come back when no rule fits"));
      box.append(title);
      layout.auto.forEach((rule, i) => {
        rule.when ??= {};
        const row = make("div", "", "layout-rule"), head = make("div", "", "pill"), what = `rule ${i + 1}`;
        head.append(make("span", "Use"), select(names.map((n) => [n, n]), rule.layout, `Layout of ${what}`, (value) => { rule.layout = value; save(); }), make("span", "while"));
        if (i) {
          const up = button("Move up", () => { layout.auto.splice(i - 1, 0, ...layout.auto.splice(i, 1)); change(); });
          up.setAttribute("aria-label", `Move ${what} up`); head.append(up);
        }
        const gone = button("Delete", () => { layout.auto.splice(i, 1); change(); offerUndo("Deleted the rule.", () => layout.auto.splice(i, 0, rule)); });
        gone.setAttribute("aria-label", `Delete ${what}`); head.append(gone);
        row.append(head, window.TopFrameWhen.editor(rule.when, { apps: installed, what, change: save }));
        box.append(row);
      });
      const add = button("Add a rule", () => { layout.auto.push({ layout: names[0], when: {} }); change(); });
      add.disabled = !names.length || layout.auto.length >= 24;
      box.append(add);
      if (!names.length) box.append(make("small", "Save a layout first, then pick when to use it.", "mut small"));
      return box;
    }
    // Which layout the menu bar has right now, and who picked it. Read again while the page is open.
    const now = make("p", "", "mut small layout-now"), WHO = { hand: "picked by you", rule: "picked by a rule", display: "picked by the display" };
    let shownNow = null;
    async function drawNow() {
      if (!call || !Object.keys(layout.snapshots).length) { shownNow = null; now.replaceChildren(); return; }
      const r = await call("layout_now"), key = JSON.stringify(r);
      if (!r || r.__error || typeof r.by !== "string" || key === shownNow) return;
      shownNow = key;
      now.replaceChildren(make("span", r.name ? `In use now: ${r.name}, ${WHO[r.by] || r.by}. ` : "In use now: your settings. "),
        ...(r.by === "hand" ? [button("Choose automatically", () => useLayout(null))] : []));
    }
    async function useLayout(name) {
      const r = await call("layout_use", { name });
      if (r?.__error) { status.textContent = r.__error; return; }
      status.textContent = name ? `Using ${name} until you choose automatically or quit Top Frame.` : "The layout is chosen automatically again.";
      void drawNow();
    }
    if (call) { const timer = setInterval(() => { if (!view.isConnected) clearInterval(timer); else void drawNow(); }, 3000); }
    view.append(button("New folder", async () => {
      if (layout.folders.length >= 12) { status.textContent = "Up to 12 folders are supported."; return; }
      const value = await name("Folder name", layout.folders.map((f) => f.name));
      if (!value) return;
      layout.folders.push({ name: value, style: "pill", symbol: "▤", peek_ms: 0, apps: [] });
      change();
    }), status, folders, now, profiles);
    draw();
    // For names that come in later; not while the user is typing or dragging in here.
    view.refresh = () => { if (!from && !view.contains(document.activeElement)) draw(); };
    return view;
  }
  window.TopFrameLayouts = { editor };
})();
