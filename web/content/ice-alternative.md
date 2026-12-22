+++
title = "Free Ice alternative for Mac menu bar"
description = "Ice is a free, GPL-3.0 menu bar manager for macOS 14 and later. Compare it with Top Frame, which hides icons on macOS 27, and see which fits your Mac."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Ice alternative"
blurb = "Ice on macOS 14 and 15; on macOS 26 only pre-releases, with open crash reports. Top Frame hides icons on macOS 27."
h1 = "A free Ice alternative for your Mac menu bar"
llms_title = "Free Ice alternative for Mac menu bar"
llms_blurb = "Ice (macOS 14+, best on 14 and 15) compared with Top Frame (hides icons on macOS 27): license, versions, limits"
llms_order = 20
+++

Ice is a free, open-source menu bar manager under GPL-3.0. For a Mac on macOS 14 or 15, it is the better choice for hiding icons. On macOS 26, the last stable Ice release predates that system, and only pre-releases name it, with open crash reports. Try Ice first on macOS 26 and check that it works on your Mac. Top Frame is also free and GPL-3.0, but it hides other apps' icons only on macOS 27, where the feature is experimental.

Facts below come from the project's GitHub repository, [jordanbaird/Ice](https://github.com/jordanbaird/Ice), and its README. Checked 22 December 2026.

## What Ice says about itself

- **License:** GPL-3.0. The README says so, and the repository has a LICENSE file.
- **Requirements:** macOS 14 and later. The README says Ice uses system APIs introduced in macOS 14, and that there are no plans to support earlier versions.
- **Latest stable release:** 0.11.12, published 29 October 2024 on GitHub. Two pre-releases came after it: 0.11.13-dev.1 (June 2025) and 0.11.13-dev.2 (September 2025). The repository was last updated on 6 October 2026, so the newest code is not in a stable release.
- **macOS 26 reports:** the project's open issues include crash reports and missing icons on macOS 26, from 2025 and 2026, and one 2026 issue reports that the menu bar stays hidden. Search the issues for your macOS version before you rely on Ice there.

Check the project's homepage, [icemenubar.app](https://icemenubar.app), for its current feature list. This page does not list Ice's features beyond what the README states.

## What Top Frame does differently

Top Frame hides the menu bar icons you pick on macOS 27. The feature uses an interface Apple does not document, so a macOS update can break it. Quitting Top Frame always brings every icon back. On macOS 12 to 26 Top Frame runs its monitors, network checks, keep-awake and charge limit, but it cannot hide other apps' icons.

Top Frame also includes the parts that many menu bar managers do not: ping and DNS checks, a system monitor, a keep-awake timer and a charge limit, in one app. The memory numbers, measured on one Mac, are in [the project's RAM notes](https://github.com/top-frame/top-frame/blob/main/docs/RAM.md).

## Which to choose

**Choose Ice** if your Mac runs macOS 14 or 15 and you want to hide icons now. On macOS 26, try it first, since only pre-releases name that system and crash reports are open.

**Choose Top Frame** if you are on macOS 27, you want the hiding feature in the same app as your monitors and keep-awake, and you accept that hiding is experimental.

**Use macOS only** if you hide one or two icons and nothing else. Command-drag and System Settings can remove some items, and the notch guide shows the steps.

Both are free and open source under GPL-3.0, so the license does not decide between them.

## Questions

**Is Ice free?**
Its repository is licensed under GPL-3.0, which is a free and open-source license. Check the project's own pages for how to download it.

**Does Top Frame work on macOS 14?**
Top Frame's monitors work on macOS 12 and later. Hiding icons needs macOS 27.

**Can I run both?**
Possible, but two apps that manage the menu bar can fight over the same space. Pick one for hiding icons.

**Which one is safer?**
Both are open source, so you can read the code. Top Frame's hiding uses a private interface and is experimental, so a macOS update can break it. Ice's own docs are the place to check how it works before you decide.

## Related pages

- [Menu bar icons hidden by the MacBook notch](@/menu-bar-icons-hidden-behind-notch.md)
- [How to hide menu bar icons on a Mac](@/hide-menu-bar-icons.md)
- [Free Bartender alternative for Mac](@/bartender-alternative.md)
- [Top Frame compared with other apps](@/compare.md)
