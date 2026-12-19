# Runtime modes

Modes apply while Top Frame runs. Choose one in the menu bar’s **Modes** submenu, in Dashboard
**Tools**, or with `topframe mode gaming|work|meeting|battery-saver|cooldown|off`. Use
`topframe mode status` to see the requested mode, the effective mode, and monitoring cost.

**Priority:** Power Bank mode, then an armed Lid Action, then a runtime mode, then the saved
settings. Power Bank and Lid Action defer the selected mode until their safety override clears.
Mode switches leave the saved menu bar config intact.

| Mode | Menu bar | Monitoring | Other effects |
| --- | --- | --- | --- |
| Gaming | CPU, GPU, temperature | Reduced | Keeps the display awake, hides other app windows, and asks the existing power helper to turn Low Power Mode off when present, and limits notifications to battery and thermal alerts |
| Work | Clock, timer, ping, CPU, memory, battery | Normal | Uses the normal alerts and keep-awake settings |
| Meeting | Clock | Reduced | Mutes alerts, keeps the display awake, and hides third-party menu bar items on compatible macOS versions |
| Battery Saver | Clock, battery | Minimal | Uses slower battery sampling, pauses keep-awake, and requests Low Power Mode through the existing helper |
| Cooldown | Temperature, battery | Minimal | Pauses keep-awake and limits notifications to battery and thermal alerts |

Reduced monitoring uses passive ping and stops the background DNS, public IP and captive-portal
probes. Minimal monitoring pauses ping. The app also uses reduced monitoring on saved metered
Wi-Fi networks and pauses automatic app updates and speed tests there.

Automatic Meeting, Battery Saver, and Cooldown triggers are opt-in in **Settings → Dashboard**.
The trigger warns before applying the switch. Choose **Modes → Undo automatic switch** or run
`topframe mode undo` to cancel the current trigger until it clears. The user can still select
a mode manually. The URL scheme accepts safe `topframe://mode?name=work` mode actions.
