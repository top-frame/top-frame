---
name: Top Frame
description: A dark, editorial landing page for a compact Mac system utility.
colors:
  background-body: "#0b0d11"
  background-surface: "#121620"
  background-muted: "#1a2131"
  text-primary: "#f4f5ec"
  text-secondary: "#b9c2d2"
  accent: "#e3fc7d"
  on-accent: "#151f07"
  border: "#343c4d"
  border-emphasized: "#697691"
  cobalt: "#263a98"
  cyan: "#a7baff"
typography:
  display:
    fontFamily: "Hanken, system-ui, sans-serif"
    fontSize: "clamp(2.4rem, 13.14vw, 13.25rem)"
    fontWeight: 850
    lineHeight: 0.78
    letterSpacing: "-0.04em"
  headline:
    fontFamily: "Hanken, system-ui, sans-serif"
    fontSize: "clamp(2.75rem, 6.2vw, 6rem)"
    fontWeight: 660
    lineHeight: 1.02
    letterSpacing: "-0.04em"
  body:
    fontFamily: "Hanken, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.55
  label:
    fontFamily: "ui-monospace, SFMono-Regular, Consolas, monospace"
    fontSize: "0.75rem"
    fontWeight: 400
    lineHeight: 1.5
rounded:
  inner: "0.25rem"
  element: "0.375rem"
  container: "0.875rem"
spacing:
  2: "0.5rem"
  3: "0.75rem"
  4: "1rem"
  6: "1.5rem"
  8: "2rem"
  10: "2.5rem"
components:
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
    typography: "{typography.body}"
    rounded: "{rounded.element}"
    padding: "0.7rem 1.05rem"
    height: "3.25rem"
  button-nav:
    backgroundColor: "{colors.background-body}"
    textColor: "{colors.text-primary}"
    rounded: "{rounded.element}"
    padding: "0 0.75rem"
    height: "2.75rem"
  hotspot:
    backgroundColor: "{colors.background-body}"
    textColor: "{colors.accent}"
    typography: "{typography.label}"
    rounded: "50%"
    size: "2.75rem"
---

# Design System: Top Frame

## Overview

**Creative North Star: “The Mac Instrument Panel”**

The landing page treats the top edge of a Mac as a precise instrument face: carbon-dark surfaces, fine rules, bright readings, and one suspended dial in the oversized wordmark. Real app screenshots provide the product proof. Cobalt frames the dashboard image; acid yellow marks actions and active states.

The page uses broad, compact Hanken lettering and measured monospaced metadata. Its sequence moves from direct download through feature explanation, dashboard detail, capabilities, and platform-specific releases. Motion supports that sequence on capable desktop screens; reduced-motion and narrow layouts retain the same content and hierarchy.

**Key Characteristics:**
- Dark instrument face with acid-yellow emphasis.
- Editorial scale balanced by compact technical labels.
- Real product imagery inside authored cobalt framing.

## Colors

Carbon black and blue-gray carry the page; acid yellow is reserved for calls to action, active details, and emphasis.

### Primary
- **Acid Signal** (`#e3fc7d`): Primary download button, interactive highlights, selected values, and key numeric emphasis.
- **Cobalt Field** (`#263a98`): Hero screenshot surround and blue visual stage.

### Secondary
- **Instrument Cyan** (`#a7baff`): Secondary technical accents and menu-bar illustration details.

### Neutral
- **Carbon Face** (`#0b0d11`): Page canvas and dominant dark background.
- **Raised Face** (`#121620`): Cards, command palette, feature rail, and drawer surfaces.
- **Inset Face** (`#1a2131`): Muted hover/selection surfaces.
- **Ivory Readout** (`#f4f5ec`): Main text and wordmark.
- **Blue Gray Readout** (`#b9c2d2`): Supporting copy and secondary navigation.
- **Instrument Rule** (`#343c4d`): Fine dividers and panel outlines.
- **Emphasized Rule** (`#697691`): Stronger borders and focus-adjacent details.

## Typography

- **Display Font:** Hanken (system-ui, sans-serif)
- **Body Font:** Hanken (system-ui, sans-serif)
- **Label/Mono Font:** ui-monospace, SFMono-Regular, Consolas, monospace

**Character:** Hanken gives the wordmark and section headlines a broad, assertive voice while keeping interface copy readable. Monospaced captions, version details, and measurements supply the instrument-panel register.

### Hierarchy
- **Display** (850, `clamp(2.4rem, 13.14vw, 13.25rem)`, 0.78 line-height, -0.04em): Full-width Top Frame wordmark; scales down independently on mobile.
- **Headline** (660, `clamp(2.75rem, 6.2vw, 6rem)`, 1.02 line-height, -0.04em): Hero and major section headings. Hero copy narrows to `clamp(2.6rem, 4.1vw, 4.7rem)`.
- **Title** (650, `clamp(1.35rem, 2.8vw, 2.4rem)`, 1.02 line-height): Feature and capability titles.
- **Body** (400, 1rem, 1.55 line-height): Default prose; hero lead scales from 1rem to 1.24rem and stays near 33ch.
- **Label** (400, 0.75rem, 0 letter spacing): Monospaced captions, metadata, version and numeric readouts, with tabular numerals.

## Layout

The centered shell is capped at 100rem with a responsive gutter of `clamp(1.25rem, 4.2vw, 5rem)`. At desktop widths, hero copy and screenshot sit in an approximately 0.8:1.2 split; the wordmark spans above them. At 53.99rem and below, hero, explorer, gallery, and palette layouts become single-column; the feature rail becomes two columns. At 38rem and below, navigation wraps to a second row, platform blocks stack, and the wordmark uses a tighter clamp. Use 0.5–2.5rem spacing steps for local rhythm and fluid section padding for large breaks.

## Elevation & Depth

Depth is mostly tonal and structural: dark surfaces, one-pixel rules, and the cobalt hero stage do most of the work. Shadows are limited to product imagery and the illustrated menu bar, so the page stays flat and precise elsewhere. Desktop scroll scenes animate only when the viewport is at least 54rem wide and 36rem tall, motion is allowed, and data-saver is off. Reduced-motion disables animations and transitions.

### Shadow Vocabulary
- **Screenshot lift** (`0 1rem 2.5rem #0b153f9d`): Separates the hero app screenshot from its cobalt field.
- **Menu-bar lift** (`0 .7rem 1.25rem #40521d33`): Grounds the illustrated menu bar on its bright panel.

## Shapes

Use compact, restrained radii: 0.25rem for inner controls and tiny marks, 0.375rem for interactive elements, and 0.875rem for larger containers. The wordmark's suspended circular dial is the signature silhouette. Fine rectangular borders and square section divisions keep the rest of the page instrument-like; avoid soft, pill-shaped cards.

## Components

### Buttons
- **Character:** Direct, high-contrast controls with compact geometry.
- **Primary:** Acid Signal on near-black text, 0.7rem × 1.05rem padding, 3.25rem minimum height, 0.375rem radius.
- **Hover / Focus:** Small upward movement and a brighter accent fill; focus uses a 0.125rem accent outline offset by 0.25rem.
- **Navigation CTA:** Transparent dark fill, emphasized border; hover shifts border and text to Acid Signal.
- **Text links:** The All builds action sits beside the main download. It gains an underline and Acid Signal on hover.

### Cards / Containers
- **Corner Style:** 0.875rem for the command palette and assembly frame; 0.375rem for screenshots and compact panels.
- **Background:** Raised Face or page canvas, edged with Instrument Rule.
- **Shadow Strategy:** Flat by default; image and menu-bar lifts only as described above.
- **Internal Padding:** Common 1rem, 1.5rem, and 2rem steps, with responsive clamps on large sections.

### Inputs / Fields
- **Style:** Page-dark input in a Raised Face palette; 1px emphasized border and 0.375rem radius.
- **Focus:** Visible accent outline, shared across keyboard-reachable controls.
- **State:** Command results use a Muted Face row and Acid Signal text for selected or hovered entries.

### Explorer

Update the `.spot-*` percentages in `web/sass/style.scss` to move a hotspot on the overview screenshot. Its label and detail image come from the `zones` array in `web/templates/index.html`.

### Navigation
- **Style:** Centered desktop links between brand and outlined download CTA; secondary-color links turn Acid Signal on hover.
- **Mobile:** Brand and CTA share the first row; Features, Screens, and Specs distribute across a second row under a fine rule.

### Feature Markers
- Numbered 2.75rem circular markers overlay the real dashboard screenshot. Hover, keyboard focus, or a linked feature row fills them Acid Signal and scales them to 1.1. Tooltip labels sit beside the marker on larger screens and are hidden below 38rem; accessible names remain available to assistive technology.

## Do's and Don'ts

### Do:
- **Do** use genuine Top Frame screenshots for product imagery and frame them with authored layout or geometry.
- **Do** reserve Acid Signal for actions, active states, and concise emphasis.
- **Do** keep version, measurement, caption, and compact technical copy monospaced.
- **Do** preserve keyboard focus visibility and the responsive mobile tooltip behavior.
- **Do** honor reduced-motion preferences and keep the static page complete without scroll animation.

### Don't:
- **Don't** invent product imagery, benchmarks, customers, or pricing.
- **Don't** apply the accent as a broad page background beyond the dedicated feature field.
- **Don't** add soft shadows to every card or round rectangular panels into pills.
- **Don't** hide essential feature labels in the mobile layout; tooltip visuals may disappear, accessible names must remain.

## The app

The dashboard and the settings window (`ui/`) follow macOS, not the landing page above. The variables
at the top of `ui/style.css` are the whole system; a theme sets those and nothing else.

- **Type.** The system font in six sizes: 11 caption, 12 secondary, 13 body, 15 heading, 20 reading,
  24 page title. Numbers use tabular figures.
- **Space.** 4, 8, 12, 16, 24.
- **Colour.** One accent, for charts, links and what is switched on. Amber and red only when something
  is wrong, always with words. Everything else is text, hairlines and one surface: no gradients, no
  coloured icon tiles, no glass inside the window.
- **Overview.** What needs attention, four quick switches, then modules in a two-column grid. A module
  shows its name, one reading and one line. Details open in place, never in a second window.
- **Tabs.** Overview, Network, Processes, Tools. Things used now and then are one row each and open in
  place, so a tab can be read without scrolling past open forms.
- **Settings.** Fifteen sections in a sidebar. Each row has a plain name, at most one line that explains
  it and one control on the right. A limit has a switch and a number. Rows that do nothing while a
  switch is off are not shown. Options that most people never need are under "More options".
- **Words.** Say what happens, not how: "Shut down when the lid closes", "History recording". The menu,
  the settings, the docs and the site use the same name for the same thing.
- **Motion.** Movement takes 0.2 seconds at most, and there is none with Reduce Motion or Animation set to Off. Values change in
  place without moving the layout.
- **Access.** Every control has a name, a visible focus ring and a keyboard path. A module moves with
  Option and an arrow key. Text can grow to 200%, and Increase Contrast darkens lines and secondary text.
