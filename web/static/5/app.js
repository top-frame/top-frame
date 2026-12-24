"use strict";

const $ = (selector, parent = document) =>
  parent.querySelector(selector);

const $$ = (selector, parent = document) =>
  [...parent.querySelectorAll(selector)];

const root = document.documentElement;
const reduceMotion = matchMedia("(prefers-reduced-motion: reduce)");
const systemLight = matchMedia("(prefers-color-scheme: light)");

function element(tag, className = "", text = "") {
  const node = document.createElement(tag);

  if (className) node.className = className;
  if (text !== "") node.textContent = text;

  return node;
}

/* ---------------------------------------------------------
   Website appearance
   --------------------------------------------------------- */

function getStoredMode() {
  try {
    return localStorage.getItem("top-frame-site-mode");
  } catch {
    return null;
  }
}

function applyMode(mode) {
  if (mode === "light" || mode === "dark") {
    root.dataset.mode = mode;
  } else {
    delete root.dataset.mode;
    mode = "system";
  }

  const labels = {
    system: "System",
    dark: "Dark",
    light: "Light"
  };

  const icons = {
    system: "◐",
    dark: "☾",
    light: "☀"
  };

  const next = {
    system: "dark",
    dark: "light",
    light: "system"
  };

  $("#appearance span").textContent = icons[mode];

  const label = `Website appearance: ${labels[mode]}. ` +
    `Switch to ${labels[next[mode]]}.`;

  $("#appearance").setAttribute("aria-label", label);
  $("#appearance").title = label;

  const light = mode === "light" ||
    (mode === "system" && systemLight.matches);

  $('meta[name="theme-color"]').content =
    light ? "#f4f6ef" : "#08130e";
}

applyMode(getStoredMode());

$("#appearance").addEventListener("click", () => {
  const current = root.dataset.mode || "system";

  const next = {
    system: "dark",
    dark: "light",
    light: "system"
  }[current];

  applyMode(next);

  try {
    localStorage.setItem("top-frame-site-mode", next);
  } catch {
    // Appearance still works if storage is unavailable.
  }
});

systemLight.addEventListener("change", () => {
  if (!root.dataset.mode) applyMode("system");

  if (activeTheme === 0) {
    applyTheme(0);
  }
});

/* ---------------------------------------------------------
   Mobile navigation
   --------------------------------------------------------- */

const menuButton = $("#menuButton");
const navigation = $("#navigation");

function setMenu(open) {
  navigation.classList.toggle("open", open);
  menuButton.setAttribute("aria-expanded", String(open));
  menuButton.textContent = open ? "×" : "☰";
}

menuButton.addEventListener("click", () => {
  setMenu(!navigation.classList.contains("open"));
});

$$("a", navigation).forEach(link => {
  link.addEventListener("click", () => setMenu(false));
});

document.addEventListener("click", event => {
  if (!event.target.closest(".nav")) {
    setMenu(false);
  }
});

document.addEventListener("keydown", event => {
  if (event.key === "Escape" &&
      navigation.classList.contains("open")) {
    setMenu(false);
    menuButton.focus();
  }
});

/* ---------------------------------------------------------
   Original CSS winter landscape
   --------------------------------------------------------- */

const forest = $("#forest");

for (let i = 0; i < 21; i++) {
  const tree = element("i", "tree");

  tree.style.left = `${i * 5.5 - 8}%`;
  tree.style.height = `${18 + (i * 13) % 24}%`;
  tree.style.width = `${45 + (i * 19) % 58}px`;
  tree.style.opacity = String(.6 + (i % 4) * .1);

  forest.append(tree);
}

/* ---------------------------------------------------------
   Native modal sheets: Escape, outside click, focus return
   --------------------------------------------------------- */

const openers = new WeakMap();

function openSheet(dialog, trigger) {
  openers.set(dialog, trigger || document.activeElement);

  if (!dialog.open) {
    dialog.showModal();
  }

  dialog.scrollTop = 0;

  const closeButton = $("[data-close]", dialog);
  closeButton?.focus({ preventScroll: true });
}

$$("dialog").forEach(dialog => {
  $("[data-close]", dialog).addEventListener("click", () => {
    dialog.close();
  });

  dialog.addEventListener("click", event => {
    if (event.target !== dialog) return;

    const rect = dialog.getBoundingClientRect();

    const outside =
      event.clientX < rect.left ||
      event.clientX > rect.right ||
      event.clientY < rect.top ||
      event.clientY > rect.bottom;

    if (outside) dialog.close();
  });

  dialog.addEventListener("close", () => {
    const opener = openers.get(dialog);

    if (opener?.isConnected) {
      opener.focus({ preventScroll: true });
    }
  });
});

/* ---------------------------------------------------------
   All 40 theme names.
   Colours are illustrative website preview palettes,
   not extracted application theme definitions.

   [name, background, surface, ink, accent, secondary,
    tertiary, positive]
   --------------------------------------------------------- */

const themes = [
  ["System",
    "17191d", "24272d", "f8f9fc",
    "36a0ff", "d66bff", "ffae25", "44d778"],

  ["Graphite",
    "252629", "35363b", "f6f6f8",
    "b7b8be", "a7a8ae", "e0a753", "57ce8a"],

  ["High Contrast",
    "000000", "141414", "ffffff",
    "59baff", "ff78cc", "ffdb00", "50ff88"],

  ["Midnight",
    "0e152a", "192440", "edf3ff",
    "6994ff", "ab8afa", "ff9c4c", "4ae18b"],

  ["Nord",
    "2e3440", "3b4252", "eceff4",
    "88c0d0", "b48ead", "d08770", "a3be8c"],

  ["Dracula",
    "282a36", "343746", "f8f8f2",
    "bd93f9", "ff79c6", "ffb86c", "50fa7b"],

  ["Solarized Light",
    "fdf6e3", "eee8d5", "193b45",
    "268bd2", "6c71c4", "cb4b16", "859900"],

  ["Solarized Dark",
    "002b36", "073642", "eff5e7",
    "268bd2", "9c9fe3", "db6b37", "a4ba26"],

  ["Catppuccin Latte",
    "eff1f5", "ffffff", "34384d",
    "8839ef", "ea76cb", "fe640b", "40a02b"],

  ["Catppuccin Mocha",
    "1e1e2e", "313244", "cdd6f4",
    "cba6f7", "f5c2e7", "fab387", "a6e3a1"],

  ["Tokyo Night",
    "1a1b26", "24283b", "d7e0ff",
    "7aa2f7", "bb9af7", "ff9e64", "9ece6a"],

  ["Gruvbox",
    "282828", "3c3836", "fbf1c7",
    "fe8019", "d3869b", "fabd2f", "b8bb26"],

  ["Rosé Pine",
    "191724", "26233a", "e0def4",
    "ebbcba", "c4a7e7", "f6c177", "9ccfd8"],

  ["Monokai",
    "272822", "3e3d32", "f8f8f2",
    "66d9ef", "f92672", "fd971f", "a6e22e"],

  ["Ocean",
    "072936", "103e4b", "e1f9ff",
    "45b9dd", "93a4ff", "ffc373", "4ed6b5"],

  ["Forest",
    "10291f", "1a3b2b", "e1f4e9",
    "65d49b", "a6c891", "e7bd70", "4ce88e"],

  ["Sunset",
    "30202b", "48303b", "fff0e6",
    "ff9471", "e77aad", "ffc878", "8ed0c4"],

  ["Paper",
    "f5f0e5", "fffdf6", "29261f",
    "856744", "a66b82", "c78d35", "50765a"],

  ["Candy Cane",
    "fff4f2", "ffffff", "421d23",
    "d63848", "e897a4", "c59a31", "228653"],

  ["Snowfall",
    "e9f3fa", "ffffff", "1a3548",
    "3984c6", "8f91d0", "d4a261", "348d83"],

  ["Evergreen",
    "081b14", "143426", "e7f4e8",
    "5cc487", "90c6a0", "edc579", "37da83"],

  ["Midnight Gold",
    "10131b", "1d222e", "f8f1db",
    "e7c26b", "aea3f0", "ffad58", "7ad1ac"],

  ["String Lights",
    "111c21", "1b2c34", "eff7fb",
    "ff7575", "ac8cff", "ffdf70", "56e39a"],

  ["Nord Light",
    "eceff4", "ffffff", "2e3440",
    "5e81ac", "b48ead", "d08770", "688555"],

  ["Gruvbox Light",
    "fbf1c7", "f2e5bc", "3c3836",
    "af3a03", "8f3f71", "b57614", "79740e"],

  ["Synthwave '84",
    "241b35", "34264e", "fff2ff",
    "fa65d9", "9d78ff", "ffbb66", "51f5cc"],

  ["Kanagawa",
    "1f1f28", "2a2a37", "dcd7ba",
    "7e9cd8", "957fb8", "ffa066", "98bb6c"],

  ["Everforest",
    "2b3339", "374145", "d3c6aa",
    "83c092", "d699b6", "dbbc7f", "a7c080"],

  ["Ayu Mirage",
    "1f2430", "292f3d", "e5eaf4",
    "73d0ff", "d4bfff", "ffcc66", "bae67e"],

  ["Solar Flare",
    "291b13", "41281c", "fff3d8",
    "ff8656", "e96d7d", "ffd064", "b6d87e"],

  ["OLED Pure Black",
    "000000", "101010", "ffffff",
    "409cff", "d36cff", "ffad21", "33d47c"],

  ["Matcha",
    "e9f0da", "f9fcf2", "263723",
    "628441", "a08a64", "c69b44", "467442"],

  ["Blueprint",
    "102741", "1b3d61", "e8f5ff",
    "5bb7ff", "9eb4ff", "f2c97d", "57d1cf"],

  ["Bubbly",
    "fff2fc", "ffffff", "422742",
    "e34aaa", "9161e4", "ef983b", "2eb99a"],

  ["Sunrise",
    "fff1de", "fffbf4", "472e22",
    "dc6651", "c775aa", "dbad37", "479e78"],

  ["Sakura",
    "fcecf2", "fff8fb", "472334",
    "ce5682", "b078c5", "db9b54", "6d9965"],

  ["Aurora",
    "0c1927", "152e3d", "e3fafb",
    "42dbbd", "a48aff", "58a8ff", "65ee91"],

  ["Cocoa",
    "281d1b", "402d29", "f8e9db",
    "d99e73", "d49bbc", "f0bb7c", "a4c887"],

  ["Gingerbread",
    "f7e4cf", "fff8ef", "4a2618",
    "a95628", "ae5269", "c48a2f", "398453"],

  ["Frosted",
    "e7f3f6", "f9fdff", "183743",
    "328d9c", "8070cb", "dc8243", "328b75"]
];

const themeDemo = $("#themes");
const themeDialog = $("#themeDialog");

let activeTheme = 0;

function themeValues(index) {
  if (index === 0 && systemLight.matches) {
    return [
      "System", "f2f2f7", "ffffff", "1c1c1e",
      "007aff", "af52de", "ff9500", "34c759"
    ];
  }

  return themes[index];
}

function makeThemeButton(index) {
  const values = themeValues(index);
  const button = element("button", "theme-item");

  button.type = "button";
  button.dataset.theme = index;
  button.setAttribute("aria-pressed", String(index === activeTheme));
  button.setAttribute("aria-label", `Apply ${values[0]} theme`);

  const palette = element("span", "palette");
  palette.setAttribute("aria-hidden", "true");
  palette.style.backgroundColor = `#${values[1]}`;

  [2, 4, 7].forEach(colorIndex => {
    const block = element("i");
    block.style.backgroundColor = `#${values[colorIndex]}`;
    palette.append(block);
  });

  button.append(palette, element("span", "", values[0]));

  button.addEventListener("click", () => {
    applyTheme(index);

    if (themeDialog.open) {
      themeDialog.close();
    }
  });

  return button;
}

function applyTheme(index) {
  activeTheme = index;

  const values = themeValues(index);

  const variables = [
    "--demo-bg",
    "--demo-surface",
    "--demo-ink",
    "--accent",
    "--accent2",
    "--accent3",
    "--accent4"
  ];

  variables.forEach((property, i) => {
    themeDemo.style.setProperty(property, `#${values[i + 1]}`);
  });

  $("#currentTheme").textContent = values[0];

  $$("[data-theme]").forEach(button => {
    button.setAttribute(
      "aria-pressed",
      String(Number(button.dataset.theme) === index)
    );
  });

  const activeExtra = $("#activeExtra");

  if (index >= 15) {
    const existing = $("button", activeExtra);

    if (!existing || Number(existing.dataset.theme) !== index) {
      activeExtra.replaceChildren(makeThemeButton(index));
    }
  } else {
    activeExtra.replaceChildren();
  }
}

themes.forEach((theme, index) => {
  const container = index < 15
    ? $("#themeGrid")
    : $("#moreThemeGrid");

  container.append(makeThemeButton(index));
});

$("#moreThemes").addEventListener("click", event => {
  openSheet(themeDialog, event.currentTarget);
});

applyTheme(0);

/* ---------------------------------------------------------
   Overview
   Values taken from the supplied screenshots only.
   --------------------------------------------------------- */

const statData = [
  {
    name: "CPU",
    value: "48%",
    percent: 48,
    color: "#329df5",
    subtitle: "User 24% · System 24% · Idle 52%",
    rows: [
      ["User", "24%"],
      ["System", "24%"],
      ["Idle", "52%"],
      ["Cores", "10"]
    ],
    note: "Detailed Overview snapshot from the macOS app."
  },
  {
    name: "Memory",
    value: "79%",
    percent: 79,
    color: "#cc65e7",
    subtitle: "Used memory · Detailed Overview",
    rows: [
      ["Used", "79%"]
    ],
    note: "The full app also breaks memory down into app, wired, " +
      "compressed, cached, free and swap."
  },
  {
    name: "Disk",
    value: "44%",
    percent: 44,
    color: "#f4a821",
    subtitle: "Disk usage · Detailed Overview",
    rows: [
      ["Used", "44%"]
    ],
    note: "The full app shows the statistics for every disk volume."
  },
  {
    name: "Battery",
    value: "64%",
    percent: 64,
    color: "#36c975",
    subtitle: "Charge · Detailed Overview",
    rows: [
      ["Battery charge", "64%"]
    ],
    note: "The full app also shows health, cycles, temperature, " +
      "adapter and power flow."
  }
];

const statTiles = $("#statTiles");
const statsDialog = $("#statsDialog");

let detailed = false;
let draggedTile = null;
let dragInProgress = false;

function setView(isDetailed) {
  detailed = isDetailed;

  statTiles.classList.toggle("detailed", detailed);

  $("#simple").setAttribute("aria-pressed", String(!detailed));
  $("#detailed").setAttribute("aria-pressed", String(detailed));
}

$("#simple").addEventListener("click", () => setView(false));
$("#detailed").addEventListener("click", () => setView(true));

function showStats(stat, trigger) {
  $("#statsTitle").textContent = stat.name;

  const content = $("#statsContent");
  content.replaceChildren();

  content.append(element("strong", "stat-value", stat.value));

  const list = element("dl", "data-list");

  stat.rows.forEach(([key, value]) => {
    const row = element("div");

    row.append(
      element("dt", "", key),
      element("dd", "", value)
    );

    list.append(row);
  });

  content.append(list, element("p", "fineprint", stat.note));

  openSheet(statsDialog, trigger);
}

function moveTile(tile, destination) {
  const tiles = [...statTiles.children];
  const oldIndex = tiles.indexOf(tile);

  if (destination < 0 ||
      destination >= tiles.length ||
      destination === oldIndex) {
    return;
  }

  const target = tiles[destination];

  if (destination > oldIndex) {
    target.after(tile);
  } else {
    target.before(tile);
  }

  $("#reorderStatus").textContent =
    `${tile.dataset.name} moved to position ${destination + 1}.`;

  tile.focus({ preventScroll: true });
}

statData.forEach(stat => {
  const button = element("button", "stat-tile");

  button.type = "button";
  button.dataset.name = stat.name;
  button.draggable = true;

  button.style.setProperty("--tile", stat.color);
  button.style.setProperty("--percent", `${stat.percent}%`);

  button.setAttribute(
    "aria-label",
    `${stat.name}, ${stat.value}. Open more stats. ` +
    "Use arrow keys to rearrange."
  );

  const title = element("span", "stat-title");
  const grip = element("span", "", "⠿");

  grip.setAttribute("aria-hidden", "true");
  title.append(element("span", "", stat.name), grip);

  const meter = element("span", "stat-meter");
  meter.setAttribute("aria-hidden", "true");
  meter.append(element("i"));

  button.append(
    title,
    element("strong", "stat-value", stat.value),
    meter,
    element("span", "stat-detail", stat.subtitle)
  );

  button.addEventListener("click", () => {
    if (!dragInProgress) showStats(stat, button);
  });

  button.addEventListener("keydown", event => {
    const tiles = [...statTiles.children];
    const index = tiles.indexOf(button);

    const columns = getComputedStyle(statTiles)
      .gridTemplateColumns.trim().split(/\s+/).length;

    const changes = {
      ArrowLeft: -1,
      ArrowRight: 1,
      ArrowUp: -columns,
      ArrowDown: columns
    };

    if (!(event.key in changes)) return;

    event.preventDefault();

    moveTile(button, index + changes[event.key]);
  });

  button.addEventListener("dragstart", event => {
    draggedTile = button;
    dragInProgress = true;

    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", stat.name);

    button.classList.add("dragging");
  });

  button.addEventListener("dragover", event => {
    if (!draggedTile) return;

    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
  });

  button.addEventListener("drop", event => {
    if (!draggedTile) return;

    event.preventDefault();

    const index = [...statTiles.children].indexOf(button);
    moveTile(draggedTile, index);
  });

  button.addEventListener("dragend", () => {
    draggedTile = null;
    button.classList.remove("dragging");

    setTimeout(() => {
      dragInProgress = false;
    }, 0);
  });

  statTiles.append(button);
});

/* ---------------------------------------------------------
   All 35 bundled plugins
   --------------------------------------------------------- */

const plugins = [
  "ask-my-mac",
  "backup-age",
  "battery-health",
  "battery-plus",
  "charging",
  "brew-outdated",
  "cpu-arch",
  "crypto-price",
  "daylight",
  "disk-free",
  "docker-ps",
  "fan-speed",
  "firewall-state",
  "github-ci",
  "github-notifications",
  "gpu-load",
  "hackernews",
  "iostat-disk",
  "json-api",
  "macos-version",
  "memory-pressure",
  "moon-phase",
  "network-interfaces",
  "pihole-stats",
  "port-check",
  "public-ip",
  "rss-unread",
  "sip-status",
  "stocks-watch",
  "swap-used",
  "tailscale-status",
  "thermal",
  "tls-expiry",
  "topframe-detect",
  "uptime-load"
];

plugins.forEach(name => {
  const code = element("code");
  code.append(element("strong", "", name));
  $("#pluginNames").append(code);
});

/* ---------------------------------------------------------
   Simulated plugin store
   --------------------------------------------------------- */

const samples = [
  {
    id: "hackernews",
    name: "Hacker News",
    icon: "news",
    description:
      "The top Hacker News story's score in the menu bar, " +
      "with the top five stories, points and comments " +
      "in the dropdown."
  },
  {
    id: "battery-health",
    name: "Battery Health",
    icon: "batt",
    description: "Battery health information."
  },
  {
    id: "brew-outdated",
    name: "Brew Outdated",
    icon: "box",
    description: "Outdated Homebrew packages."
  },
  {
    id: "disk-free",
    name: "Disk Free",
    icon: "disk",
    description: "Available disk space."
  },
  {
    id: "moon-phase",
    name: "Moon Phase",
    icon: "moon",
    description: "The current phase of the moon."
  },
  {
    id: "github-notifications",
    name: "GitHub Notifications",
    icon: "bell",
    description: "GitHub notifications."
  },
  {
    id: "thermal",
    name: "Thermal",
    icon: "temp",
    description: "Thermal information."
  },
  {
    id: "backup-age",
    name: "Backup Age",
    icon: "archive",
    description: "Time since the last backup."
  }
];

const installed = new Set();
const storeGrid = $("#storeGrid");
const pluginDialog = $("#pluginDialog");

let selectedPlugin = null;
let selectedButton = null;

function badges() {
  const group = element("span", "badges");

  group.append(
    element("span", "verified", "✓ Verified"),
    element("span", "memory-badge", "+0 MB RAM")
  );

  return group;
}

// The same line icons the app's plugin store draws (ui/app.js ICON), never emoji.
const PLUGIN_ICONS = {
  news: '<path d="M7.1 4.5h9.8c3.28 0 3.6 .32 3.6 3.6v7.8c0 3.28 -.32 3.6 -3.6 3.6h-9.8c-3.28 0 -3.6 -.32 -3.6 -3.6v-7.8c0 -3.28 .32 -3.6 3.6 -3.6z"/><path d="M7 9h10M7 12.5h10M7 16h6"/>',
  batt: '<path d="M7.18 7h7.64c4.26 0 4.68 .42 4.68 4.68v.64c0 4.26 -.42 4.68 -4.68 4.68h-7.64c-4.26 0 -4.68 -.42 -4.68 -4.68v-.64c0 -4.26 .42 -4.68 4.68 -4.68z"/><path d="M22 10.4v3.2M6 10.5v3"/>',
  box: '<path d="M3.5 7.5 12 3l8.5 4.5v9L12 21l-8.5-4.5z"/><path d="M3.5 7.5 12 12l8.5-4.5M12 12v9"/>',
  disk: '<path d="M8.76 4.5h6.48c5.24 0 5.76 .52 5.76 5.76v3.48c0 5.24 -.52 5.76 -5.76 5.76h-6.48c-5.24 0 -5.76 -.52 -5.76 -5.76v-3.48c0 -5.24 .52 -5.76 5.76 -5.76z"/><path d="M3 14h18"/><circle cx="17.2" cy="16.9" r=".8"/>',
  moon: '<path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a6.8 6.8 0 0 0 10.5 10.5z"/>',
  bell: '<path d="M6 16.5V11a6 6 0 1 1 12 0v5.5l1.6 2H4.4z"/><path d="M10 21a2.2 2.2 0 0 0 4 0"/>',
  temp: '<path d="M10 14.4V5.2a2 2 0 0 1 4 0v9.2a4 4 0 1 1-4 0z"/>',
  archive: '<path d="M5.5 4h13c2.27 0 2.5 .22 2.5 2.5c0 2.27 -.22 2.5 -2.5 2.5h-13c-2.27 0 -2.5 -.22 -2.5 -2.5c0 -2.27 .22 -2.5 2.5 -2.5z"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9M10 13h4"/>'
};

function pluginIcon(plugin) {
  const icon = element("span", "plugin-icon");
  icon.innerHTML = `<svg viewBox="0 0 24 24" width="28" height="28" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">${PLUGIN_ICONS[plugin.icon] || ""}</svg>`;
  icon.setAttribute("aria-hidden", "true");
  return icon;
}

function renderStore(search = "") {
  const query = search.trim().toLowerCase();

  storeGrid.replaceChildren();

  const matches = samples.filter(plugin => {
    const searchable =
      `${plugin.id} ${plugin.name} ${plugin.description}`;

    return searchable.toLowerCase().includes(query);
  });

  matches.forEach(plugin => {
    const button = element("button", "store-item");
    button.type = "button";
    button.dataset.plugin = plugin.id;

    const state = element(
      "span",
      "store-state",
      installed.has(plugin.id) ? "Installed ✓" : "View details →"
    );

    button.append(
      pluginIcon(plugin),
      element("strong", "", plugin.name),
      badges(),
      state
    );

    button.addEventListener("click", () => {
      selectedPlugin = plugin;
      selectedButton = button;

      $("#pluginTitle").textContent = plugin.name;

      const content = $("#pluginContent");

      const id = element("p");
      id.append(element("code", "", plugin.id));

      content.replaceChildren(
        pluginIcon(plugin),
        badges(),
        id,
        element("p", "", plugin.description),
        element(
          "p",
          "fineprint",
          "A plugin runs as its own small child process, " +
          "so it adds nothing to Top Frame's own memory " +
          "(each run's child process peaks between 3 and " +
          "297 MB on its own)."
        ),
        element(
          "p",
          "fineprint",
          "Interactive preview only. No real plugin will run."
        )
      );

      $("#installStatus").textContent = "";
      $("#removeConfirm").hidden = true;

      updatePluginState();
      openSheet(pluginDialog, button);
    });

    storeGrid.append(button);
  });

  $("#storeStatus").textContent = matches.length
    ? `${matches.length} sample plugins shown.`
    : "No matching sample plugins.";
}

function updatePluginState() {
  if (!selectedPlugin) return;

  const isInstalled = installed.has(selectedPlugin.id);

  $("#pluginAction").textContent =
    isInstalled ? "Remove" : "Install";

  $("#pluginAction").classList.toggle("danger", isInstalled);
  $("#pluginAction").classList.toggle("primary", !isInstalled);
  $("#pluginReinstall").hidden = !isInstalled;

  if (selectedButton?.isConnected) {
    $(".store-state", selectedButton).textContent =
      isInstalled ? "Installed ✓" : "View details →";
  }
}

$("#pluginAction").addEventListener("click", () => {
  if (!selectedPlugin) return;

  if (installed.has(selectedPlugin.id)) {
    $("#removeConfirm").hidden = false;
    $("#cancelRemove").focus();
    return;
  }

  installed.add(selectedPlugin.id);

  $("#installStatus").textContent =
    `${selectedPlugin.name} installed in the demo.`;

  updatePluginState();
});

$("#pluginReinstall").addEventListener("click", () => {
  $("#removeConfirm").hidden = true;

  $("#installStatus").textContent =
    `${selectedPlugin.name} reinstalled in the demo.`;
});

$("#confirmRemove").addEventListener("click", () => {
  if (!selectedPlugin) return;

  installed.delete(selectedPlugin.id);

  $("#removeConfirm").hidden = true;
  $("#installStatus").textContent =
    `${selectedPlugin.name} removed from the demo.`;

  updatePluginState();
  $("#pluginAction").focus();
});

$("#cancelRemove").addEventListener("click", () => {
  $("#removeConfirm").hidden = true;
  $("#pluginAction").focus();
});

$("#pluginSearch").addEventListener("input", event => {
  renderStore(event.target.value);
});

renderStore();

/* ---------------------------------------------------------
   Festive effects

   No effects enabled on initial load.
   Snow uses transform and opacity animation only.
   --------------------------------------------------------- */

const snowLayer = $("#snowLayer");
const lightLayer = $("#lightLayer");
const snowToggle = $("#snowToggle");
const lightsToggle = $("#lightsToggle");
const festiveButton = $("#festiveButton");

function buildSnow() {
  if (snowLayer.childElementCount) return;

  const fragment = document.createDocumentFragment();

  for (let i = 0; i < 36; i++) {
    const flake = element("span", "flake");

    flake.style.left = `${Math.random() * 100}%`;

    flake.style.setProperty(
      "--size", `${2 + Math.random() * 4}px`
    );

    flake.style.setProperty(
      "--duration", `${9 + Math.random() * 13}s`
    );

    flake.style.setProperty(
      "--delay", `${-Math.random() * 20}s`
    );

    flake.style.setProperty(
      "--drift", `${Math.random() * 130 - 65}px`
    );

    fragment.append(flake);
  }

  snowLayer.append(fragment);
}

function buildLights() {
  if (lightLayer.childElementCount) return;

  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  const path = document.createElementNS(ns, "path");

  svg.setAttribute("viewBox", "0 0 1000 50");
  svg.setAttribute("preserveAspectRatio", "none");

  path.setAttribute("d", "M0 2 Q500 46 1000 2");
  path.setAttribute("stroke", "#397a51");
  path.setAttribute("stroke-width", "2");
  path.setAttribute("fill", "none");

  svg.append(path);
  lightLayer.append(svg);

  const colors = [
    "#ff6865",
    "#f6d15c",
    "#57d992",
    "#62adff",
    "#ff8bbf"
  ];

  const count = 24;

  for (let i = 0; i < count; i++) {
    const bulb = element("span", "bulb");
    const t = (i + .5) / count;
    const y = 2 + 88 * t * (1 - t);

    bulb.style.left = `calc(${t * 100}% - 4px)`;
    bulb.style.top = `${y + 3}px`;

    bulb.style.setProperty(
      "--bulb", colors[i % colors.length]
    );

    bulb.style.setProperty(
      "--delay", `${-(i % 7) * .4}s`
    );

    lightLayer.append(bulb);
  }
}

function updateFestive() {
  const reduced = reduceMotion.matches;

  $("#snowControl").hidden = reduced;
  snowToggle.disabled = reduced;

  if (reduced) {
    snowToggle.checked = false;
  }

  const snow = snowToggle.checked && !reduced;
  const lights = lightsToggle.checked;

  if (snow) buildSnow();
  if (lights) buildLights();

  snowLayer.hidden = !snow;
  lightLayer.hidden = !lights;

  const fullyActive = lights && (snow || reduced);

  festiveButton.setAttribute(
    "aria-pressed",
    String(fullyActive)
  );

  festiveButton.textContent = fullyActive
    ? "✦ Turn Festive mode off"
    : "✦ Festive mode";

  let message;

  if (reduced) {
    message = lights
      ? "Christmas lights are on and static. " +
        "Snow is unavailable with Reduce Motion."
      : "Reduce Motion is enabled. Snow is hidden " +
        "and lights will remain static.";
  } else if (snow && lights) {
    message = "Festive mode is on. Merry Christmas!";
  } else if (snow) {
    message = "Snow is on.";
  } else if (lights) {
    message = "Christmas lights are on.";
  } else {
    message = "Festive effects are off.";
  }

  $("#festiveStatus").textContent = message;
}

snowToggle.addEventListener("change", updateFestive);
lightsToggle.addEventListener("change", updateFestive);
reduceMotion.addEventListener("change", updateFestive);

festiveButton.addEventListener("click", () => {
  const active =
    lightsToggle.checked &&
    (snowToggle.checked || reduceMotion.matches);

  lightsToggle.checked = !active;
  snowToggle.checked = !active && !reduceMotion.matches;

  updateFestive();
});

updateFestive();

/* ---------------------------------------------------------
   Download placeholder

   Once href is replaced with a real URL, this handler
   allows the browser to navigate normally.
   --------------------------------------------------------- */

$("#releaseDownload").addEventListener("click", event => {
  if (event.currentTarget.getAttribute("href") !== "#download") {
    return;
  }

  event.preventDefault();

  $("#downloadStatus").textContent =
    "Top Frame 5.0.0 is coming Christmas Eve. " +
    "The download link hasn't been published here yet.";
});
