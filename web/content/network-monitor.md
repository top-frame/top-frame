+++
title = "Ping and network monitor for the Mac menu bar (free)"
description = "See ping, lost packets, DNS speed and outages in your Mac's menu bar, and find out whether slow internet is your Wi-Fi or your provider. Free and open source."
updated = 2026-12-22
template = "page.html"
[extra]
guide = "Watch your Mac"
short = "Ping and network monitor"
blurb = "Is it the Wi-Fi or the internet? Ping, loss, DNS and a speed test."
h1 = "A ping and network monitor for your menu bar"
next = ["wifi-vpn-menu-bar", "menu-bar-system-monitor", "cli"]
llms_title = "Ping and network monitor"
llms_blurb = "ping, loss, DNS speed, outage log, speed test"
llms_order = 5
+++

A call stutters. Is it the Wi-Fi, the internet connection or the other side? [Top Frame](@/_index.md) keeps the answer in the menu bar. It is free and needs no administrator rights.

{{ <shot name="network" alt="The Network tab: ping graphs, speed test and data usage" caption="The Network tab. Sample data." /> }}

## Find the weak spot

1. **Ping your router.** Add its address in **Settings › Network**. The dashboard shows the address.
2. Compare it with **1.1.1.1**, which is there from the start.
3. If the router answers slowly or not at all, the problem is your **Wi-Fi**. If the router is quick and 1.1.1.1 is not, it is the **internet connection**.

## What it shows

- **Ping** for up to four hosts, with lost packets, how much the time varies, and a grade. A host that ignores ping can be checked as `tcp:example.com:443` or `https://example.com/`.
- **DNS speed** for your server and three public ones, and a change of DNS server with one click.
- **Outages** with time and length, kept after a restart. Useful when you talk to your provider.
- **A warning** when a hotel or train network wants you to sign in first.
- **Data usage** per app and per day.

## A speed test that tells you more

It uses the `networkQuality` tool that comes with macOS. Besides download and upload it measures the **delay while the line is busy**. A fast line with a long delay still ruins calls. A fast line can use more than 1 GB for one test.

## What it sends

A ping every 2 seconds to 1.1.1.1 and 8.8.8.8, unless you choose other hosts, and a DNS question every 20 seconds. You can turn both off. [Every connection, listed](https://github.com/top-frame/top-frame#privacy)
