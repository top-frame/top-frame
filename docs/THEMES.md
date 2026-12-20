# Themes

Top Frame ships 40 built-in themes. **Settings › Appearance** shows fifteen in its theme grid; the other twenty-five are behind its **More themes** button. Every one can also be picked from the command palette with ⌘K and `Theme: …`. Every theme recolours the dashboard and the settings window — cards, rings, graphs, chips and the accent — and each is a plain set of CSS custom properties, so a theme can also be exported, edited and re-applied as JSON (see *Custom themes* below).

Three themes — **System**, **Graphite** and **High Contrast** — have no palette of their own: they follow the Mac (or the forced Light/Dark choice) and use the app's default variables. The other 37 are light or dark by design.

## Christmas themes

These are written out in full below. They are ordinary themes — the same variables as every other — so nothing else has to know about them. The first four arrived in 0.17.0; **String Lights** (0.17.1) is the one that also draws the bulbs across the top of the window. Two switches in Settings › Appearance add motion on top of any theme: the **Christmas lights** (a string of twinkling bulbs across the top of the window) and **Snow** (flakes drifting down the window, transform and opacity only). Both are off by default and respect Reduce Motion.

### Candy Cane

*Light · `candy-cane`*

A light red-and-white theme. The panel is white over a blush `--bg`, the bar a soft pink, and the accent a peppermint red. Greens and berries show up in the module colours (a pine `--green`, a berry `--pink` and `--red`).

| Variable | Value |
| --- | --- |
| `--bg` | `#fff1f2` |
| `--panel` | `#ffffff` |
| `--bar` | `#ffe4e6` |
| `--fg` | `#3b0a12` |
| `--accent` | `#d81e3f` |
| `--ok` | `#15803d` |
| `--warn` | `#b45309` |
| `--bad` | `#b91c1c` |
| `--blue` | `#2563eb` |
| `--cyan` | `#0891b2` |
| `--teal` | `#0d9488` |
| `--pink` | `#db2777` |
| `--purple` | `#7e22ce` |
| `--orange` | `#ea580c` |

The full block, as it appears in `ui/themes.css`:

```css
html[data-theme="candy-cane"] { color-scheme: light;
  --bg: #fff1f2; --panel: #ffffff; --bar: #ffe4e6; --fg: #3b0a12; --fg2: rgba(59, 10, 18, 0.68);
  --fg3: rgba(59, 10, 18, 0.36); --tint: rgba(255, 241, 242, 0.62);
  --glass: linear-gradient(160deg, rgba(255, 255, 255, 0.78), rgba(255, 255, 255, 0.52));
  --glass-solid: rgba(255, 255, 255, 0.7);
  --lens: linear-gradient(180deg, rgba(255, 255, 255, 0.98), rgba(255, 255, 255, 0.82));
  --well: rgba(59, 10, 18, 0.07); --edge: rgba(59, 10, 18, 0.09); --track: rgba(59, 10, 18, 0.16);
  --sheen: rgba(255, 255, 255, 0.34); --spec: rgba(255, 255, 255, 0.5);
  --rim: inset 0 1px 0 rgba(255, 255, 255, .9), inset 0 0 0 .5px rgba(255, 255, 255, .6), inset 0 -1px 0 rgba(0, 0, 0, .05);
  --lift: 0 1px 1px rgba(0, 0, 0, .04), 0 10px 28px rgba(59, 10, 18, 0.1); --accent: #d81e3f; --ok: #15803d;
  --warn: #b45309; --bad: #b91c1c; --blue: #2563eb; --cyan: #0891b2; --teal: #0d9488; --mint: #16a34a;
  --green: #15803d; --yellow: #ca8a04; --orange: #ea580c; --red: #dc2626; --pink: #db2777; --purple: #7e22ce;
  --indigo: #4338ca; --gray: #78716c; --s4: rgba(59, 10, 18, 0.3);
}
```

### Snowfall

*Light · `snowfall`*

A light icy theme. A cool blue `--bg` sits under a white panel, the bar is a pale frost blue, and the accent is a deep winter blue. The greens read as pine; blues and violets are the coldest in the set.

| Variable | Value |
| --- | --- |
| `--bg` | `#f3f7fd` |
| `--panel` | `#ffffff` |
| `--bar` | `#e6effc` |
| `--fg` | `#16233a` |
| `--accent` | `#2f6fed` |
| `--ok` | `#15803d` |
| `--warn` | `#b45309` |
| `--bad` | `#b91c1c` |
| `--blue` | `#2f6fed` |
| `--cyan` | `#0e7490` |
| `--teal` | `#0d9488` |
| `--pink` | `#db2777` |
| `--purple` | `#7c3aed` |
| `--orange` | `#ea580c` |

The full block, as it appears in `ui/themes.css`:

```css
html[data-theme="snowfall"] { color-scheme: light;
  --bg: #f3f7fd; --panel: #ffffff; --bar: #e6effc; --fg: #16233a; --fg2: rgba(22, 35, 58, 0.68);
  --fg3: rgba(22, 35, 58, 0.36); --tint: rgba(243, 247, 253, 0.62);
  --glass: linear-gradient(160deg, rgba(255, 255, 255, 0.78), rgba(255, 255, 255, 0.52));
  --glass-solid: rgba(255, 255, 255, 0.7);
  --lens: linear-gradient(180deg, rgba(255, 255, 255, 0.98), rgba(255, 255, 255, 0.82));
  --well: rgba(22, 35, 58, 0.07); --edge: rgba(22, 35, 58, 0.09); --track: rgba(22, 35, 58, 0.16);
  --sheen: rgba(255, 255, 255, 0.34); --spec: rgba(255, 255, 255, 0.5);
  --rim: inset 0 1px 0 rgba(255, 255, 255, .9), inset 0 0 0 .5px rgba(255, 255, 255, .6), inset 0 -1px 0 rgba(0, 0, 0, .05);
  --lift: 0 1px 1px rgba(0, 0, 0, .04), 0 10px 28px rgba(22, 35, 58, 0.1); --accent: #2f6fed; --ok: #15803d;
  --warn: #b45309; --bad: #b91c1c; --blue: #2f6fed; --cyan: #0e7490; --teal: #0d9488; --mint: #16a34a;
  --green: #15803d; --yellow: #ca8a04; --orange: #ea580c; --red: #dc2626; --pink: #db2777; --purple: #7c3aed;
  --indigo: #4338ca; --gray: #64748b; --s4: rgba(22, 35, 58, 0.3);
}
```

### Evergreen

*Dark · `evergreen`*

A dark pine theme. A near-black green `--bg` and a deeper panel, with warm gold as the accent and cream text. It uses the bright light-on-dark module colours (mint, teal, sky).

| Variable | Value |
| --- | --- |
| `--bg` | `#07130d` |
| `--panel` | `#0b1d14` |
| `--bar` | `#122c1e` |
| `--fg` | `#e9f5ec` |
| `--accent` | `#d4af37` |
| `--ok` | `#4ade80` |
| `--warn` | `#fbbf24` |
| `--bad` | `#f87171` |
| `--blue` | `#60a5fa` |
| `--cyan` | `#67e8f9` |
| `--teal` | `#2dd4bf` |
| `--pink` | `#f9a8d4` |
| `--purple` | `#c4b5fd` |
| `--orange` | `#fb923c` |

The full block, as it appears in `ui/themes.css`:

```css
html[data-theme="evergreen"] { color-scheme: dark;
  --bg: #07130d; --panel: #0b1d14; --bar: #122c1e; --fg: #e9f5ec; --fg2: rgba(233, 245, 236, 0.68);
  --fg3: rgba(233, 245, 236, 0.36); --tint: rgba(11, 29, 20, 0.6);
  --glass: linear-gradient(160deg, rgba(255, 255, 255, 0.1), rgba(255, 255, 255, 0.05));
  --glass-solid: rgba(255, 255, 255, 0.09);
  --lens: linear-gradient(180deg, rgba(255, 255, 255, 0.26), rgba(255, 255, 255, 0.16));
  --well: rgba(255, 255, 255, 0.07); --edge: rgba(255, 255, 255, 0.1); --track: rgba(233, 245, 236, 0.16);
  --sheen: rgba(255, 255, 255, 0.07); --spec: rgba(255, 255, 255, 0.08);
  --rim: inset 0 1px 0 rgba(255, 255, 255, .14), inset 0 0 0 .5px rgba(255, 255, 255, .08), inset 0 -1px 0 rgba(0, 0, 0, .3);
  --lift: 0 1px 1px rgba(0, 0, 0, .25), 0 12px 30px rgba(0, 0, 0, .32); --accent: #d4af37; --ok: #4ade80;
  --warn: #fbbf24; --bad: #f87171; --blue: #60a5fa; --cyan: #67e8f9; --teal: #2dd4bf; --mint: #6ee7b7;
  --green: #34d399; --yellow: #fcd34d; --orange: #fb923c; --red: #f87171; --pink: #f9a8d4; --purple: #c4b5fd;
  --indigo: #93c5fd; --gray: #6b8f7a; --s4: rgba(233, 245, 236, 0.3);
}
```

### Midnight Gold

*Dark · `midnight-gold`*

A near-black theme with gold. The `--bg` is almost pure black and the panel is a hair lighter, the accent is a warm gold, and the text is cream rather than white. A red secondary (`--red` / `--pink`) sits against the gold.

| Variable | Value |
| --- | --- |
| `--bg` | `#08080f` |
| `--panel` | `#10101a` |
| `--bar` | `#1a1a28` |
| `--fg` | `#f7f1e1` |
| `--accent` | `#e6b450` |
| `--ok` | `#4ade80` |
| `--warn` | `#fbbf24` |
| `--bad` | `#fb7185` |
| `--blue` | `#60a5fa` |
| `--cyan` | `#67e8f9` |
| `--teal` | `#2dd4bf` |
| `--pink` | `#fb7185` |
| `--purple` | `#a78bfa` |
| `--orange` | `#f59e0b` |

The full block, as it appears in `ui/themes.css`:

```css
html[data-theme="midnight-gold"] { color-scheme: dark;
  --bg: #08080f; --panel: #10101a; --bar: #1a1a28; --fg: #f7f1e1; --fg2: rgba(247, 241, 225, 0.68);
  --fg3: rgba(247, 241, 225, 0.36); --tint: rgba(16, 16, 26, 0.6);
  --glass: linear-gradient(160deg, rgba(255, 255, 255, 0.1), rgba(255, 255, 255, 0.05));
  --glass-solid: rgba(255, 255, 255, 0.09);
  --lens: linear-gradient(180deg, rgba(255, 255, 255, 0.26), rgba(255, 255, 255, 0.16));
  --well: rgba(255, 255, 255, 0.07); --edge: rgba(255, 255, 255, 0.1); --track: rgba(247, 241, 225, 0.16);
  --sheen: rgba(255, 255, 255, 0.07); --spec: rgba(255, 255, 255, 0.08);
  --rim: inset 0 1px 0 rgba(255, 255, 255, .14), inset 0 0 0 .5px rgba(255, 255, 255, .08), inset 0 -1px 0 rgba(0, 0, 0, .3);
  --lift: 0 1px 1px rgba(0, 0, 0, .25), 0 12px 30px rgba(0, 0, 0, .32); --accent: #e6b450; --ok: #4ade80;
  --warn: #fbbf24; --bad: #fb7185; --blue: #60a5fa; --cyan: #67e8f9; --teal: #2dd4bf; --mint: #6ee7b7;
  --green: #22c55e; --yellow: #facc15; --orange: #f59e0b; --red: #f43f5e; --pink: #fb7185; --purple: #a78bfa;
  --indigo: #818cf8; --gray: #6b7280; --s4: rgba(247, 241, 225, 0.3);
}
```

### String Lights

*Dark · `string-lights`*

Midnight green with a string of lights. A near-black green `--bg` and a deeper panel, a red accent, and gold and cyan secondaries. Unlike the others it also draws: the **Christmas lights** switch (Settings › Appearance, or the *Christmas lights* command) hangs a string of twinkling bulbs across the top of the window, on top of any theme.

| Variable | Value |
| --- | --- |
| `--bg` | `#04100a` |
| `--panel` | `#07180f` |
| `--bar` | `#0e2718` |
| `--fg` | `#eef8f1` |
| `--accent` | `#e5484d` |
| `--ok` | `#4ade80` |
| `--warn` | `#fbbf24` |
| `--bad` | `#f87171` |
| `--blue` | `#60a5fa` |
| `--cyan` | `#67e8f9` |
| `--teal` | `#2dd4bf` |
| `--pink` | `#f9a8d4` |
| `--purple` | `#c4b5fd` |
| `--orange` | `#fb923c` |

The full block, as it appears in `ui/themes.css`:

```css
html[data-theme="string-lights"] { color-scheme: dark;
  --bg: #04100a; --panel: #07180f; --bar: #0e2718; --fg: #eef8f1; --fg2: rgba(238, 248, 241, 0.68);
  --fg3: rgba(238, 248, 241, 0.36); --tint: rgba(7, 24, 15, 0.58);
  --glass: linear-gradient(160deg, rgba(255, 255, 255, 0.1), rgba(255, 255, 255, 0.05));
  --glass-solid: rgba(255, 255, 255, 0.09);
  --lens: linear-gradient(180deg, rgba(255, 255, 255, 0.26), rgba(255, 255, 255, 0.16));
  --well: rgba(255, 255, 255, 0.07); --edge: rgba(255, 255, 255, 0.1); --track: rgba(238, 248, 241, 0.16);
  --sheen: rgba(255, 255, 255, 0.07); --spec: rgba(255, 255, 255, 0.08);
  --rim: inset 0 1px 0 rgba(255, 255, 255, .14), inset 0 0 0 .5px rgba(255, 255, 255, .08), inset 0 -1px 0 rgba(0, 0, 0, .3);
  --lift: 0 1px 1px rgba(0, 0, 0, .25), 0 12px 30px rgba(0, 0, 0, .32); --accent: #e5484d; --ok: #4ade80;
  --warn: #fbbf24; --bad: #f87171; --blue: #60a5fa; --cyan: #67e8f9; --teal: #2dd4bf; --mint: #6ee7b7;
  --green: #34d399; --yellow: #fcd34d; --orange: #fb923c; --red: #f87171; --pink: #f9a8d4; --purple: #c4b5fd;
  --indigo: #93c5fd; --gray: #6b8f7a; --s4: rgba(238, 248, 241, 0.3);
}
```

## All themes

| Theme | Scheme | id | Background | Panel | Accent | Text |
| --- | --- | --- | --- | --- | --- | --- |
| System | follow the Mac | `system` | — | — | — | — |
| Graphite | follow the Mac | `graphite` | — | — | — | — |
| High Contrast | follow the Mac | `contrast` | — | — | — | — |
| Midnight | dark | `midnight` | `#0b1020` | `#0f162b` | `#5b8cff` | `#e6ecff` |
| Nord | dark | `nord` | `#2e3440` | `#323946` | `#88c0d0` | `#eceff4` |
| Dracula | dark | `dracula` | `#21222c` | `#282a36` | `#bd93f9` | `#f8f8f2` |
| Solarized Light | light | `solarized-light` | `#eee8d5` | `#fdf6e3` | `#268bd2` | `#073642` |
| Solarized Dark | dark | `solarized-dark` | `#002b36` | `#032f3b` | `#268bd2` | `#eee8d5` |
| Catppuccin Latte | light | `latte` | `#e6e9ef` | `#eff1f5` | `#8839ef` | `#4c4f69` |
| Catppuccin Mocha | dark | `mocha` | `#181825` | `#1e1e2e` | `#cba6f7` | `#cdd6f4` |
| Tokyo Night | dark | `tokyo-night` | `#16161e` | `#1a1b26` | `#7aa2f7` | `#c0caf5` |
| Gruvbox | dark | `gruvbox` | `#1d2021` | `#282828` | `#fe8019` | `#ebdbb2` |
| Rosé Pine | dark | `rose-pine` | `#191724` | `#1f1d2e` | `#ebbcba` | `#e0def4` |
| Monokai | dark | `monokai` | `#1e1f1c` | `#272822` | `#a6e22e` | `#f8f8f2` |
| Ocean | dark | `ocean` | `#061a24` | `#08222f` | `#22d3ee` | `#dff6ff` |
| Forest | dark | `forest` | `#0f1a14` | `#13211a` | `#4ade80` | `#e3f2e8` |
| Sunset | light | `sunset` | `#fbe9df` | `#fff4ee` | `#f2643d` | `#3b2225` |
| Paper | light | `paper` | `#f4f4f0` | `#fbfbf8` | `#0969da` | `#1f2328` |
| Candy Cane | light | `candy-cane` | `#fff1f2` | `#ffffff` | `#d81e3f` | `#3b0a12` |
| Snowfall | light | `snowfall` | `#f3f7fd` | `#ffffff` | `#2f6fed` | `#16233a` |
| Evergreen | dark | `evergreen` | `#07130d` | `#0b1d14` | `#d4af37` | `#e9f5ec` |
| Midnight Gold | dark | `midnight-gold` | `#08080f` | `#10101a` | `#e6b450` | `#f7f1e1` |
| String Lights | dark | `string-lights` | `#04100a` | `#07180f` | `#e5484d` | `#eef8f1` |
| Nord Light | light | `nord-light` | `#e5e9f0` | `#eceff4` | `#5e81ac` | `#2e3440` |
| Gruvbox Light | light | `gruvbox-light` | `#f2e5bc` | `#fbf1c7` | `#af3a03` | `#3c3836` |
| Synthwave ’84 | dark | `synthwave-84` | `#241b2f` | `#2b2138` | `#ff7edb` | `#f8f4ff` |
| Kanagawa | dark | `kanagawa` | `#1f1f28` | `#2a2a37` | `#7e9cd8` | `#dcd7ba` |
| Everforest | dark | `everforest` | `#2d353b` | `#343f44` | `#a7c080` | `#d3c6aa` |
| Ayu Mirage | dark | `ayu-mirage` | `#1f2430` | `#242936` | `#ffcc66` | `#cbccc6` |
| Solar Flare | dark | `solar-flare` | `#18262f` | `#20343f` | `#f5a623` | `#f4f7f8` |
| OLED Pure Black | dark | `oled-pure-black` | `#000000` | `#050505` | `#0a84ff` | `#f5f5f7` |
| Matcha | light | `matcha` | `#e8f0df` | `#f3f7eb` | `#4f8a5b` | `#253b2c` |
| Blueprint | dark | `blueprint` | `#102a43` | `#173b5e` | `#53b1fd` | `#f0f7ff` |
| Bubbly | light | `bubbly` | `#fdf1fb` | `#ffffff` | `#ff4fb3` | `#3d1747` |
| Sunrise | light | `sunrise` | `#fff2e3` | `#fffaf2` | `#ff7a1a` | `#40210d` |
| Sakura | light | `sakura` | `#fff4f8` | `#ffffff` | `#e8618c` | `#3a1f2e` |
| Aurora | dark | `aurora` | `#050c19` | `#0a1526` | `#2ee8b5` | `#e4f5ff` |
| Cocoa | dark | `cocoa` | `#1b130f` | `#241a14` | `#f2a65a` | `#f6ecdf` |
| Gingerbread | light | `gingerbread` | `#fdf3e7` | `#fffaf3` | `#c0562b` | `#3e2416` |
| Frosted | light | `frosted` | `#eef6fd` | `#ffffff` | `#2e86c8` | `#16324a` |

## Custom themes

Settings › Appearance › **Custom theme** takes a JSON object of the same variables and applies it on top of whichever theme is selected. **Export colours** fills the box with the current values, so you can tweak one and keep the rest. Keys must match `--name` (letters, digits and dashes) and values must be plain CSS colour or gradient strings.

A theme is just this variable set, so a new theme is a new block in `ui/themes.css` plus an entry in the `THEMES` array in `ui/app.js` (its `c` array is the six preview colours: panel, bar, accent and three modules).

