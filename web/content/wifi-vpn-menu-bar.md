+++
title = "Wi-Fi signal and VPN status in the Mac menu bar"
description = "See Wi-Fi signal, noise, channel and link speed, and whether your VPN is up, in the Mac menu bar. Alerts when either changes. Free and open source."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Wi-Fi and VPN status"
blurb = "Signal, channel, link speed and whether the VPN is up."
h1 = "Wi-Fi signal and VPN status in your Mac menu bar"
llms_title = "Wi-Fi and VPN status"
llms_blurb = "signal, channel, link speed, VPN on the default route"
llms_order = 11
+++

Top Frame shows your Wi-Fi signal, noise, channel and link speed, and whether your VPN is on the default route, in the Mac menu bar. The Wi-Fi icon tells you that you are connected, not how well. Top Frame shows the numbers behind it, and whether your traffic is really going through the VPN you think is on.

## Wi-Fi

- **Signal and noise** in dBm, with a plain Weak, Fair or Good reading.
- **Link speed, channel and band** (2.4, 5 or 6 GHz).
- **The network name**, which macOS only shares after a one-time Location Services permission. Top Frame never reads your location.
- An optional **Wi-Fi network changed** notification under **Settings, Alerts**.

Add the **Wi-Fi** module under **Settings, Menu bar** to keep the signal next to the clock.

## VPN

- **Is it up?** The **VPN** module shows the tunnel that carries your default route, so a connected app that is not actually routing your traffic does not count.
- **Where it exits**: the exit IP and an approximate city and country, looked up every 15 minutes while a VPN is connected. You can switch the lookup off in Settings.
- **How long and how big**: how long the tunnel has carried the default route, and its MTU.
- An optional **VPN connected or disconnected** notification under **Settings, Alerts**.

## The rest of the network

The same app pings your hosts, measures packet loss, jitter and DNS speed, runs Apple's `networkQuality` speed test and counts data per app. See [the network monitor guide](@/network-monitor.md) for those.

Everything is read on your Mac. The only lookups that leave it are the ones listed in the README's privacy section, and there is no account and no telemetry.
