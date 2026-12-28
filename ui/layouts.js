/* Editable folder and display profiles. Uses the settings page's existing save queue. */
(() => {
  /** Dragging between boxes with pointer events, not HTML5 drag: in the app's web view that one stuttered, showed a
   *  poor picture of the app and flew it back. Here the picture follows the pointer and the page scrolls at its edges. */
  const drag = (() => {
    const targets = new WeakMap(); // box → { data → may it go here, data → take it }
    let now = null; // the press or drag in progress
    const under = (x, y) => {
      for (let n = document.elementFromPoint(x, y); n; n = n.parentElement) {
        const t = targets.get(n);
        if (t) return t.accepts(now.data, n) ? n : null;
      }
      return null;
    };
    const light = (node) => { if (now.over === node) return; now.over?.classList.remove("over"); now.over = node; node?.classList.add("over"); };
    const place = () => {
      now.ghost.style.transform = `translate(${now.x - now.dx}px, ${now.y - now.dy}px)`;
      light(under(now.x, now.y));
    };
    const scroller = (n) => {
      for (; n; n = n.parentElement) if (n.scrollHeight > n.clientHeight && /auto|scroll/.test(getComputedStyle(n).overflowY)) return n;
      return document.scrollingElement;
    };
    // One frame at a time: near the top or bottom edge the list moves on, so a section off the screen can be reached.
    const scroll = () => {
      if (!now?.ghost) return;
      const box = now.scroller.getBoundingClientRect(), top = Math.max(0, box.top), bottom = Math.min(innerHeight, box.bottom), edge = 48;
      const by = now.y < top + edge ? -Math.min(1, (top + edge - now.y) / edge) : now.y > bottom - edge ? Math.min(1, (now.y - bottom + edge) / edge) : 0;
      if (by) { const was = now.scroller.scrollTop; now.scroller.scrollTop += by * 14; if (now.scroller.scrollTop !== was) place(); }
      now.frame = requestAnimationFrame(scroll);
    };
    const start = () => {
      const { node, opts } = now, picture = opts.picture?.() || node, r = picture.getBoundingClientRect();
      const ghost = document.createElement("div"), copy = picture.cloneNode(true);
      ghost.className = "drag-ghost " + (opts.ghost || ""); ghost.setAttribute("aria-hidden", "true");
      copy.style.width = r.width + "px";
      ghost.append(copy);
      // Keep the spot that was taken hold of under the pointer.
      now.dx = Math.min(r.width, Math.max(0, now.x0 - r.left)); now.dy = Math.min(r.height, Math.max(0, now.y0 - r.top));
      document.body.append(ghost);
      now.ghost = ghost; now.scroller = scroller(node.parentElement);
      node.classList.add("drag"); document.documentElement.classList.add("app-dragging");
      opts.start?.();
      now.frame = requestAnimationFrame(scroll);
    };
    const finish = (drop) => {
      const d = now; if (!d) return;
      const to = drop && d.ghost ? d.over : null;
      if (d.ghost) light(null);
      now = null;
      removeEventListener("pointermove", move, true); removeEventListener("pointerup", up, true);
      removeEventListener("pointercancel", cancel, true); removeEventListener("keydown", key, true);
      removeEventListener("blur", cancel); removeEventListener("scroll", scrolled, true);
      if (!d.ghost) return;
      cancelAnimationFrame(d.frame); d.ghost.remove();
      d.node.classList.remove("drag"); document.documentElement.classList.remove("app-dragging");
      d.opts.end?.();
      if (to) targets.get(to).drop(d.data);
    };
    const move = (e) => {
      if (e.pointerId !== now.id) return;
      if (!e.buttons) return finish(false); // the release was never told
      now.x = e.clientX; now.y = e.clientY;
      if (!now.ghost) { if (Math.hypot(now.x - now.x0, now.y - now.y0) < 4) return; start(); }
      e.preventDefault();
      place();
    };
    const up = (e) => { if (e.pointerId === now.id) finish(true); };
    const cancel = () => finish(false);
    const key = (e) => { if (e.key === "Escape" && now.ghost) { e.preventDefault(); e.stopPropagation(); finish(false); } };
    const scrolled = () => { if (now.ghost) place(); };
    return {
      active: () => !!now?.ghost,
      /** `node` can be dragged and carries `data`. */
      source(node, data, opts = {}) {
        node.classList.add("draggable");
        node.addEventListener("pointerdown", (e) => {
          if (e.button !== 0 || e.target.closest("button, input, select, textarea")) return;
          finish(false);
          e.preventDefault(); // no text selection on the way
          if (node.tabIndex >= 0) node.focus({ preventScroll: true });
          now = { node, data, opts, id: e.pointerId, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY, over: null, ghost: null };
          addEventListener("pointermove", move, true); addEventListener("pointerup", up, true);
          addEventListener("pointercancel", cancel, true); addEventListener("keydown", key, true);
          addEventListener("blur", cancel); addEventListener("scroll", scrolled, true);
        });
      },
      /** What is dropped on `node` goes to `drop`, if `accepts` says it can. */
      target(node, accepts, drop) { targets.set(node, { accepts, drop }); },
    };
  })();
  window.TopFrameDrag = drag;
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
    // The box a dragged app or folder comes from does not light up: dropping it there changes nothing.
    const dragFrom = (node, data) => drag.source(node, data, { ghost: "lane-chips" });
    const dropHere = (node, action) => drag.target(node, (data) => data.from() !== node, action);
    function appChip(id, canRemove) {
      const title = names.get(id) || nameOf(id);
      const chip = make("div", title, "achip");
      chip.title = id;
      dragFrom(chip, { app: id, from: () => chip.closest(".lane") });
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
      dropHere(unused, (data) => { if (data.app) moveApp(data.app, null); });
      folders.replaceChildren(unused);
      layout.folders.forEach((folder, i) => {
        const lane = make("div", "", "lane lane-f"), title = make("strong", folder.name, "lane-h");
        dragFrom(title, { folder: i, from: () => lane });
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
          if (data.folder != null) reposition(data.folder, i);
          else moveApp(data.app, folder);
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
        const row = make("div", "", "pill layout-saved"), acts = make("div", "", "pill");
        const use = button("Use", () => useLayout(title));
        use.title = "Switches to it now. Your settings stay as they are"; use.setAttribute("aria-label", "Use " + title);
        acts.append(...(call ? [use] : []), button("Restore", () => {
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
        row.append(make("span", title, "grow"), acts);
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
      box.append(...window.TopFrameWhen.rules(layout.auto, { key: "layout", options: names.map((n) => [n, n]), label: "Layout", apps: installed, save, change,
        removed: (rule, i) => offerUndo("Deleted the rule.", () => layout.auto.splice(i, 0, rule)) }));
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
    view.refresh = () => { if (!drag.active() && !view.contains(document.activeElement)) draw(); };
    return view;
  }
  window.TopFrameLayouts = { editor };
})();
