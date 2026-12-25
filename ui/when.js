/* The conditions that bring a hidden icon back, or switch the menu bar layout or the mode. Edits a `When` of the tray (when.rs) in place. */
(() => {
  const DAYS = [[1, "Mon"], [2, "Tue"], [3, "Wed"], [4, "Thu"], [5, "Fri"], [6, "Sat"], [0, "Sun"]];
  const make = (tag, text, cls) => {
    const node = document.createElement(tag);
    if (text) node.textContent = text;
    if (cls) node.className = cls;
    return node;
  };
  const hhmm = (m) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
  const hasTime = (w) => !!w.days?.length || (w.from_min || 0) !== (w.to_min || 0);

  // One entry per kind of condition: whether it is set, what "Add a condition" starts with, how it is taken away, and how it reads.
  const KINDS = {
    power: { label: "Power", has: (w) => !!w.power, set: (w) => { w.power = "battery"; }, clear: (w) => { w.power = ""; }, text: (w) => (w.power === "charger" ? "on the charger" : "on battery") },
    level: { label: "Battery level", has: (w) => !!w.battery_below, set: (w) => { w.battery_below = 30; }, clear: (w) => { w.battery_below = 0; }, text: (w) => `battery below ${w.battery_below} %` },
    wifi: { label: "Wi-Fi network", has: (w) => !!w.wifi, set: (w) => { w.wifi = "on"; w.ssid = ""; }, clear: (w) => { w.wifi = ""; w.ssid = ""; }, text: (w) => (!w.ssid ? "Wi-Fi without a name yet" : w.wifi === "other" ? `on another Wi-Fi than ${w.ssid}` : `on Wi-Fi ${w.ssid}`) },
    vpn: { label: "VPN", has: (w) => w.vpn != null, set: (w) => { w.vpn = true; }, clear: (w) => { w.vpn = null; }, text: (w) => (w.vpn ? "VPN on" : "VPN off") },
    display: { label: "External display", has: (w) => w.external_display != null, set: (w) => { w.external_display = true; }, clear: (w) => { w.external_display = null; }, text: (w) => (w.external_display ? "external display connected" : "no external display") },
    call: { label: "Camera or microphone in use", has: (w) => !!w.call, set: (w) => { w.call = true; }, clear: (w) => { w.call = false; }, text: () => "camera or microphone in use" },
    app: { label: "App running", has: (w) => !!w.app, set: () => {}, clear: (w) => { w.app = ""; }, text: (w, name) => `${name(w.app)} runs` },
    time: { label: "Days and hours", has: hasTime, set: (w) => { w.days = [1, 2, 3, 4, 5]; w.from_min = 540; w.to_min = 1020; }, clear: (w) => { w.days = []; w.from_min = 0; w.to_min = 0; },
      text: (w) => [w.days?.length ? DAYS.filter(([d]) => w.days.includes(d)).map(([, n]) => n).join(", ") : "every day", w.from_min !== w.to_min ? `${hhmm(w.from_min)}–${hhmm(w.to_min)}` : ""].filter(Boolean).join(" ") },
  };

  const nameIn = (apps) => (id) => apps.find((a) => a.id === id)?.name || id;
  /** The conditions in words, for a summary line. Empty when nothing is set. */
  const text = (when, apps = []) => Object.values(KINDS).filter((k) => k.has(when)).map((k) => k.text(when, nameIn(apps))).join(" · ");

  function select(options, value, label, change) {
    const node = make("select");
    node.setAttribute("aria-label", label);
    node.append(...options.map(([v, t]) => new Option(t, v)));
    node.value = value;
    node.addEventListener("change", () => change(node.value));
    return node;
  }

  /** The form for one `When`. `what` names it for screen readers; `change` runs after every edit; kinds in `without` are not offered. */
  function editor(when, { apps = [], what, change, without = [] }) {
    const view = make("div", "", "when"), rows = make("div", "", "when-rows");
    // Kinds just added that hold no value yet (an app still to be picked), so their row stays.
    const open = new Set();
    const named = (label) => `${label} for ${what}`;
    const controls = {
      power: () => [select([["battery", "On battery"], ["charger", "On the charger"]], when.power, named("Power"), (v) => { when.power = v; change(); })],
      level: () => {
        const input = make("input"); input.type = "number"; input.min = 1; input.max = 100; input.value = when.battery_below; input.setAttribute("aria-label", named("Battery below, percent"));
        input.addEventListener("change", () => { const n = Math.round(Number(input.value)); when.battery_below = input.value.trim() && Number.isFinite(n) ? Math.min(100, Math.max(1, n)) : when.battery_below; input.value = when.battery_below; change(); });
        return [make("span", "Battery below"), input, make("span", "%")];
      },
      wifi: () => {
        const input = make("input"); input.type = "text"; input.maxLength = 64; input.value = when.ssid || ""; input.placeholder = "Network name"; input.setAttribute("aria-label", named("Wi-Fi network name"));
        input.addEventListener("change", () => { when.ssid = input.value.trim(); change(); });
        return [select([["on", "On the Wi-Fi network"], ["other", "On any other Wi-Fi than"]], when.wifi, named("Wi-Fi"), (v) => { when.wifi = v; change(); }), input];
      },
      vpn: () => [select([["1", "VPN on"], ["", "VPN off"]], when.vpn ? "1" : "", named("VPN"), (v) => { when.vpn = !!v; change(); })],
      display: () => [select([["1", "External display connected"], ["", "No external display"]], when.external_display ? "1" : "", named("External display"), (v) => { when.external_display = !!v; change(); })],
      call: () => [make("span", "Camera or microphone in use")],
      app: () => {
        // macOS's own extras always run, so they are no condition.
        const list = apps.filter((a) => a.id !== "com.apple.systemuiserver");
        const known = when.app && !list.some((a) => a.id === when.app) ? [...list, { id: when.app, name: when.app }] : list;
        return [make("span", "This app runs"), select([["", "Choose an open app…"], ...known.map((a) => [a.id, a.name])], when.app || "", named("App"), (v) => { when.app = v; if (v) open.delete("app"); else open.add("app"); change(); })];
      },
      time: () => {
        const days = make("div", "", "mods");
        for (const [day, name] of DAYS) {
          const label = make("label"), box = make("input"); box.type = "checkbox"; box.checked = (when.days || []).includes(day);
          box.addEventListener("change", () => { when.days = (when.days || []).filter((d) => d !== day); if (box.checked) when.days.push(day); when.days.sort((a, b) => a - b); open.add("time"); change(); });
          label.append(box, name); days.append(label);
        }
        const time = (key, name) => {
          const input = make("input"); input.type = "time"; input.value = hhmm(when[key] || 0); input.setAttribute("aria-label", named(name));
          input.addEventListener("change", () => { const [h, m] = input.value.split(":").map(Number); if (!input.value || !Number.isFinite(h)) { input.value = hhmm(when[key] || 0); return; } when[key] = h * 60 + (m || 0); open.add("time"); change(); });
          return input;
        };
        const until = make("span", "", "when-to"); until.append(make("span", "to"), time("to_min", "To"));
        return [days, make("span", "from"), time("from_min", "From"), until];
      },
    };
    const draw = (focus) => {
      const shown = Object.keys(KINDS).filter((k) => KINDS[k].has(when) || open.has(k));
      const lines = shown.map((kind) => {
        const line = make("div", "", "when-row"), gone = make("button", "×", "btn mini");
        gone.type = "button"; gone.setAttribute("aria-label", `Remove condition: ${KINDS[kind].label}, ${what}`);
        gone.addEventListener("click", () => { KINDS[kind].clear(when); open.delete(kind); draw(); change(); view.querySelector(".when-add")?.focus(); });
        line.append(...controls[kind](), gone); line.dataset.kind = kind;
        return line;
      });
      const left = Object.entries(KINDS).filter(([k]) => !shown.includes(k) && !without.includes(k));
      const add = select([["", shown.length ? "And…" : "Add a condition…"], ...left.map(([k, v]) => [k, v.label])], "", named("Add a condition"), (kind) => {
        if (!kind) return;
        KINDS[kind].set(when); open.add(kind); draw(kind); change();
      });
      add.className = "when-add";
      rows.replaceChildren(...lines, ...(left.length ? [add] : []));
      if (focus) rows.querySelector(`[data-kind="${focus}"] :is(select, input, button)`)?.focus();
    };
    draw();
    view.append(rows);
    return view;
  }
  /**
   * Rules in order, of which the first that holds wins: what to use, and the form for when. `key` is the field of a rule that
   * holds the choice, `options` its [value, label] pairs. `change` saves and draws again, `removed(rule, i)` runs after a delete.
   */
  function rules(list, { key, options, label, apps, without, save, change, removed }) {
    const button = (text, name, run) => { const b = make("button", text, "btn"); b.type = "button"; if (name) b.setAttribute("aria-label", name); b.addEventListener("click", run); return b; };
    const rows = list.map((rule, i) => {
      rule.when ??= {};
      const row = make("div", "", "layout-rule"), head = make("div", "", "pill"), what = `rule ${i + 1}`;
      head.append(make("span", "Use"), select(options, rule[key], `${label} of ${what}`, (value) => { rule[key] = value; save(); }), make("span", "while"));
      if (i) head.append(button("Move up", `Move ${what} up`, () => { list.splice(i - 1, 0, ...list.splice(i, 1)); change(); }));
      head.append(button("Delete", `Delete ${what}`, () => { list.splice(i, 1); change(); removed?.(rule, i); }));
      row.append(head, editor(rule.when, { apps, what, change: save, without }));
      return row;
    });
    const add = button("Add a rule", "", () => { list.push({ [key]: options[0][0], when: {} }); change(); });
    add.disabled = !options.length || list.length >= 24;
    return [...rows, add];
  }
  window.TopFrameWhen = { editor, text, rules };
})();
