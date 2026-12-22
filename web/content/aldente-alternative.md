+++
title = "Free AlDente alternative for a Mac charge limit"
description = "A free way to limit a Mac's battery charge: Apple's own limit on macOS 26.4 and later, next to AlDente's free and Pro versions. Checked 22 December 2026."
updated = 2026-12-22
template = "page.html"
[extra]
short = "AlDente alternative"
blurb = "Apple's charge limit, free, on macOS 26.4 and later, next to AlDente's free and Pro versions."
h1 = "A free AlDente alternative for your battery limit"
llms_title = "Free AlDente alternative for a Mac charge limit"
llms_blurb = "Apple's built-in charge limit (macOS 26.4+, Apple silicon) and Top Frame compared with AlDente's free and Pro versions"
llms_order = 22
+++

If you want to stop your MacBook charging at 80 percent, you can do it for free on macOS 26.4 and later, with Apple's own control and Top Frame's menu bar shortcut to it. AlDente is an older option that works on more macOS versions and offers more controls, but its current version is closed source and some features cost money. Check the requirements that matter to you before you pick one.

Facts below come from three sources, checked 22 December 2026: the AlDente README in the [davidwernhart/AlDente](https://github.com/davidwernhart/AlDente) repository, the [AlDente website](https://apphousekitchen.com/aldente/), and [Apple's support article 102338](https://support.apple.com/102338) on charge limits.

## What AlDente offers

- **Versions and macOS.** The README says AlDente supports macOS 12 Monterey or later, up to macOS 27 Golden Gate.
- **Free version.** A charge limiter and a Discharge feature, which runs the Mac on battery while it is plugged in so it drops to your limit.
- **Pro version.** More features, for example Heat Protection, Sailing Mode and Calibration Mode, according to the AlDente site. Prices are on [the pricing page](https://apphousekitchen.com/pricing/), which we have not copied here.
- **Below 80 percent.** The README says that on Apple silicon MacBooks, limits below 80 percent can be set in the Charge Settings of AlDente.
- **Open source.** The README says AlDente is no longer open source. The current version is proprietary and closed-source. The README also says the legacy code in the repository uses some open-source projects.
- **Latest release.** Version 1.40.3, published 25 November 2026 on the repository's release page.

## What Apple's charge limit offers

- **Requirements.** Apple's article says Charge Limit requires macOS Tahoe 26.4 or later and a Mac with Apple silicon.
- **Range.** Choose a limit between 80 and 100 percent in System Settings › Battery.
- **Charging to 100 percent.** Apple says that with Optimized Battery Charging or Charge Limit, the Mac will occasionally charge to 100 percent to keep the battery's charge estimate accurate.
- **Cost.** It is part of macOS and free.

## What Top Frame offers

Top Frame's charge limit uses Apple's control. Its menu bar page offers 80, 85, 90 and 95 percent, so you pick from that range. It needs macOS 26.4 or later and a supported Mac laptop. Because it sets Apple's limit, it cannot go below 80 percent. AlDente's Charge Settings can, on Apple silicon.

Top Frame is free, GPL-3.0 and has no account or telemetry. The [charge limit guide](@/battery-charge-limit.md) has the steps.

## Which to choose

**Choose Apple's limit alone** if your Mac runs macOS 26.4 or later on Apple silicon and 80 percent is enough. It needs no app.

**Choose Top Frame** if you want the same limit in a menu bar app with monitors and keep-awake, and you are happy with 80 to 95 percent.

**Choose AlDente** if you are on an older macOS, need a limit below 80 percent, want its discharge option, or want the Pro features. Read the pricing page for the Pro cost and check the license terms before you buy.

## Questions

**Why does my limit go above my setting sometimes?**
Apple says the Mac occasionally charges to 100 percent. This is normal and keeps its charge estimate accurate.

**Does Top Frame work on macOS 26.3?**
No. The charge limit needs macOS 26.4 or later. Use AlDente, or update macOS.

**Is AlDente safe to use?**
The README says it uses low-level system functions to control charging. The authors say they take no responsibility for damage from its use. Read that section before you install.

**Does Top Frame use AlDente's code?**
No. Top Frame sets the limit through Apple's own control.

## Related pages

- [Mac battery charge limit](@/battery-charge-limit.md)
- [Keep your Mac awake](@/keep-mac-awake.md)
- [Top Frame compared with other apps](@/compare.md)
- [Mac temperature monitor](@/mac-temperature-monitor.md)
