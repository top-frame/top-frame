+++
title = "Top Frame press kit: facts, logos and screenshots"
description = "Facts, a short description, the app icon and screenshots for writing about Top Frame, the free open-source macOS menu bar app. Everything is free to use."
updated = 2026-12-31
template = "page.html"
[extra]
kind = "press"
short = "Press kit"
h1 = "Press kit"
llms_title = "Press kit"
llms_blurb = "facts, description, icon and screenshots"
llms_order = 16
+++

Top Frame is a free, open-source macOS menu bar app. This page has the facts, a short description, the icon and screenshots. Writing about Top Frame, adding it to a list or making a video? Use anything on this page. No permission needed, and no need to credit beyond the app's name and a link.

## In one sentence

Top Frame is a free, open-source Mac menu bar app for organizing icons, monitoring your Mac, testing the network and managing power, with idle RAM as low as 12 MB for the menu bar process.

## In one paragraph

Top Frame is a free, open-source (GPL-3.0-or-later) menu bar app for macOS 12 and later. It hides the menu bar icons you pick on macOS 27 (experimental), shows CPU, GPU, memory, disk, network, Wi-Fi, battery and temperatures in the menu bar, pings hosts and measures DNS and packet loss, keeps the Mac awake (including while an AI coding agent works), caps the battery charge and can act when the lid closes. The menu bar process is written in Rust with native AppKit status items; the dashboard is a separate process that only runs while it is open. There is no account and no telemetry. Windows and Linux have smaller preview builds.

## Facts

| Fact | Detail |
| --- | --- |
| Name | Top Frame (one word in the command line: `topframe`) |
| Price | Free |
| Version | [Latest stable release](https://github.com/top-frame/top-frame/releases/latest). 5.0 came out on 24 December 2026. |
| License | GPL-3.0-or-later |
| Platforms | macOS 12 and later, Apple silicon and Intel; Windows 10/11 and Linux x86_64 previews |
| Memory | As low as 12 MB RAM at idle with just the CPU item and the dashboard closed. [M3 Max test and method](https://github.com/top-frame/top-frame/blob/main/docs/RAM.md). |
| Built with | Rust, AppKit for the menu bar, Tauri for the dashboard |
| Privacy | No account, no telemetry; every outbound request is listed in the README |
| Install | Homebrew cask, DMG, or ZIP from GitHub Releases |
| Known limits | Icon hiding needs macOS 27 and uses a private API; the app is ad-hoc signed, not notarized |

Before you publish a number, check it against the [README](https://github.com/top-frame/top-frame#readme) and the [latest release](https://github.com/top-frame/top-frame/releases/latest): requirements and measurements change between versions.

## Images

- [App icon, 512 × 512 PNG](../icons/icon-512.png)
- [Link preview image, 1280 × 640 PNG](../images/social.png)
- [Dashboard, dark](../shots/wide-dark.webp) · [Overview, light](../shots/overview-light.webp) · [Overview, dark](../shots/overview-dark.webp)
- [Settings, light](../shots/settings-light.webp) · [Settings, dark](../shots/settings-dark.webp)
- [Network](../shots/network-dark.webp) · [Processes](../shots/processes-dark.webp) · [Tools](../shots/tools-dark.webp) · [Command palette](../shots/command-palette-dark.webp) · [Simple view](../shots/simple-dark.webp)

Screenshots use sample data. Please do not crop the app's own interface in a way that changes what a reading says.

## Fair comparisons

Top Frame is often compared with Bartender, Ice, iStat Menus, Stats and Amphetamine. The project keeps a [feature comparison](@/compare.md) that says where those apps do more. Please link it rather than calling any app a "killer".

## Contact

Questions and corrections go to [GitHub Issues](https://github.com/top-frame/top-frame/issues). Security reports go privately through [GitHub Security](https://github.com/top-frame/top-frame/security).
