# Product

What Top Frame is and for whom. Design and wording decisions refer to this page.

**In one line:** one small, free app for the Mac menu bar that hides icons, shows readings of the Mac and the
network, keeps the Mac awake and looks after the battery.

**For whom.** People who would otherwise run several menu bar apps and care about memory, privacy and open
source: developers, people who work on laptops, people with unreliable networks. They know macOS but do not want
to read a manual.

**What they come for,** in this order: a tidy menu bar, a quick look at the Mac, a Mac that does not sleep at the
wrong time, a battery that lasts, a network they can judge.

**Principles**

1. Useful in two minutes, with three readings and everything else off.
2. One name for one thing, the same in the menu, Settings, documentation and website.
3. Say what is true: a value that cannot be read is shown as such, and experimental features are called that.
4. Small: no browser at idle, no background service unless a feature needs it.
5. Local: no account, no telemetry, every connection is listed in the [README](README.md#privacy).

**Limits to state openly:** hiding icons needs macOS 27 and a private interface; the app is not notarized;
Windows and Linux builds are previews.

**Accessibility:** WCAG AA contrast, full keyboard use, VoiceOver names, Reduce Motion respected.

**Platforms:** macOS 12 or later (Rust, Tauri 2, AppKit). The website is static HTML built with Zola and served by
GitHub Pages.

**Never:** invented numbers, ratings, customers or prices.
