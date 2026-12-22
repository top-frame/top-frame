+++
title = "Wi-Fi signal strength and VPN status in the Mac menu bar (free)"
description = "See how strong your Mac's Wi-Fi really is, which channel it uses, and whether your traffic goes through the VPN, right in the menu bar. Free and open source."
updated = 2026-12-22
template = "page.html"
[extra]
guide = "Watch your Mac"
short = "Wi-Fi signal and VPN status"
blurb = "How good the Wi-Fi is, and whether the VPN is really in use."
h1 = "Wi-Fi signal and VPN status in your menu bar"
next = ["network-monitor", "menu-bar-system-monitor", "help"]
llms_title = "Wi-Fi signal and VPN status"
llms_blurb = "signal, channel, link speed, and whether traffic uses the VPN"
llms_order = 6
+++

The Wi-Fi symbol says that you are connected, not how well. [Top Frame](@/_index.md), a free menu bar app, shows both that and whether your VPN is really in use.

## Wi-Fi

Add **Wi-Fi** in **Settings › Menu bar**. The dashboard shows:

- **Signal** in dBm with a plain word for it. Around -50 is very good, -67 is fine for calls, below -75 is weak.
- **Noise, channel, band** (2.4, 5 or 6 GHz) and **link speed**.
- **Scan nearby networks** lists what else is on the air.

The network's name appears only after you allow **Location Services**. macOS ties the two together. Top Frame never reads where you are.

## VPN

Add **VPN** in the same place. It shows the connection your traffic really uses. A VPN app that is open but does not carry your traffic does not count.

It also shows how long it has been up and, looked up at `ipinfo.io` every 15 minutes while a VPN is connected, the city your traffic comes out. You can turn that off in **Settings › Network**.

## Get told when it changes

**Settings › Alerts** has a notification for a changed Wi-Fi network and one for a VPN that connects or drops. Both are off at first.
