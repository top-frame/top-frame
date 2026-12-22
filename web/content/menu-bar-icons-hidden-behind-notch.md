+++
title = "Menu bar icons hidden by the notch: fixes"
description = "Why menu bar icons vanish behind the MacBook notch, and the fixes that make room: Command-drag, Scale to fit, icon spacing and macOS 27 hiding."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Icons hidden by the notch"
blurb = "Why icons vanish behind the notch, the fixes that make room, and what Top Frame adds on macOS 27."
h1 = "Menu bar icons hidden behind the MacBook notch"
llms_title = "Menu bar icons hidden by the notch"
llms_blurb = "why icons disappear behind the MacBook notch, Command-drag, Scale to fit, icon spacing, and Top Frame on macOS 27"
llms_order = 19
+++

On a MacBook with a notch, icons that do not fit beside it are left out of the menu bar without a message. To get them back, remove or quit the items you do not need, and make the icons closer together. Top Frame's **Icon spacing** setting packs them tighter, and on macOS 27 the app can also hide the icons you choose. Hiding is not the same as making room: the setting is what makes more icons fit.

## Why icons disappear

The notch takes space from the middle of the menu bar. Apps and system items fill the space on either side. Once the row is full, the items that do not fit are not drawn, and nothing tells you they are there. An app can keep running with no visible icon at all.

Two things cause most of this: too many items in total, and gaps between icons that are wider than they need to be.

## Fixes that work without Top Frame

1. **Remove items you do not use.** Apple's Mac User Guide page [What's in the menu bar on Mac](https://support.apple.com/guide/mac-help/mchlp1446/mac) says: "To quickly remove a status menu, press and hold the Command key while you drag the icon out of the menu bar." The same page says to press and hold Command to rearrange items. Checked 22 December 2026.
2. **Quit apps you do not need.** Each running app with a menu bar item takes space.
3. **Use Scale to fit for an app under the camera.** Apple's steps, from its support article 102125 (checked 22 December 2026):
   - Quit the app.
   - In Finder, open Applications, select the app, then choose **File › Get Info** or press Command-I.
   - Select **Scale to fit below built-in camera**.

   Apple says that when an app has menu bar items or windows behind the camera housing, all open apps or those sharing the same space appear below the camera until you quit the app. The option disappears once the developer updates the app to work with this area of the screen.
4. **Reduce the gaps with an undocumented macOS setting.** This is not an Apple feature, and Apple does not document these keys. Read the section below before you run it.

## Top Frame's icon spacing

Top Frame has an **Icon spacing** setting. Open **Settings › Menu bar › Look**, then choose:

- **Tight**: 4 px between icons
- **Compact**: 8 px
- **Roomy**: 12 px
- **macOS default**

Picking a value applies it at once. Top Frame restarts the system's menu bar items so the change shows straight away. The app writes two keys, `NSStatusItemSpacing` and `NSStatusItemSelectionPadding`, and it caps the value at 24 px. Choosing **macOS default** removes both keys. The code does not check the macOS version before showing this setting, so it appears on every macOS version the app supports. How much room it gives on a notched Mac depends on how many items you have, and it has not been measured on a notched Mac for this page.

## The same change from Terminal, without Top Frame

These two keys are undocumented. macOS may ignore them or change them in a future update. Run them only if you accept that.

Compact spacing, which is 8 px:

```
defaults -currentHost write -globalDomain NSStatusItemSpacing -int 8
defaults -currentHost write -globalDomain NSStatusItemSelectionPadding -int 8
```

Then log out and back in. To undo it, delete both keys and log out and back in again:

```
defaults -currentHost delete -globalDomain NSStatusItemSpacing
defaults -currentHost delete -globalDomain NSStatusItemSelectionPadding
```

The values match what Top Frame writes for Compact. If you change one key without the other, the two can disagree, so set and delete them as a pair.

## What Top Frame adds on macOS 27

Top Frame hides the icons you pick so they stay out of the bar until you need them. On macOS 27 it does this through an interface Apple does not document, and the feature is marked experimental.

- **Hiding needs macOS 27.** On macOS 12 to 26 Top Frame runs its monitors and tools but cannot hide other apps' icons. The spacing setting is not limited to macOS 27 in the code, but this page has not tested it on every version.
- **Quitting Top Frame brings every icon back.** Nothing is removed from macOS, so the fallback is simply to quit.

See [how to hide menu bar icons](@/hide-menu-bar-icons.md) for the setup on macOS 27.

## When another app is the better choice

On macOS 14 and 15, [Ice](@/ice-alternative.md) is the better choice for hiding icons. It is a GPL-3.0 menu bar manager for macOS 14 and later. On macOS 26 Ice has only pre-releases that name it, and its open issues report crashes and missing icons on macOS 26, so try it before you rely on it. [Bartender](@/bartender-alternative.md) is another option. Check the current requirements and features on each app's official page before you install it (checked 22 December 2026).

## Questions

**Why is an app running but I cannot see its icon?**
It is probably left out because the row is full. Remove or quit an app you do not need, lower the spacing, or on macOS 27 hide an icon you use less.

**Does Scale to fit make the whole screen smaller?**
Apple says the app appears below the camera until you quit it. It only affects the apps that need it.

**Do I need Top Frame to fix the notch?**
No. Command-drag, quitting apps and Scale to fit work without it. Icon spacing is a Top Frame setting, and the Terminal commands above do the same thing without the app.

**Can Top Frame bring hidden icons back on macOS 26?**
No. Top Frame cannot hide other apps' icons on macOS 26 or earlier, so it has nothing to bring back there.

## Related pages

- [How to hide menu bar icons on a Mac](@/hide-menu-bar-icons.md)
- [Free Ice alternative for Mac menu bar](@/ice-alternative.md)
- [Free Bartender alternative for Mac](@/bartender-alternative.md)
- [Top Frame compared with other menu bar apps](@/compare.md)
