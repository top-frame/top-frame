# Product

_Inferred from README, CHANGELOG and the code (no interview; the owner asked to proceed without questions). Correct anything wrong._

## Platform
web

## Stack
Showcase site: Zola (Rust static site generator), plain HTML/CSS, deployed to GitHub Pages. Product: Rust + Tauri 2, AppKit menu bar process, on-demand webview dashboard.

## Users
Mac power users and developers who run Dimble/Stats/PingBar-style menu bar utilities and care about memory, privacy and open source. Secondary: Windows and Linux users trying the 2.0 preview.

## Product Purpose
Top Frame is one tiny native menu bar app that replaces four: icon hiding (macOS 27), system stats (CPU, GPU, memory, disk, network, Wi-Fi, battery, temperatures), network health (ping, packet loss, DNS latency, speed test), and power tools (keep awake, charge limit, lid action).

## Positioning
Free, GPL-3.0, no account, no telemetry. ~19–22 MB idle, no web view at idle. Native Rust menu bar process; the dashboard is a separate process that exits when closed.

## Operating Context
Visitors arrive from GitHub, Homebrew or a link; they want to see what it does, trust it, and download the right file for their OS.

## Capabilities and Constraints
- Downloads per release: macOS universal dmg/zip, Windows setup.exe/msi, Linux deb/AppImage (`Top-Frame-<version>-…`). Homebrew cask `top-frame` in this repo.
- Not notarized (no paid Apple account): first open needs right-click → Open.
- Windows/Linux are previews: one tray icon, fewer features.
- Features: dashboard with Activity Rings and Simple view tiles, command palette (⌘K), menu bar folders and layouts, modes, plugins + gallery, local MCP bridge, themes, history (DVR), alerts, CLI `topframe`.

## Brand Commitments
Name "Top Frame". Logo at `ui/logo.png`. No invented benchmarks, customers or prices.

## Evidence on Hand
Real screenshots in `docs/screenshots/` (dashboard light/dark, command palette, network, settings). Menu bar strip images are placeholders.

## Product Principles
Small, honest, native. Every surface earns its memory.

## Accessibility & Inclusion
WCAG AA contrast, keyboard reachable, reduced motion respected.
