+++
title = "Keep a Mac awake with the lid closed, without a display"
description = "When a MacBook stays awake with its lid closed, when it does not, and how to keep it running on battery or without an external display. Free, with the risks."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Keep awake with the lid closed"
blurb = "With or without an external display, on power or on battery."
h1 = "How to keep a Mac awake with the lid closed"
llms_title = "Keep a Mac awake with the lid closed"
llms_blurb = "what macOS allows alone, closed-lid sessions without a display or on battery, and the heat risk"
llms_order = 6
+++

A MacBook stays awake with its lid closed only when power is connected, an external display is attached, and a keyboard and mouse are connected. Otherwise it sleeps. Top Frame's keep awake can hold it awake with the lid closed, on battery and without a display, within the limits you set.

## What macOS does by itself

With **power connected, an external display, and a keyboard and mouse**, a MacBook keeps running when you close it. Nothing to install.

Without a display or on battery it sleeps. `caffeinate` does not change that, and neither do apps that only use the same mechanism.

## With Top Frame

Top Frame is a free menu bar app. Its **Keep awake** also covers a closed lid, on battery and without a display.

1. [Install Top Frame](@/help.md#install).
2. Start **Keep awake** from the menu or the dashboard. Choose how long, or until you stop it.
3. The first time, macOS asks for your password. Top Frame installs a small helper that may switch sleep off and on. If you decline, keep awake still works with the lid open.
4. Close the lid.

Normal sleep comes back when the session ends, when you quit Top Frame, or if it crashes. The option is **Also with the lid closed** in **Settings › Keep awake**.

From the Terminal, `topframe awake 90` does the same for 90 minutes.

## Mind the heat and the battery

A closed Mac in a bag has no airflow. It can get hot and empty its battery.

- Set **End on low battery** and **End when the CPU is hotter than** in Settings › Keep awake.
- For a bag, use **Power bank mode**. It turns the screen off, switches to Low Power Mode, and stops at a battery level and a temperature. It is made for charging a phone from the Mac.
- On a desk, leave the lid open a little if the work is heavy.

## Without any app

`sudo pmset -a disablesleep 1` in the Terminal switches sleep off, and `sudo pmset -a disablesleep 0` switches it on again. It works, but nothing turns it back on for you. If you forget it, the Mac runs in your bag until the battery is empty. Top Frame's helper uses the same switch and resets it for you.

## If it still sleeps

- Is the session running? The menu shows the time left.
- Sessions that start by themselves, for example with an app, never ask for the password. Start one by hand once, or install the **Power helper** in **Settings › General**.
- A limit may have ended it: the battery level or the temperature.
