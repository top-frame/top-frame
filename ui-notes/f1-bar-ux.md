# UI notes — bar & popover features (F10–F14)

The backend for all five features is done in `src-tauri` (settings, logic, RPC) and the tray faces
that can be drawn in Rust were drawn there. This file lists the exact `ui/app.js` edits that put
the rest on screen. No build step: edit and reload.

Backend tests: `cd src-tauri && cargo test` → **275 passed, 0 failed, 11 ignored**. New crate: none
(the `NSPasteboard` feature of the already-used `objc2-app-kit` was switched on).

---

## Feature summary — what landed in Rust, what needs the page

| # | Feature | Rust | Page |
|---|---------|------|------|
| F10 | Clipboard history | poller, private store, RPC | list + pin/copy/clear rows, settings |
| F11 | Scratchpad | `scratchpad.txt` read/save, RPC | a textarea in a popover pane |
| F12 | Countdowns | `countdown` module (`DUE` face + `12d`/`today`), strict date parsing, `countdown_list` RPC | add the module, settings editor, bar-item popover |
| F13 | Icon designer | **fully in Rust**: a per-module SF Symbol or emoji replaces the drawn face; unknown symbols fall back to a square | one text input per module |
| F14 | Overflow tray | settings + priority reorder of created items | the fit signal + chevron popover are page work (see F14) |

The `countdown` module is a normal menu bar module: it is **not** in `ui/app.js`'s `MODS` yet, so
it will not appear in the Menu bar settings list until Edit 1 below. Its Rust face is live.

---

## Settings keys (top level of `S`, seen by `settings_get`/`settings_set`)

| key | type | default | meaning |
|-----|------|---------|---------|
| `clipboard_enabled` | bool | `false` | Record what you copy. Off by default. |
| `clipboard_clear_on_quit` | bool | `true` | Forget the whole history when Top Frame quits. |
| `clipboard_remember_n` | number | `100` | Recent entries kept (1–1000). Pinned entries are kept beyond this. |
| `countdowns` | array | `[]` | `[{ "label": "Trip", "date": "2027-03-01" }]`, up to 20. `date` must be `YYYY-MM-DD` and a real day (leap years checked). A bad date or a blank label is dropped on save. |
| `bar_icons` | object | `{}` | Module id → icon. An SF Symbol name (`bolt.fill`) or one emoji (`🔥`). Only real modules, only non-empty: a symbol name is capped at 16 characters, a drawn glyph must be a single character. |
| `bar_overflow` | bool | `false` | Reorder created items so the highest-priority modules sit rightmost (see F14). |
| `bar_priority` | array | `[]` | Module ids, highest priority first, deduped, unknown dropped. |

All seven are plain settings, so the existing `save()` / `settings_set` path already stores them.

---

## RPC (all in `src-tauri/src/app.rs`)

Clipboard (F10) — entries are newest first, index `0` is the newest:

- `clipboard_list` → `[{ text, at, pinned }, …]` (`at` = unix seconds)
- `clipboard_search` `{ q }` → the same shape, only entries whose text contains `q` (case-insensitive)
- `clipboard_copy` `{ index }` → the new list; puts that entry back on the clipboard and moves it to the top
- `clipboard_pin` `{ index, pinned }` → the new list
- `clipboard_clear` → `[]`; forgets everything

Scratchpad (F11):

- `scratchpad_get` → the note's text (a string; empty when there is none)
- `scratchpad_set` `{ text }` → `{ bytes }`; **save on a debounce** (~400 ms after typing stops), not per keystroke. Trailing whitespace is trimmed by the backend. Over 1 MB the call returns an error string like `the scratchpad is capped at 1 MB (this note is 1200 KB)` — show it in the pane, do not silently drop the text.

Countdowns (F12):

- `countdown_list` → `[{ label, date, days }, …]`, nearest first. `days` is negative once the date
  is past, `0` on the day itself. Use it for the bar item's popover (below) so the page does not
  re-implement the day maths.

The clipboard text is never logged and never returned anywhere except these calls. The history
file is mode `0600`; `clipboard_clear_on_quit` wipes it on quit.

---

## Edit 1 — register the `countdown` module (required for F12)

`MODS` (line ~1796) drives the menu bar settings list and `modName`. Add the module:

```js
["countdown", "Countdown"],
```

Place it anywhere; `["vpn", "VPN status and exit location"]` is currently last. No `STYLE_OPTS`
entry is needed — the countdown face is fixed. It has no other menu-bar look options.

## Edit 2 — `SECTION_FIELDS` (around line 2518) for the Reset buttons

If a clipboard, scratchpad or countdown section gets its own Reset, list its keys there. If all
three rows live on existing pages (Menu bar / a new Tools pane), no change is needed.

---

## F10 — Clipboard history page

Show it first only when `clipboard_enabled` is on; when off, show the master toggle and one line
of honest copy. Suggested rows in the popover's Tools pane (or its own pane):

- Master: `onoff(S, "clipboard_enabled")` — copy: "Keeps the last `clipboard_remember_n` things you
  copy. Passwords and other concealed items are never stored. Off by default."
- `clipboard_clear_on_quit` toggle — "Forget the clipboard history when Top Frame quits" (on).
- `clipboard_remember_n` number, 1–1000 — "Recent entries to keep".
- A search box calling `clipboard_search { q }` on input (debounced), else `clipboard_list`.
- The list: each row shows a one-line preview (truncate the text, e.g. first 80 chars), a relative
  time from `at`, and buttons Pin (`clipboard_pin { index, pinned: !pinned }`), Copy
  (`clipboard_copy { index }`), and a footer Clear all (`clipboard_clear`). Re-render from the
  returned list — the backend reorders on copy.

Copy for an empty list: "Nothing copied yet. Turn it on above, then copy something."

## F11 — Scratchpad

A plain textarea bound to `scratchpad_get` / `scratchpad_set`. Load once when the pane opens; save
on a debounce. Do **not** send the text on every keystroke. On a `scratchpad_set` error, keep the
text on screen and show the message; the backend does not touch the file on a failed save.

Copy: "A plain text note, saved on this Mac. It stays out of the clipboard."

## F12 — Countdowns settings

In the Menu bar section (or its own), a small list editor over `S.countdowns`:

- Each row: a text input for `label` (≤24 chars), a `<input type="date">` for `date` (gives
  `YYYY-MM-DD`), a remove button. An "Add countdown" button appends `{ label: "", date: "" }`.
- Save the array via the normal `save()`. The backend drops blank labels and bad dates on
  sanitize, so a half-typed row simply disappears on the next load — do not invent validation that
  fights that. Optional: block "Add" until the current row is valid.
- Honest copy: "The bar shows the nearest one as `12d`, or `today` on the day. Past countdowns drop
  off the bar." A countdown whose date is in the past will not appear in the bar.

**The countdown bar item's popover** (this is the one new popover, so it is spelled out): on a
click, call `countdown_list` and render the rows nearest first. Each row shows `label`, the date,
and the day count as text — `12 days`, `1 day`, `today`. Past rows (`days < 0`) are either hidden
or shown greyed as "3 days ago"; the bar item itself already hides when nothing is upcoming. Copy
for an empty popover: "No countdowns yet. Add one in Settings › Menu bar."

## F13 — Icon designer (done in Rust; page just sets the string)

`bar_icons` is applied in `bar::face()`: when a module has a valid icon, its drawn face is
replaced by the icon and the tooltip is kept. SF Symbol names are drawn as a black template macOS
tints (so they match light and dark bars); an emoji is drawn in colour; an unknown symbol name
falls back to a small rounded square. Width is a fixed 18 pt so the bar does not jitter.

Page work is only the input. In each menu bar row (the `mods2` list, line ~1991), add a small text
input next to the style select:

```js
const iconIn = el("input");
iconIn.type = "text"; iconIn.value = S.bar_icons[id] || ""; iconIn.placeholder = "Icon";
iconIn.setAttribute("aria-label", name + " icon");
iconIn.addEventListener("change", () => { const v = iconIn.value.trim(); if (v) S.bar_icons[id] = v; else delete S.bar_icons[id]; save(); });
```

Copy under the list: "Type an SF Symbols name (like `bolt.fill`) or one emoji to replace a module's
look. Leave it empty for the normal face." A shortcut worth adding: a small "🔥" style picker is
optional; a plain text field is enough.

## F14 — Overflow tray (backend partial; page must measure)

What is in Rust: `bar_overflow` (default off) and `bar_priority`. With `bar_overflow` on,
`bar::item_modules()` reorders the created items so the modules you rank highest are created first,
and macOS places the newest item leftmost — so the ranked-high modules land at the **right** end of
the bar and the unranked ones at the left. That direction is measured, not assumed: a probe that
created 46 `NSStatusItem`s (see the doc comment on `bar::by_priority`) showed macOS keeps the ones
created first (rightmost) and drops the newest (leftmost) — the ~20 created first kept a real frame,
the rest read height 0. So **the left end is what macOS trims first**; the right end is safest.
`bar::by_priority()` is the tested helper that does the ordering; `bar::unplaced()` already reports
when macOS left one of our items off the bar.

Honest limit: macOS decides what fits; we cannot count the room. The chevron is not in Rust.

What the page must do (this is genuinely UI work):

1. **Detect the overflow.** Poll `bar_rects` (the existing `TOPFRAME_DEBUG` path / `bar::debug_rects`)
   or `unplaced` to learn when an item has no on-screen rectangle, then show a single chevron whose
   popover lists the missing modules. The chevron itself must be placed at the **right** end (or it
   is trimmed first): set `S.bar_priority` so the chevron's item, or the highest-priority module, is
   the one that survives.
2. **The chevron popover.** List the hidden modules (lowest priority first — `bar_priority` reversed,
   i.e. the ones macOS trimmed from the left) with their names; clicking one runs the same action a
   bar click would (`ui::open_at` for that module).
3. **Priority editor.** A drag order (or ↑/↓ buttons) over `S.bar_priority`, defaulting to the
   `S.bar` order. Highest first (the property is a rank list; the backend turns it into creation
   order). Save via `save()`; the backend dedupes and drops unknown ids.

Until step 1 exists, `bar_overflow` only changes creation order — honest and useful, but it does not
by itself draw a chevron. Say so in the toggle's help: "Keep the modules you rank highest visible on
the right, and let the lowest-priority ones be hidden first when the bar runs out of room." Do not
promise a chevron the page has not built yet.
