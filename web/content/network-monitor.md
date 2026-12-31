+++
title = "Ping and network monitor for the Mac menu bar"
description = "See ping latency, packet loss, jitter and DNS speed in your Mac menu bar with Top Frame. Free, open source, no root needed. A PingBar-style monitor."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Ping and network monitor"
blurb = "Latency, packet loss, DNS speed and a speed test."
h1 = "A free ping and network monitor for the Mac menu bar"
llms_title = "Ping and network monitor"
llms_blurb = "latency, loss, DNS, speed test"
llms_order = 8
+++

Top Frame shows ping latency, packet loss and DNS speed in the Mac menu bar, for free and with no account. When a call stutters or a page hangs, the first question is whether it is the Wi-Fi, the internet line or the site. The numbers next to the clock answer that at a glance, and more detail is one click away.

## In the menu bar

- **Ping** monitoring for the hosts you choose (two by default), with **no root needed**. Hosts that drop ping can be checked with `tcp:host:443` instead.
- A **status dot**: the centre colour is latency, the ring is packet loss, with amber and red thresholds you set.
- Network up and down rates next to your other stats.

## In the dashboard

- Packet loss (passive or active), jitter, min, average and max, a quality grade and a sparkline with loss marks.
- **DNS latency** for the system resolver and the public resolvers 1.1.1.1, 8.8.8.8 and 9.9.9.9 when resolver probing is on.
- One-click **DNS presets** (Cloudflare, Google, Quad9, NextDNS, AdGuard, 114DNS, dnscrypt-proxy), custom servers and cache flush.
- **Captive portal** detection with an Open login button, and an **outage log** that survives restarts.
- A **speed test** using macOS's `networkQuality`: download and upload, latency under load, a bufferbloat grade and a verdict on whether the Wi-Fi link or the internet line is the bottleneck.
- **Per-app data usage** for today, 7 or 30 days, with CSV or JSON export.
- A **monthly data plan**: how much is used and left, where the month is heading, and a notice at 80% and at the limit. It counts all networks, or only phone hotspots and metered Wi-Fi. It sees what this Mac uses, not what the phone uses itself.
- Tools: port check, DNS lookup, Wake-on-LAN, the router and an active VPN.

## Compared with PingBar

Top Frame covers PingBar's features: latency and loss in the menu bar, the loss ring, sparkline, resolver list, DNS presets including dnscrypt-proxy, captive portal detection and HTTP probes of a URL. It adds jitter, a quality grade and resolver latency. The table is in the [full comparison](@/compare.md).

The difference is scope: Top Frame is also a system monitor, can hide menu bar icons on macOS 27, keeps the Mac awake and caps battery charge, all in one app. With a minimal layout and the dashboard closed, its menu bar process can idle with as little as 12 MB of RAM.

Top Frame is free, GPL-3.0, has no account and no telemetry, and needs macOS 12 or later.
