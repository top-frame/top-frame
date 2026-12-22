+++
title = "Free Stats alternative for Mac menu bar"
description = "Stats is a free, MIT-licensed macOS system monitor. Compare it with Top Frame, which adds ping, DNS, keep-awake and a charge limit. Checked 22 December 2026."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Stats alternative"
blurb = "Stats (MIT) for system monitoring, Top Frame (GPL-3.0) when you also want ping, keep-awake and a charge limit."
h1 = "A free Stats alternative for your Mac menu bar"
llms_title = "Free Stats alternative for Mac menu bar"
llms_blurb = "Stats (MIT, macOS 12+) compared with Top Frame: monitoring, ping and DNS, keep-awake, charge limit"
llms_order = 21
+++

Stats is a free, open-source system monitor for the menu bar. It is licensed under MIT and supports macOS 12 and later. Top Frame is also free and open source, and it shows CPU, GPU, memory, disk, network and temperatures too. Choose Top Frame if you also want ping, DNS, keep-awake and a charge limit in the same app. Stay with Stats if you want a monitor that has nothing else in it, or you prefer the MIT license.

Facts about Stats come from its repository, [exelban/stats](https://github.com/exelban/stats), and its README. Checked 22 December 2026.

## What Stats says about itself

- **License:** MIT. Top Frame is GPL-3.0-or-later, a stricter copyleft license. Both let you read and change the code.
- **Requirements:** macOS 12 (Monterey) and newer. The README says beta versions of macOS are not supported.
- **Latest release:** v3.1.5, published 20 December 2026. The repository was last updated on 22 December 2026.
- **macOS 26 menu bar permission:** the README says macOS 26 added a privacy control under System Settings › Menu Bar. An app must be allowed there to show menu bar items. If Stats runs with a module on and a widget enabled but no icon shows, this setting is the likely cause.
- **macOS widgets:** the README says communication with macOS widgets is off by default, because of a load problem in the system process that handles widgets. Turn on the **macOS widgets** option in Stats Settings if you use them.
- **Location Services:** macOS needs Location Services permission for Stats to read the Wi-Fi network name. Without it the name can show as Unknown, with no permission prompt.

Those are the README's own notes. They are useful even if you never install Top Frame, so keep them in mind when Stats behaves oddly.

## What Top Frame adds

Top Frame covers the same core monitoring: CPU, GPU, memory, disk, network, Wi-Fi, battery and temperatures in the menu bar, with a dashboard that opens when you need it. It adds three things Stats does not do:

- **Ping and DNS.** Latency, packet loss and DNS resolver timing to hosts you choose.
- **Keep awake.** Timers, triggers and a closed-lid session that works on battery.
- **Charge limit.** Holds the battery at 80 to 95 percent on macOS 26.4 and later, on a supported Mac laptop. This is macOS's own control, not a separate one.

Top Frame is not a complete replacement for every Stats module. Check the module list in Stats' README against what you use. For the memory and CPU numbers of Top Frame, with the method, see [the project's RAM notes](https://github.com/top-frame/top-frame/blob/main/docs/RAM.md).

## Which to choose

**Choose Stats** if you want a focused system monitor, you want the MIT license, or you already rely on its modules and settings.

**Choose Top Frame** if you want the monitor and also ping, DNS, keep-awake and a charge limit without installing four apps. Top Frame's monitor is not a line-for-line copy of Stats, so compare the readings you care about before you switch.

**Keep both** only if you need a module that one of them lacks. Two monitors show the same numbers twice and take up space in the menu bar.

## Questions

**Does Stats work on macOS 27?**
Its README says it supports macOS 12 and newer and does not support beta macOS. Check the release notes for the version you install.

**Why does Stats show no icon after an update?**
The README says macOS 26 requires the menu bar permission described above. Turn it on in System Settings › Menu Bar, then restart Stats if the icon is still missing.

**Does Top Frame show temperatures?**
Yes, CPU, GPU and battery temperatures and fan speeds. See [the temperature monitor guide](@/mac-temperature-monitor.md).

**Is Top Frame open source?**
Yes, under GPL-3.0-or-later. The repository and release files are public on GitHub.

## Related pages

- [Free iStat Menus and Stats alternative](@/istat-menus-alternative.md)
- [CPU, memory and network in the Mac menu bar](@/menu-bar-system-monitor.md)
- [Ping and network monitor](@/network-monitor.md)
- [Top Frame compared with other apps](@/compare.md)
