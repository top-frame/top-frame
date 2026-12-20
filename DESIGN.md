---
name: Top Frame
description: A mostly light, Inter-set landing page for a free macOS menu bar utility, with a dark theme, alpine photography, and a live macOS desktop demo.
colors:
  paper: "#ffffff"
  paper-dark: "#0b0d14"
  surface: "#f5f6f9"
  surface-dark: "#141720"
  line: "#dbdee5"
  line-dark: "#303340"
  ink: "#101217"
  ink-dark: "#f6f7fa"
  muted: "#535965"
  muted-dark: "#b3b9c8"
  control: "#13151a"
  control-dark: "#f6f7fa"
  control-hover: "#292c34"
  control-hover-dark: "#dce1ed"
  control-text: "#ffffff"
  control-text-dark: "#11141b"
  tint: "#14203112"
  tint-dark: "#e8f1ff1a"
  blue: "#145dbd"
  blue-dark: "#91baff"
  bar: "#ffffffd9"
  bar-dark: "#0b0d14d6"
  closing-ink: "#1b1640"
  privacy-ink: "#0a1024"
  commands-ink: "#171b24"
  live-green: "#22b26b"
typography:
  display:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "clamp(5.5rem, 8.65vw, 8rem)"
    fontWeight: 660
    lineHeight: 1
    letterSpacing: "-0.04em"
  headline:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "clamp(2.65rem, 4.05vw, 3.6rem)"
    fontWeight: 630
    lineHeight: 1.045
    letterSpacing: "-0.038em"
  title:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "1.475rem"
    fontWeight: 590
    lineHeight: 1.25
    letterSpacing: "-0.035em"
  lead:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "clamp(1.125rem, 1.56vw, 1.375rem)"
    fontWeight: 435
    lineHeight: 1.43
    letterSpacing: "-0.018em"
  body:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.55
    letterSpacing: "-0.017em"
  button:
    fontFamily: "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "0.9375rem"
    fontWeight: 570
    lineHeight: 1.25
    letterSpacing: "-0.019em"
  label:
    fontFamily: "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace"
    fontSize: "0.9rem"
    fontWeight: 600
    lineHeight: 1.55
rounded:
  control: "0.25rem"
  item: "0.75rem"
  panel: "1rem"
  container: "1.125rem"
  large: "1.25rem"
  desktop: "0.9rem"
  pill: "999px"
spacing:
  base: "0.25rem"
  gap-sm: "0.45rem"
  gap-md: "0.875rem"
  gap-lg: "1.5rem"
  section: "clamp(5rem, 8.15vw, 8rem)"
  gutter: "min(90%, 80rem)"
components:
  button-primary:
    backgroundColor: "{colors.control}"
    textColor: "{colors.control-text}"
    typography: "{typography.button}"
    rounded: "{rounded.pill}"
    padding: "0.75rem 1.2rem"
    height: "2.75rem"
  button-primary-hero:
    backgroundColor: "{colors.control}"
    textColor: "{colors.control-text}"
    typography: "{typography.button}"
    rounded: "{rounded.pill}"
    padding: "0.85rem 1.45rem"
    height: "3.375rem"
  button-outline:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    padding: "0.75rem 1.2rem"
    height: "2.75rem"
  popover:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.container}"
    padding: "0.45rem"
  card-panel:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.panel}"
  dialog:
    backgroundColor: "{colors.paper}"
    rounded: "{rounded.large}"
  eyebrow:
    backgroundColor: "color-mix(in srgb, {colors.blue} 11%, transparent)"
    textColor: "{colors.blue}"
    typography: "{typography.button}"
    rounded: "{rounded.pill}"
    padding: "0.4rem 0.85rem 0.4rem 0.7rem"
  ticker-chip:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.muted}"
    rounded: "{rounded.pill}"
    padding: "0.55rem 1rem"
---

# Design System: Top Frame

## Overview

**Creative North Star: "The Quiet Menu Bar Window"**

The page reads like a calm, well-lit window onto a real Mac. Most of it is white or near-black paper with hairline rules, Inter at confident weights, and generous vertical rhythm. The one theatrical element is the hero: an alpine landscape behind the wordmark, giving way to a macOS desktop where visitors can open the real app's dashboard and menu bar dropdown in live iframes. The product is the proof, so the page keeps its own chrome quiet.

The page is light by default and switches to a deep navy-black dark theme from a header toggle. Both themes share layout, components and motion; only surface and ink tokens change.

**Key Characteristics:**
- Light-first paper with a dark theme toggle; both are first-class.
- Inter throughout, with monospace reserved for technical labels.
- Black (light) or off-white (dark) pill buttons as the only strong accent.
- Alpine photography and a fake macOS desktop as the hero stage.
- Live iframes of the real app (served from `app/`) instead of static mockups.

## Colors

Paper and ink carry the page. Blue is a quiet link and highlight colour. Controls invert the page: near-black on light, near-white on dark.

### Theme tokens
Light values are the `:root` defaults; dark values apply under `:root[data-theme="dark"]`.
- **Paper** (`#ffffff` / `#0b0d14`): Page background.
- **Surface** (`#f5f6f9` / `#141720`): Ticker chips, feedback and agents sections, dialog panels.
- **Line** (`#dbdee5` / `#303340`): Hairline section borders and pill rings.
- **Ink** (`#101217` / `#f6f7fa`): Headlines and primary text.
- **Muted** (`#535965` / `#b3b9c8`): Body copy and captions.
- **Control** (`#13151a` / `#f6f7fa`) with **Control Hover** (`#292c34` / `#dce1ed`) and **Control Text** (`#ffffff` / `#11141b`): Primary button and download pill.
- **Tint** (`#14203112` / `#e8f1ff1a`): Translucent hover fills and popover outlines.
- **Blue** (`#145dbd` / `#91baff`): Eyebrow pills, scroll progress bar, focus outline.
- **Bar** (`#ffffffd9` / `#0b0d14d6`): Sticky header background once scrolled.

### Fixed section colours
These do not change with the theme toggle:
- **Closing band** (`#1b1640`), **Privacy band** (`#0a1024`, with ink `#ffffff` and blue `#a2c7ff`), **Commands panel** (`#171b24`, with blue `#acc8ff`).
- **Hero landscape** fallback sky (`#c0d6ef` light, `#0b1225` dark). The hero lead is `#2c3240` light and `#eff2ff` dark.
- **Live indicator** (`#22b26b`): Green dot in the hero chip.
- **Selection:** `#c0ddff` background with `#0e1a2f` text.

### Desktop demo
The fake macOS desktop has its own chrome tokens on `.mac`, which follow the visitor's operating-system appearance (`prefers-color-scheme`), not the page toggle. Light glass is `rgb(255 255 255 / 62%)` over window `#f2f2f7`; dark glass is `rgb(28 30 38 / 50%)` over window `#1c1c1e`. The desktop body is `#10131f`.

## Typography

- **Font:** Inter, self-hosted as a variable font (`web/static/fonts/inter.woff2`, weights 100 to 900), with `font-display: swap` and a preload. Fallbacks: `-apple-system`, `BlinkMacSystemFont`, `Segoe UI`, `sans-serif`.
- **Monospace:** `ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas`, used sparingly for ledger entries and code.
- **Character:** Tight, modern sans. Tracking tightens as size grows. Weights are fine-tuned (435, 565, 590, 630, 660) rather than stepped at 400 and 700.

### Hierarchy
- **Display** (660, `clamp(5.5rem, 8.65vw, 8rem)`, line-height 1, -0.04em): The hero wordmark. Letters rise in one by one.
- **Headline** (630, `clamp(2.65rem, 4.05vw, 3.6rem)`, 1.045, -0.038em, balanced wrapping): Section titles.
- **Title** (590, 1.475rem, 1.25, -0.035em): Split-layout sub-headings. Preview limit headings use 1.125rem.
- **Lead** (435, `clamp(1.125rem, 1.56vw, 1.375rem)`, 1.43, -0.018em, about 32em wide): Hero sentence.
- **Section intro** (1.17rem, `--muted`): Paragraph under a section title.
- **Body** (400, 1rem, 1.55, -0.017em): Default prose; paragraphs separated by 0.75rem.
- **Button** (570, 0.9375rem, -0.019em): Standard controls. The hero download uses 560 at 1.025rem.
- **Label** (monospace, 600, 0.9rem): Ledger entries and technical values. The eyebrow is sans at 0.82rem, weight 600.
- **Stat number** (640, `clamp(2.8rem, 4.6vw, 4.2rem)`, line-height 1, -0.045em, tabular numerals).

## Layout

- **Shell:** Header and grid content are capped at `min(90%, 80rem)`. The hero intro is `min(92%, 65rem)`. The page is a container (`#top`), so the header switches to a compact layout by container width (66em and below).
- **Sections:** Vertical padding is `clamp(5rem, 8.15vw, 8rem)`. Stats sit between hairline borders with `clamp(3.5rem, 6vw, 5.5rem)` padding.
- **Split layouts:** Text and sticky preview use roughly a 0.62 : 1 split, with a gap of `clamp(3.5rem, 8.1vw, 8rem)`.
- **Breakpoints:** 60rem, 49rem, 40rem, 31rem, 26rem and 23rem, plus a short-viewport rule (`max-height: 45rem` with a 60rem minimum width) that trims hero top padding. Below 40rem, navigation and most layouts become single column.
- **Spacing:** Built on a `0.25rem` base (`--spacing`), with local values such as 0.45rem, 0.875rem, 1.15rem and 1.5rem. There is no fixed token scale.
- **Hero:** Centred. Title, copy and download split sit above a 16:10 desktop frame (capped at 68rem), with a smaller second window offset to the right.

## Elevation & Depth

The page is flat. Depth comes from hairline `--line` borders, tint outlines, and a few layered shadows on imagery and the download pill. Ordinary surfaces get no shadow.

- **Download pill:** Two soft layers (`0 2px 3px` and `0 6px 16px`, `#0d111a14`) that lift 2px on hover.
- **Popovers:** `0 10px 40px #0010362e`, with a 1px tint border.
- **Desktop frame:** `0 34px 74px -30px rgb(5 12 36 / 52%)` plus a 1px line ring.
- **Hero window:** A thin white ring and a large soft shadow.
- **Closing icon:** A warm glow (`0 0 70px rgb(255 168 120 / 45%)`).
- **Glass:** The sticky header and GitHub button use `backdrop-filter` blur (18 to 22px) over translucent paper.

## Shapes

- **Pills (`999px`):** Buttons, the download split, eyebrows, ticker chips, the hero chip, icon buttons, and the mobile menu toggle.
- **Controls (`0.25rem`):** Links, buttons and summaries by default.
- **Panels:** Popovers `1.125rem`, popover items `0.75rem`, feature panels and ledger rows `1rem`, dialogs and the platform matrix `1.25rem`, commands panel `0.925rem`.
- **Desktop:** The mock desktop uses `0.9rem` and its windows `0.6rem`. The hero window uses an elliptical corner (`6.58% / 3.45%`) to echo a real macOS window; the closing app icon uses 22%.
- **Dividers:** Section boundaries are square 1px `--line` rules. The page has no decorative shapes.

## Components

### Buttons
- **Primary (`.button-dark`):** `--control` fill with `--control-text`, a pill, 2.75rem minimum height. Hover moves to `--control-hover`; the arrow nudges 2px down. Presses scale to 97%.
- **Hero download (`.download-split`):** One dark pill with two segments: the macOS download (3.375rem tall) and a 2.95rem chevron that opens a popover of other platforms and install help, separated by a 1px divider.
- **Outline (`.button-outline`):** Inset 1px `--line` ring; hover adds `--tint`.
- **Closing band:** `.button-light` (white pill, text `#0d1020`) and `.button-glass` (14% white with 14px blur). Both lift 2px on hover.
- **Icon buttons:** Round, `min(2.75rem, 54px)`, `--tint` on hover.
- **Focus:** A 3px `--blue` outline, offset 4px, on every `:focus-visible`.

### Header
- Transparent until scrolled, then gains `--bar`, a blurred backdrop and a 1px tint bottom line, plus a 2px `--blue` progress bar across the top.
- Desktop links show a 2px underline on the current section (scrollspy). Below 66em of container width, links collapse into a menu.

### Desktop demo (`.mac`)
- A 16:10 frame with a wallpaper photograph, a translucent menu bar, desktop widgets (calendar, weather, battery) and a dock screenshot.
- Two live iframes load the app's front end from `app/`: a window showing Overview or Settings (`#mock`, `#mock-settings`), and the menu bar dropdown at its true 396 by 756 size, scaled to the frame. The dropdown loads on first open or hover.
- The menu bar item toggles the dropdown (`aria-expanded`); the window's close button hides the window.

### Hero chip, ticker and features
- The hero chip is a pill (`--paper` at 82% with a tint ring) with a pulsing green dot. The ticker is a row of surface chips looping every 80 seconds, paused on hover and off screen.
- Feature detail sits in `details` folds on hairline rules; summaries are at least 4.25rem tall and turn `--blue` on hover. The sticky preview keeps the matching screenshot in view.
- Platform choice uses a segmented group with a sliding pill. The platform matrix and privacy ledger use 1rem to 1.25rem radii, a 1px `--line` ring and monospace entries.

### Stats and dialogs
- Stats are four columns of large tabular numerals with muted captions; counts animate up once on first view.
- Gallery, install help and the quick navigation palette are native `dialog` elements. The palette (`min(36rem, 92vw)`, 1.25rem radius) sits 13vh from the top over a blurred backdrop and opens with Cmd/Ctrl+K.

## Motion

Motion uses transform and opacity, and is gated.

- **Easing:** `--ease-out: cubic-bezier(0.2, 0.8, 0.2, 1)` for most transitions; `--spring: cubic-bezier(0.34, 1.4, 0.64, 1)` for small overshoots such as icon pops.
- **Hero entrance:** Title letters rise and un-blur over 900ms with a 45ms stagger. The landscape settles from a slight zoom over 2.2s.
- **Reveal on scroll:** Elements marked for reveal fade and rise about 1.6rem over 700 to 900ms, with an 80ms per-item delay. Content is hidden only when JavaScript is running.
- **Scroll-linked:** Where `animation-timeline: scroll()` is supported, the sky, hero copy, desktop frame and closing art move with scroll position; privacy art drifts on a view timeline. These run off the main thread.
- **Hover:** The hero window lifts 3px, only on hover-capable devices with motion allowed.
- **Theme switch:** The toggle reveals the new theme as an expanding circle (560ms View Transition). Without View Transitions, or with reduced motion, the change is instant.
- **Reduced motion:** `prefers-reduced-motion: reduce` sets every transition and animation to none and makes scrolling instant. The page stays complete without motion.

## Do's and Don'ts

### Do
- Use Inter for all text; keep monospace for technical labels and ledger entries.
- Keep primary actions as the inverted pill, and treat the download split as the single hero CTA.
- Check the alpine photograph, closing band and privacy band in both themes.
- Use the real app in the iframes and real screenshots for product proof.
- Keep focus outlines visible (3px `--blue`) and honour reduced motion.

### Don't
- Don't add accent colours. Blue is for links, focus and eyebrows; the primary control is ink on paper.
- Don't use shadows to lift ordinary cards; use a 1px `--line` or `--tint` ring.
- Don't add motion that is not transform or opacity, or that skips the reduced-motion and `@supports` guards.
- Don't add a surface without a `[data-theme="dark"]` pair.
- Don't tie the desktop demo chrome to the page theme; it follows the operating-system appearance by design.
