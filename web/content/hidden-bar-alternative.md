+++
title = "Free Hidden Bar alternative for macOS 27"
description = "Hidden Bar is a free app that hides Mac menu bar icons. See which build works on macOS 27, and when Top Frame, also free and open source, fits better."
updated = 2026-12-25
template = "page.html"
[extra]
short = "Hidden Bar alternative"
blurb = "Which Hidden Bar build works on macOS 27, and what Top Frame adds."
h1 = "A free Hidden Bar alternative for your Mac"
llms_title = "Free Hidden Bar alternative for macOS 27"
llms_blurb = "Hidden Bar (macOS 13+, use the GitHub or Homebrew build on macOS 27) compared with Top Frame: license, versions, limits"
llms_order = 21
+++

Hidden Bar is a small, free app that hides menu bar icons behind an arrow. If that is all you need, keep it. On macOS 27 its App Store version cannot hide icons, so use the build from GitHub or Homebrew. Top Frame is also free and open source. It fits better if you want icon hiding and a system monitor, ping, keep-awake and a charge limit in one app.

Facts about Hidden Bar come from its [GitHub repository](https://github.com/dwarvesf/hidden) and its [1.11.1 release notes](https://github.com/dwarvesf/hidden/releases/tag/v1.11.1). Read from copies saved on 5 December and 2 November 2026, so check there for anything newer.

## If Hidden Bar stopped working on macOS 27

1. Check where your copy came from. The project says the App Store version cannot hide icons on macOS 27.
2. If it is that one, quit it and delete it. The release notes ask for this before you install the other build.
3. Install the other build with `brew install --cask hiddenbar`, or from the project's releases page.
4. Keep it in the Applications folder and allow it under Accessibility. Without that permission, the bar stays expanded.

Still stuck? Search the [project's issues](https://github.com/dwarvesf/hidden/issues) for your macOS version.

## How they compare

| | Hidden Bar | Top Frame |
|---|---|---|
| **Price and license** | Free, MIT | Free, GPL-3.0 |
| **macOS version** | 13 or later | 12 or later |
| **Hides icons on** | macOS 13 or later; on 27 only the GitHub or Homebrew build | macOS 27 only |
| **How you choose icons** | Command-drag them to one side of the arrow | Pick apps in Settings |
| **On macOS 27** | Uses a private Apple interface | Uses a private Apple interface, experimental |
| **Clock and Control Center on macOS 27** | Always stay visible | Can be hidden, but macOS takes some other items away with them |
| **System monitor, ping, keep-awake, charge limit** | Not mentioned in its README | Included |

Both hide icons per app on macOS 27. Because both rely on an interface Apple does not document, a macOS update can break either one.

## Which to choose

**Choose Hidden Bar** if your Mac runs macOS 13 to 26, or if you only want to hide icons and nothing else.

**Choose Top Frame** if you are on macOS 27 and want hiding in the same app as your monitors, network checks and keep-awake. Quitting Top Frame brings every icon back.

## Questions

**Does Top Frame hide icons on macOS 26?**
No. Its monitors, network checks and keep-awake work on macOS 12 and later, but hiding icons needs macOS 27.

**Is Top Frame notarized by Apple?**
No. It is ad-hoc signed. Installing with Homebrew avoids the warning macOS shows for a direct download.

**Can I run both?**
It is better to let one app hide icons. You can keep Hidden Bar and leave hiding switched off in Top Frame.

## Related pages

- [Free Ice alternative for Mac](@/ice-alternative.md)
- [Free Bartender alternative for Mac](@/bartender-alternative.md)
- [How to hide menu bar icons on a Mac](@/hide-menu-bar-icons.md)
- [Top Frame compared with other apps](@/compare.md)
