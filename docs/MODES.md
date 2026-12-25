# Modes

A mode changes several things at once and puts them back when you leave it: what the menu bar shows, how
often Top Frame measures, which alerts come through, and whether the Mac stays awake. Your own settings are
not changed.

Choose one in the menu under **Modes**, in the dashboard under **Tools**, with the *next mode* shortcut
(Settings › Shortcuts), or with `topframe mode gaming|work|meeting|battery-saver|cooldown|off`.
`topframe mode status` shows what is active.

Power bank mode and an armed lid action come first: while one of them is active, the
mode waits.

| Mode | Menu bar | Monitoring | Other effects |
| --- | --- | --- | --- |
| Gaming | CPU, GPU, temperature | Reduced | Keeps the display on, hides other apps' windows, turns Low Power Mode off if the power helper is installed, and lets only battery and temperature alerts through |
| Work | Clock, timer, ping, CPU, memory, battery | Normal | Uses the normal alerts and keep-awake settings |
| Meeting | Clock | Reduced | Mutes alerts, keeps the display on, and hides other apps' menu bar icons on macOS 27 |
| Battery Saver | Clock, battery | Minimal | Reads the battery less often, pauses keep awake, and turns Low Power Mode on if the power helper is installed |
| Thermal Cooldown | Temperature, battery | Minimal | Pauses keep awake and lets only battery and temperature alerts through |

*Reduced* sends fewer pings and stops the DNS, public address and sign-in page checks. *Minimal* also stops
ping. Reduced monitoring is also used on Wi-Fi networks you marked as metered (Settings › Network), where updates and scheduled
speed tests wait too.

**Automatic modes.** Meeting (camera or microphone in use), Battery Saver and Thermal Cooldown can switch on by
themselves. **Your own rules** can switch on any mode: Gaming while a game runs, Work on the office Wi-Fi on weekdays, Battery Saver
below 30%. The first rule that fits wins, and its mode ends a few seconds after the rule does. Cooldown and Meeting come before
your rules, Battery Saver after them. All of this is off until you turn it on in Settings › Alerts, under *Automatic modes*. Top Frame tells you before it
switches. **Modes › Undo automatic switch** or `topframe mode undo` cancels it until the cause is gone.

**From a rule or a script.** An automation rule (Settings › Alerts) can switch a mode on or off when a reading crosses a limit, for example
Battery Saver below 30%. It then stays until you, another rule or `topframe mode off` changes it.

A web link can only choose the harmless ones: `topframe://mode?name=work` and `off`.
