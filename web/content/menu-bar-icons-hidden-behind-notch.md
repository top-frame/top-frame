+++
title = "Menu bar icons hidden by the MacBook notch: fixes"
description = "Why menu bar icons vanish behind the MacBook notch, the fixes macOS and Apple's Scale to fit option offer, and how Top Frame hides icons on macOS 27."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Icons hidden by the notch"
blurb = "Why icons vanish behind the notch, the macOS fixes, and what Top Frame does on macOS 27."
h1 = "Menu bar icons hidden behind the MacBook notch"
llms_title = "Menu bar icons hidden by the notch"
llms_blurb = "why icons disappear behind the MacBook notch, the macOS fixes, Scale to fit, and Top Frame on macOS 27"
llms_order = 19
+++

On a MacBook with a notch, the menu bar has a gap in the middle. When there are more icons than room on either side, macOS leaves the extra ones out without a message. To get them back, quit or remove the items you do not need. If an app's own menu or window sits under the camera, use Apple's **Scale to fit below built-in camera** option. Top Frame can hide icons you choose on macOS 27 so the bar stays clear, but it does not add any room.

## Why icons disappear

The notch takes space from the middle of the menu bar. Apps and system items fill the space on either side. Once the row is full, the items that do not fit are not drawn. Nothing tells you they are there, and an app can keep running with no visible icon at all.

Two things cause most of this: too many items in total, and an app whose menu or window is placed under the camera housing.

## Fixes that work without Top Frame

1. **Quit apps you do not need.** Each running app with a menu bar item takes space. Quit the ones you open once a day and not again.
2. **Turn off system items you never use.** Open **System Settings › Menu Bar** and switch off the items you do not need in the menu bar.
3. **Use Scale to fit for an app under the camera.** Apple's steps, from its support article 102125 (checked 22 December 2026):
   - Quit the app.
   - In Finder, open Applications, select the app, then choose **File › Get Info** or press Command-I.
   - Select **Scale to fit below built-in camera**.

   Apple says that when an app has menu bar items or windows behind the camera housing, all open apps or those sharing the same space appear below the camera until you quit the app. The option disappears once the developer updates the app to work with this area of the screen. Apple's article also says to contact the developer about updates.
4. **Ask the developer for an update.** Apps that support the notch do not need this option.

These steps need no extra software. They work on any macOS version that shows the option.

## What Top Frame does

Top Frame hides the icons you pick so they stay out of the bar until you need them. On macOS 27 it does this through an interface Apple does not document, and it is marked experimental.

- **It needs macOS 27 to hide other apps' icons.** On macOS 12 to 26 Top Frame runs its monitors and tools but cannot hide icons. This is the most important limit to know before you install it for the notch.
- **It does not add space.** Hiding an icon makes room only because the icon is out of the bar. Icons that you leave visible still share the same row.
- **Quitting Top Frame brings every icon back.** Nothing is removed from macOS, so the fallback is simply to quit.

See [how to hide menu bar icons](@/hide-menu-bar-icons.md) for the setup on macOS 27.

## When another app is the better choice

If you are on macOS 14 to 26, Top Frame cannot help with hiding. [Ice](@/ice-alternative.md) is a GPL-3.0 menu bar manager whose README says it supports macOS 14 and later. [Bartender](@/bartender-alternative.md) is another option for the same job. Check the current requirements and features of each on its official page before you install it (checked 22 December 2026).

## Questions

**Why is an app running but I cannot see its icon?**
It is probably left out because the row is full. Quit an app you do not need, or hide one of the other icons. On macOS 27, Top Frame can hide an icon if you want room for one you use more often.

**Does Scale to fit make the whole screen smaller?**
Apple says the app appears below the camera until you quit it. It only affects the apps that need it.

**Do I need Top Frame to fix the notch?**
No. The macOS steps above work without it. Top Frame helps only when you want to hide icons on macOS 27.

**Can Top Frame bring hidden icons back on macOS 26?**
No. Top Frame cannot hide other apps' icons on macOS 26 or earlier, so it has nothing to bring back there.

## Related pages

- [How to hide menu bar icons on a Mac](@/hide-menu-bar-icons.md)
- [Free Ice alternative for Mac menu bar](@/ice-alternative.md)
- [Free Bartender alternative for Mac](@/bartender-alternative.md)
- [Top Frame compared with other menu bar apps](@/compare.md)
