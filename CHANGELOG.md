# Changelog

Every release, newest first. **5.0 is the current line** (4.0 was skipped on purpose). 2.x held the first Windows and Linux builds; 1.x
is the macOS-only line (released at the time as 2.0.0–2.4.0 and renumbered), and everything before it is one
block of 0.x releases. **3.0.0 rolls every build from 2.3 to 2.6 into the one version to install, and adds no
features of its own.**

## 5.1.14

### Added

- **Hide icons** is enabled on new macOS 27 installs. Icons start visible, and upgrades keep your saved setting.
- **Menu bar preview** has a switch, on by default. **Filter apps** now works with lists of any size. Press Escape to clear it.

### Fixed

- Turning off **Hide menu bar icons** closes the Apps and System items editors until you turn it back on.
- The website keeps install text below the download buttons on desktop. Its version note uses a solid background on phones, and Android tablets get the mobile download instructions.

## 5.1.13

**Large-text layout and Windows startup are fixed.**

### Fixed

- **200% text in Settings.** Group headings now wrap in their own space instead of crossing into the card below.
- **Windows RPC startup.** A stale local endpoint file is replaced with the native atomic move operation before the tray opens its listener.

## 5.1.12

**A freeze is fixed.**

### Fixed

- **macOS could freeze Top Frame** when `topframe toggle`, `topframe bar`, `topframe settings` or a `topframe://`
  link opened a window: the app asked where its menu bar item was while holding the list of items that the main
  thread was waiting for.

## 5.1.11

**Putting an icon out of sight now switches hiding on.**

### Fixed

- **Hide icons.** With the switch off, moving an app or a macOS icon to Hidden or Always hidden did nothing. It now
  switches hiding on, in Settings and with `topframe move`. `topframe hide` switches it on too.
- **Dragging apps between the sections and into folders** follows the pointer smoothly, and the page scrolls when
  you drag to its top or bottom edge.
- The theme picker keeps the keyboard focus.

## 5.1.10

**Colour your menu bar, pick any colour off the screen, and let the lid action arm and disarm itself every day.**

### Added

- **Menu bar colour (macOS).** **Settings › Menu bar › Colour** draws a see-through colour over the menu bar: one
  colour or two that run into each other, five strengths, and an optional line underneath. Clicks go through it.
  **Turn red on trouble** colours it red while the internet is down or the battery is low and unplugged. Also
  `topframe tint RRGGBB [RRGGBB]` and `topframe tint off`.
- **Colour picker (macOS).** `topframe color`, the Mac toolbox, the command palette or a shortcut of your own open
  macOS's magnifier; the colour you click is copied as `#rrggbb`.
- **Settings › Lid action › Every day:** **Arm every day** at a local time (22:00 by default) and, optionally,
  **Disarm every day** at another time (07:00 by default), for example in the morning so closing the lid sleeps
  the Mac during the day. Arming needs the power helper installed and never asks for a password. A time the Mac
  slept through is skipped for arming, never armed late, as with Scheduled power; a disarm that was slept
  through still happens when the Mac wakes that day.
- `lid_status` reports `auto_at` and `auto_off_at` ("HH:MM" when set), and the lid report names both times.

### Fixed

- Command palette: **Shift+Enter** pins or unpins the highlighted command, so it can be done from the keyboard.

## 5.1.9

**The first open on a Mac waits a little less.**

### Changed

- **A first open of the dashboard or Settings waits a little less on a Mac.** The process that draws the page now starts while the window
  is still being set up: about 0.3 seconds less on an Apple silicon test Mac (from about 2.1 to 1.8), and 0.1 on an Intel one.

## 5.1.8

**The bar of hidden icons learns to type-to-find, and Windows and Linux gain sleep and media controls.**

### Added

- **Type to find an icon in the bar of hidden icons.** What you open most comes first.
- **A shortcut or `topframe bar` opens the bar** (Settings › Shortcuts, no keys by default).
- **Two more conditions: an app in front, and full screen.** Bring a hidden icon back, or switch the layout or the mode,
  only while one app is the one you are using, or while the app in front is full screen. They are with the other
  conditions under Settings › Hide icons and Settings › Alerts › Automatic modes.
- **Windows and Linux: sleep the computer** from the Power card, or when a timed keep-awake session or your AI agents are done.
- **Windows and Linux: now playing** with play, pause and skip: any player that offers the desktop controls on Linux
  (browsers, Spotify, VLC), and whatever Windows' own media controls show.
- **Linux: keep awake while an app is full screen**, on X11 with `xprop`. Wayland tells no other program.

### Changed

- **The bar of hidden icons is easier to find and set up:** "Chevron click" is at the top of Settings › Hide icons, search
  finds it under "floating bar" or "second bar", and it offers to allow Accessibility. The bar starts loading as the
  pointer reaches the chevron, unless "Keep the dashboard ready" is off.
- **The dashboard says what a few things are:** the health score is out of 100, the header reading says which host it
  pings, an unarmed lid action says what arming it does, the Network by app buttons are labelled "Sort by", the process
  menu says Terminate and Force quit instead of TERM and KILL, and Jitter, Packet loss, Pause and Quit explain
  themselves on hover.
- **Windows and Linux say "tray" where they said "menu bar",** and leave out sentences about things only macOS has.

### Fixed

- The bar of hidden icons wears your custom theme colours and follows the scheduled light and dark times.
- With "Reveal on hover" on, resting the pointer on the chevron no longer brings the icons back under it when a click
  there lists them in a menu or shows them in the bar.
- **With larger text, Settings holds together:** saved layouts keep their names on a line, boxes and menus stay inside
  their groups, and the Lid action and Scheduled power logs show each line whole.
- Linux: the graphics temperature shows with the `nouveau` and `radeon` drivers too.
- The Now playing buttons stay in place when the track's line changes.

## 5.1.7

**A bar of hidden icons, eight new plugins, traffic per app on Linux and a plainer Settings.**

### Added

- **Plugins for every day:** Public holidays, UV index and pollen, Earthquakes, Week number.
- **GitHub stars:** stars, forks, issues and the latest release of up to five repositories, with the stars that came in today.
- **macOS update:** says when a newer macOS is out and when Apple has stopped repairing yours.
- **A bar of hidden icons under the chevron.** Set Settings › Hide icons › Chevron click to "Shows them in a bar below":
  the menu bar stays as it is, and a small bar under the chevron shows the hidden icons. A click opens that icon's menu,
  a right click its right-click menu, and Always Hidden icons sit apart. Arrows and Return work, Escape closes it. It is
  off unless you pick it, and the menu is opened the same way as from the list (Accessibility).
- **Domain expiry and Electricity price:** days until your domain names need renewing, and the hourly market price of power in Germany
  or Austria with the cheapest three hours.
- **Linux: traffic per app.** The Network tab lists what each program is moving, keeps the optional 7-day history, and
  Data usage shows today's top apps. It needs `ss` (iproute2), which most distributions ship, and counts the TCP
  connections of your own programs: HTTP/3 and other users' traffic show as Other.

### Changed

- **Settings › Plugins shows your plugins first,** each with where it shows, how often it runs and whether it uses the network. The
  store follows, and the other ways to add a plugin are folded at the end.
- **Settings › General says what Performance, Silent and Battery do before you press one,** and highlights the one that is on.
- **Settings › Shortcuts offers “Default” only on a shortcut you changed,** and About says in plain words what the power helper is for.

### Fixed

- Tools › Startup no longer lists an item as off when you switched it on after it was installed switched off.
- Mute microphone now says it cannot when the microphone has no input volume, instead of reporting it as switched on.
- **A wide dashboard no longer has holes between cards** on the Network and Tools tabs: each card starts right under the one above it, and a
  card stays in its column while it grows.
- **Small tiles show the whole number.** In a narrow window or with larger text the line or bar sits beside the name, so a ping or a speed is
  no longer cut to "2…".
- **The buttons at the top of Tools no longer cover the first heading** in a wide window.
- The first hour of the weather forecast has room under the day's numbers.

### Changed

- **Plugins stay useful through a short outage.** News feed, Hacker News, Earthquakes and GitHub stars keep their last answer for up to
  six hours and say so, instead of showing "offline" right after your Mac wakes.
- **Disk activity** starts fewer programs on each of its runs.

## 5.1.6

**A display's minimal bar no longer shows the time.**

### Changed

- **Settings › Hide icons › Bar per display now shows CPU and memory only.** A display already set to the minimal bar loses the time once,
  with this update.

## 5.1.5

**Hidden icons stay hidden while their app starts another one.**

### Fixed

- A hidden icon no longer shows for a moment when its app starts another app that has an icon too.

## 5.1.4

**Settings and Tools put first what people use, rules watch more, and Windows and Linux stay awake during calls.**

### Added

- **Automation rules watch more:** GPU, swap, packet loss, download and upload speed, and how much of your data plan is used. A rule can
  also **switch the mode**, such as Battery Saver below 30%, or turn it off again. Two new templates show how.
- **Windows and Linux: keep awake during calls and while audio plays.** On Windows also while an app fills the screen, such as a presentation
  or a film. Meeting mode and rules that ask for a call work with it too. These switches used to be greyed out.

### Changed

- **Settings › Keep awake has a button to start and stop it, and says why it is on.** The common reasons to stay awake by itself come
  first, the others are folded, and the hours of the schedule show once it is on.
- **Settings › Battery shows the charge limit right under the charge.** Health over time, savings, time on the adapter and calibration
  are one line each until you open them.
- **Settings › Network lists what Top Frame looks up online in one place,** with who is asked. The details of a data plan show once
  you set one.
- **The form for a new rule** offers the charge limits, DNS services and modes to pick from. Before, a DNS name with a typo became Cloudflare.
  It starts each reading from a sensible number.
- **Settings › Appearance starts with light or dark, colour and text size,** and the themes follow. Settings › Dashboard lists only the
  numbers or cards of the style you use.
- **The Tools tab has a row at the top that jumps to its parts.** Mode says what each mode does, and the cards about AI agents
  show once an agent has run.
- **Settings opens faster from the dashboard.** It starts loading while the pointer rests on the Settings button, so the click only has to
  show it (from about 260 to 13 thousandths of a second in a Linux test). If no click comes within 8 seconds it frees its memory again.
- Every window shows 30 thousandths of a second earlier: it waited for a frame that a hidden window never draws.

### Fixed

- **Settings with the largest text in a small window:** words in buttons no longer break in the middle (“Re-mo-ve”), nothing runs out of
  its box, and the narrower margins leave more room for the text.
- **Hide icons:** in a small window each system item keeps its menu beside its name, and the × of every condition stands in one column
  instead of on a line of its own. Menus that are too short for their text end in “…”.
- **Windows and Linux:** Settings no longer lists shortcuts for hiding icons and Notification Center, the group about a full menu bar and
  the `topframe://` links, which do nothing there.
- **Tools:** a long name in Agent sessions and System insights is shown whole, with its value below it.
- Battery insights and Countdowns write dates the way your computer does.
- The Tools tab no longer ends with a “System insights” heading over nothing while the insights are off.
- Windows and Linux: Settings › Keep awake names the shortcut with the keys of a PC keyboard.

## 5.1.3

**The dashboard opens faster, modes follow your own rules, and Windows and Linux gain Wi-Fi.** Rules for modes are off until you add one.

### Added

- **Modes that switch on by your own rules:** Gaming while a game runs, Work on the office Wi-Fi on weekdays, Battery Saver below 30%. The
  first rule that fits wins, Top Frame tells you three seconds before it switches, and Undo cancels it. Settings › Alerts › Automatic modes.
- **Wi-Fi on Windows and Linux.** The Wi-Fi card (Customize on the Overview) shows the name, signal and channel, and lists nearby
  networks. Linux also shows the link speed and has the on/off switch. Alerts, rules and the keep-awake trigger for a network by name
  work with it. Windows asks for Location only if you press Scan; the card does without.
- **The tray icon can be a live number** on Windows and Linux: CPU load, memory in use or the battery level. It turns red at 90%, or at
  20% battery. Settings › Menu bar › Tray icon.
- **Linux: the readings you pick for the menu bar stand beside the tray icon**, on desktops that show a label there (GNOME with the
  AppIndicator extension, for example). Before, they showed up nowhere.

### Changed

- **The dashboard opens faster.** It starts loading while the pointer rests on its menu bar icon, so the click only has to show it. If no
  click comes within 8 seconds it frees its memory again. Settings › Dashboard › “Keep the dashboard ready after closing” set to Off turns
  this off too, and so do the modes that save power.
- **Settings › Hide icons starts with what you need first:** the switch, then the apps and system items to hide, then how the icons
  come back. The rest is folded into one line each, with a few words on what is inside, and opens by itself where something is set.
- **Permission messages on that page say what does not work and what to do.** The one for Input Monitoring shows only while hiding is
  on and hover, middle click or a click elsewhere needs it, and it goes once macOS allows it.

### Fixed

- **Disks have readable names on Windows and Linux.** Linux shows System, Backup or films instead of `/dev/nvme0n1p2`, leaves out the boot
  partitions and lists a disk that is mounted twice once. Windows adds the drive letter.
- **Linux: the Processes page lists programs, not their threads.** One browser could fill the whole memory list with rows of the same
  size. Names longer than 15 letters are shown whole.
- Settings and Customize no longer offer cards and modules that only a Mac can fill, such as Reminders, Focus and Time Machine,
  and the Menu bar page no longer warns that there is “no room”.
- A disk with a very long name no longer pushes its size out of the card.
- A camera, hotspot or countdown item with an icon or text of your own stays hidden while it has nothing to show.
- Time Machine keeps the date of the last backup while the backup disk is unplugged, so an old backup is still marked.
- With a data plan for metered networks, monitoring no longer stops for good after the Mac's clock was once set too far ahead.
- A layout that switches by itself does so within seconds, also in Battery Saver, where it took up to two minutes.
- Weather just below zero reads 0° instead of -0°, and the chevron says “1 icon hidden” for a single icon.
- **The smallest Settings window:** in Menu bar, the style menu and the icon field no longer cover a reading's name, and Remove, the
  arrows and the icon spacing choices stay inside their box.
- **The narrowest dashboard:** the tab names no longer touch the next tab, and health notes are shown whole, not cut off. With larger text,
  long names in Tools stay readable and the hints in the time fields fit.
- **Alerts:** a long text in Recent alerts no longer pushes out the alert's name, and each switch stays beside its name in a small window.
- **Network:** "No connection" and the sign-in notice go across the whole width of a wide dashboard, and a data plan of 1000 GB or more is
  counted in GB on both sides.
- **Largest text sizes:** system icons in the icon list line up with the others.
- **Speed test:** the card no longer says there are no results right under the result of the test you just ran.
- **Battery:** dates are written the way your Mac writes them and no longer break in two, Presets hides when there are none, and the
  buttons no longer touch the edge of their box.
- Accent colour: the picker starts at the accent in use instead of black, and the theme's own accent shows when it is selected.
- In a wide dashboard, the cards in Tools are no longer stretched to the height of the one beside them.
- Spacing and alignment in Folders & layouts, icon conditions, Countdowns, Backup, Quiet hours, Plugins, the details of a tile and the
  list of keyboard shortcuts.

## 5.1.2

**The menu bar changes with what you are doing, and many repairs.** Conditions and layouts are off until you add one, and Top Frame
reads only what they ask for. The Windows and Linux previews gain keep-awake triggers.

### Added

- **Any hidden icon can come back on conditions you pick:** on battery or on the charger, below a battery level, on a Wi-Fi network or
  on any other, with a VPN or an external display, while the camera or microphone is in use, while an app runs, or on set days and
  hours. Before, only Battery and Wi-Fi had such rules. Settings › Hide icons › Your own conditions. Needs macOS 27, as hiding does.
- **Layouts that switch by themselves.** Save the menu bar for work, for travel or for a presentation, and let the same conditions
  choose one. The first rule that fits wins; when none fits, your settings are back. Settings › Hide icons › Folders & layouts.
- **Use a layout with one click**, without changing your settings, or with `topframe snapshot use Work`. `topframe snapshot use auto` lets
  the rules choose again. Settings and `topframe status` say which layout is in use and why.
- **A monthly data plan.** Set the GB you have and the day it starts again. The Network tab shows what is used, what is left per
  day and where the month is heading, and a notice comes at 80% and at the limit. It counts every network, or only phone hotspots
  and the Wi-Fi you marked as metered. Settings › Network › Data plan. It is off until you set it.
- **Three plugins:** Service status (GitHub, Claude, Cloudflare, npm and more), Website check, and Exchange rates.
- **Windows and Linux: more keep-awake triggers work:** while an app runs, while an AI agent works and while an external display is connected. On Linux
  also while a Bluetooth device is connected. Until now they could be switched on and never did anything.
- **Linux lists the battery level of wireless mice, keyboards and other accessories** that report one to the system.
- **Windows and Linux: starting Top Frame a second time opens the dashboard.** Before, nothing happened.

### Changed

- **Settings › Alerts starts with one switch.** Turn alerts on and the choices for this Mac, the battery and the network open. Each limit has a
  switch of its own instead of “0 = off”, and automation rules read as sentences: “When CPU use is above 90% for 60 s: notify me”.
- **Plugin settings have names:** “Server” and “Port” with a line on what goes in, instead of `CHECK_HOST`. Saving them runs the plugin at
  once; before, a new setting could take six hours to show.
- **GitHub Actions counts every workflow of the newest commit.** One that passed could hide another that failed. It can also follow one branch.
- **Crypto price** shows up to eight coins of your choice, in your currency. **Certificate expiry** watches up to five servers, on any port.
- **JSON value** can send an access token, so it works with Home Assistant and other services that need one.
- **Daylight** works out the sun on your Mac and needs the network once, instead of 96 times a day. **Moon phase** is right to a few minutes; its
  dates could be off by half a day.
- **Docker** names containers that are failing, **Stocks** keeps the last prices while offline, a GitHub notification opens what it is about, and
  Server check takes a pasted web address.

### Fixed

- **App icons show in Settings › Hide icons again** when macOS is slow to draw them: Top Frame then takes the one inside the app
  instead of showing a letter. Settings no longer waits for the icons, which could take 5 seconds, and they are sharp on Retina displays.
- **The speed test card shows one result as text**, not as a solid blue block, and a week of hourly tests fits the card. The same goes for
  the battery, SSD, power and system history charts.
- **Dragging apps between Visible, Hidden and Always hidden:** the rows start at the left, only a section the app can move to lights up,
  and long names take two lines. Folders have a box each that lights up too, and apps that are not running show their real name.
- Clock and Control Center keep their small tile in the icon finder, the TLS certificate field looks like the others, a graph with one
  sample shows no lone dot, long host and interface names stay in their card, and buttons in Settings line up with their labels.
- **Alerts:** a second Wi-Fi sign-in page, or a second time your Mac slows down to cool off, is announced once the quiet time between
  repeats is over, not never. “Charger too weak” no longer counts the time the Mac slept.
- **Automation rules** with hours that cross midnight count the hours after it to the evening before.
- **Data usage** counts again after the clock was wrong in the future.
- **Wi-Fi sign-in pages** that answer with the status made for them (511) are recognised.
- VPN and Time Machine times are read in the hour that repeats when summer time ends.
- **App data limits:** a limit you raise after its alert warns again when it is reached.
- **Settings:** some choices, such as the side of the chevron, made every later save fail. Messages like “Battery totals reset” show again,
  and Reset section in Menu bar also resets the menu order and the items shown only while active.
- **Displays above each other:** opening an icon picks the one on the display you use, and a click on the upper menu bar no longer opens Notification Center.
- **Keep every icon on a display** works at once for the display you are using.
- **Bluetooth batteries** show in languages that write a space before the percent sign, and one failed reading no longer empties the list.
- **Windows: a click on the tray icon opened the dashboard below the bottom taskbar, off the screen.** It now opens above the icon.
- **Linux without a tray (GNOME without the extension): the dashboard did not open at launch**, so the app seemed not to start.
- **Windows and Linux: the tray menu and Settings offer only what works there.** Lid action, scheduled power, power bank mode and the closed-lid switch are gone.
- Windows and Linux: the “Portable build” note can be put away with **Got it**, and texts and notices no longer call the computer a Mac.
- Plugin rows that need attention are red on the dashboard, as their descriptions said.
- **Security:** addresses and tokens a plugin uses no longer show up in the list of running processes.
- **Security:** a plugin that may read your recordings can no longer read your settings, which can hold webhook secrets. A
  `topframe://awake` link never brings up the password dialog.

### Good to know

- An icon or a layout goes away a few seconds after its condition ends, so a short drop of Wi-Fi changes nothing.
- Hours past midnight belong to the day they started on: Friday 23:00 to 06:00 lasts until Saturday morning.
- The data plan counts what this Mac moves while Top Frame runs. What the phone uses itself is not in it.
- macOS tells the name of a Wi-Fi network only with Location Services. Top Frame asks once, when a condition first names one.

## 5.1.1

**Settings that are easier to find, and repairs to the dashboard and the plugins.** No new background work.

### Added

- Settings › Menu bar names the modules macOS left off a full bar, and estimates whether yours fit.
- **Increase Contrast works in every theme:** stronger secondary text, and an edge around cards, buttons, fields and switches.
- **Settings with VoiceOver and the keyboard:** it says which section is open and how many match a search, and the first Tab stop
  jumps past the sidebar.

### Changed

- **Settings › Menu bar is much shorter.** It starts with what is in your menu bar, everything else is one click to add, and the options
  for countdowns, weather, Bluetooth and the right-click menu stay folded until you open them. The Icon boxes are under Show advanced settings.
- **Settings search understands everyday words.** “Start at login”, “bigger text”, “stop charging at 80”, “prevent sleep” or “wifi” now find
  their setting, the section about it comes first, and Battery, Lid action and Scheduled power are found by what they do.
- **The command palette (⌘K) leads to the right Settings section** for the same words, and opens Power bank and Scheduled power too.
- **The welcome page is a short setup:** pick the readings for your menu bar, switch on Launch at login, and go on from there.

### Fixed

- **The dashboard opens again on macOS 12.0 to 12.2**, where Settings stayed empty. On macOS 12 and 13.0 cards, buttons and meters
  have their colours back, and on macOS 12.0 to 12.2 keyboard focus is visible.
- **Larger text no longer runs out of its card** at 110% and 125%.
- **Plugins:** Crypto keeps the last prices when CoinGecko does not answer. Stocks, Daylight, GitHub CI and GitHub notifications say they
  are offline instead of showing an empty or wrong row. Docker says when it cannot read the answer. Charging no longer blames
  macOS on a Mac without a battery. JSON value shows a `null` as `null`.
- **Plugins:** quotes and line breaks in a token, an address or an answer can no longer change the request or add rows.
- **Traceroute** keeps its final result, and asks for progress once at a time.
- The countdown card shows the nearest date, and a new countdown is ready to type in.
- The ranked list of menu bar modules follows as soon as you add or remove one.
- Error messages in Rules and the sound card go away once the next try works, and a dismissed notice in Settings stays away.
- **Linux:** keep awake no longer ends at once when GNOME's tool is installed but GNOME is not running.

## 5.1.0

**What Dimble can do with menu bar icons, Top Frame now does too**, in its own code. All of it is under Settings › Hide icons
and Settings › Menu bar. Nothing new runs in the background unless you switch on something that needs it.

### Added

- **⌥⌘K opens an icon's real menu**, hidden or not: type a few letters, press Return. It knows short names (bt, wifi, cc),
  puts what you open most first, and each icon can get a name and a keyboard shortcut of its own.
- **The hidden icons in a menu under the chevron**, if you prefer that to icons sliding back into the bar. A click opens the
  icon's menu; Always Hidden sits in a submenu.
- **Hidden until it matters:** Battery comes back when it runs low, Wi-Fi when it drops, and each hides again after.
- **Live Activities stay on the menu bar.** macOS takes them off while one of its own items, such as the clock, is hidden. Those items now come back
  for as long as an activity runs.
- **Per display:** a display can show every icon while the pointer is on it.
- **Order:** put real icons in the order you like, from Settings or with `topframe move Tailscale after Wi-Fi`.
- **New items for your menu bar:** Siri, Quick Note, media keys, Notification Center, your Shortcuts by folder, and switching
  to another account. Focus, Time Machine, Timer, Keep awake and VPN can leave the bar while nothing is going on.
- **Reveal:** ⌥-click the chevron, double-click empty space or press a shortcut for Always Hidden alone. Notification Center
  opens with a click where the clock was, or with a shortcut.
- **Looks:** three more chevron styles (wide, dot, small dot), the chevron at the right end, icon spacing from 1 to 28 px.
- **The right-click menu** opens on every item, not only the first, and you choose its order.
- **Thirteen actions in the Shortcuts app:** show or hide icons, show or open one, move one, get and set the layout, add or
  remove a separator, search, and more. macOS starts them with the first shortcut that uses one. After that a
  helper of about 4 MB waits for the next one, without using the processor.
- **Commands and links:** `open-icon`, `show-icon`, `icons`, `notification-center`, `reveal-always`, `reveal-on`,
  `move … before|after …`, and `separator add after …`.

### Fixed

- On macOS 26 every reading of the memory left an error in macOS's own log. Top Frame now asks only for the numbers it shows.

### Good to know

- Opening menus, moving icons and Notification Center need **Accessibility**, because Top Frame clicks for you. It asks when you
  first use one of them. Everything else works without.
- Measured on macOS 27, it takes no more CPU than before, 14 instead of 13 MB with nothing hidden. Only while one of macOS's own
  items is hidden, a helper of about 7 MB listens for Live Activities. Settings › Hide icons turns that off.
- macOS moves icons itself at times, after an update for example. Top Frame does not put them back in your order on its own.
- Not taken over: Dimble's sliding and fading animations. They are pictures drawn over the menu bar, need Screen Recording,
  and cost graphics power on every reveal.

## 5.0.6

**Hiding one icon hides that icon and nothing else.** Hiding was measured again on a real macOS 27 menu bar, next to how
Dimble does it, and three things were wrong.

### Fixed

- **Hiding the clock no longer takes CPU, RAM and the rest of Top Frame along.** macOS did that to every copy that runs from
  outside the Applications folder. Such a copy now leaves the clock alone and offers to move itself to Applications. One
  click, and it opens again with the clock hidden and its own icons in place.
- **A pick never takes other icons along.** macOS wants your permission before an app may switch off single icons. Until now
  that meant Full Disk Access, and without it other icons went as well. Now it is one click: Top Frame opens a window, you
  click **Allow**. Until then a pick that would take others along stays visible, and Settings says so.
- **No more flashing.** Each change to what is hidden showed every hidden icon for half a second, and adding a module or a
  plugin showed them for about three. Now only the icon you change moves.
- Hiding starts right after Top Frame does, not three seconds later, and waits for all of its icons instead of the first.
- An icon that macOS can only hide together with others stays, and Settings names it.

### Good to know

- After an update macOS can forget the permission. Top Frame then asks again, and icons you picked show until you allow it.
- Hiding one of macOS's own items, such as the clock, still takes along Focus, AirDrop and other apps that run from outside
  the Applications folder. macOS offers no way around that. Settings names those apps.

## 5.0.5

- **Readable on a dark menu bar:** a coloured part, such as the ping status dot or an emoji icon, made the text and charts
  next to it black. That happened with **One combined item**, and it hid them on a dark menu bar. They are white there
  now, and follow the menu bar when it changes between light and dark.

## 5.0.4

**Hiding one icon no longer empties the menu bar.** Two things took the other icons away. Settings from before 2.1 could
stay on "hide every app that is not in Visible": that is fixed for everyone. And macOS 27 hides apps that run from outside
the Applications folder along with anything else. If you give Top Frame **Full Disk Access**, each app you pick goes by its
own switch, the one under System Settings › Menu Bar, and nothing else goes with it.

### Fixed

- Settings from before 2.1 hid every other app at the first pick. If you have a Visible list and also apps in Hidden, or
  hiding is off, **Keep other apps visible** is switched on once, with a notice. You can switch it off again.
- **With Full Disk Access, the other icons stay,** wherever their apps run from. So do Focus, AirDrop and a running timer.
  Nothing blinks when you reveal, hide or move an app, and Always hidden icons no longer flash on a reveal.
- Picking an icon after **Reveal all** hides it. It used to do nothing.
- An Always hidden system item, such as the clock, no longer comes back with a normal reveal.
- Meeting mode keeps the clock, as it says. It kept the battery instead. The other icons also no longer come back in the
  middle of a meeting when the menu bar item of a plugin appears, or when you use "Show …" in the menu.
- **Battery on macOS 27:** the temperature of the battery is read again, so the wear estimate uses it and charging
  pauses for a hot battery. Exact cycle counts are no longer marked as estimated.
- **Keep awake:** switching it off holds, also while a trigger such as "on the power adapter" is true. It used to come
  back at once after a session you had started yourself. Leaving Battery Saver no longer cuts a newer session short.
- **Lid action:** the action no longer runs when the lid closes just after its arm timer ended.
- **Battery Saver and Cooldown:** no more false "VPN disconnected" notices, and alerts and rules no longer act on the
  last ping results from before the mode.
- **Weekly summary:** changing its day or time, or switching it back on, no longer sends one at once.
- **Settings:** text you were still typing is saved when the window closes. A webhook address or DNS server that cannot
  be used is refused with a reason instead of "Saved". Recording a shortcut ends when you leave the page, so it can no
  longer swallow your typing or clear a shortcut. The sidebar ends a search. Celsius or Fahrenheit applies at once.
- A built-in theme replaces the colours of a theme you had installed.
- Active connections show their state, such as LISTEN. Menus show the `&` in names such as AT&T.
- The health check counts all connection drops of the day, not five at most. "Cycles left" stops at zero, sleep no
  longer counts as time slowed down by heat, and the load gauge is right on Intel Macs.
- The JSON and RSS plugins accept addresses with `[ ]` and `{ }`.
- **Linux (GNOME):** keep awake no longer leaves a `sleep` process behind.

### Security

- A plugin with the "data" permission can no longer read the scratchpad or a damaged clipboard history.

### Performance

- While system history records, the connection to the fan and power sensors stays open instead of being opened again
  every ten seconds. The date in the menu bar is worked out once a day instead of on every update.
- Power bank mode no longer freezes the menu bar for up to two seconds when switched from the menu.

### New

- **Settings › Hide icons says what is going on:** when hiding is off, when every other app hides too, which icons macOS
  takes along and how to keep them, and when macOS refuses to hide.
- Hiding is now tested on a real macOS 27 menu bar, with the app itself and screenshots.

### Known limits

- **Without Full Disk Access**, macOS still takes away Focus, AirDrop and apps that run from outside the Applications
  folder while anything is hidden. Settings names those apps. Moving them to the Applications folder helps as well.
- macOS can forget the Full Disk Access when Top Frame updates. A notice tells you; switch it off and on again then.
- The beta of macOS 27.4 reportedly refuses the way that works without Full Disk Access. Settings says so if it does.
- Hiding one of **macOS's own items**, or switching **Keep other apps visible** off, takes other icons along in any case.
  The same goes for an app that shares its switch with another one: macOS does that when one app starts the other
  directly, as a terminal or a coding agent does.
- A picked app can show its icon for a few seconds when it starts.
- The switches are macOS's own, so Top Frame puts them back when it quits. If it crashes, that happens the next time it
  starts. You can also do it yourself under System Settings › Menu Bar.

## 5.0.3

- **Squircles everywhere:** cards, buttons, switches, fields, sheets, icons and the dashboard window itself have the
  smooth corners of a Mac app icon instead of quarter circles. So do the boxes in the menu bar modules, the plugin
  previews and the whole website. Sizes and positions stay as they were; dots and rings stay round.
- In the dashboard and Settings this needs a macOS whose web engine can draw them (Safari 27.3 or newer). On an older
  one the corners inside the window stay round, as before.

## 5.0.2

- **Large text:** with the text size at 150 % or 200 %, nothing sticks out of its card or the window any more, in the
  dashboard and in Settings. Rows that sit side by side at 100 % wrap or stack instead. Tools also fits a narrow
  window at 125 %.
- **At any text size:** the CPU card fits all cores of an Ultra chip, full IPv6 addresses go on below instead of
  running past the Addresses card, and the details behind the Ping tile show each server's name and its packet loss.

## 5.0.1

**Switching tabs and scrolling are smoother, and the dashboard now looks like Settings: flat boxes, plain icons,
one accent colour and one set of text sizes.**

### Faster

- **Scrolling:** every box, button and switch had soft shadows, and the processor blurred them again for each new
  strip of the page. They are flat now. Measured on two virtual Macs against 5.0.0: with an Intel chip and a 60 Hz
  screen a median of 56 frames a second instead of 46, and with Apple silicon and 120 Hz no run below 60 any more.
- **Overview, Network, Processes and Tools:** the page you pick is there at once, and the one you leave fades out
  over it in about an eighth of a second. Before, the new page slid in while it was still being drawn. The
  sections of Settings change the same way. With Reduce Motion, or with motion off, they simply switch.
- **New readings wait while you scroll** and follow as soon as you stop, after 1.5 seconds at the latest.
- **Processes** shows its cards from the first click, not an empty page until the first sample is in.
- The list of menu bar apps and the switches in Tools are only drawn again when something in them changed.

### Changed

- **Less colour.** Icons are plain lines instead of coloured badges. Graphs, rings and what is selected use the
  accent colour, and green, amber and red are kept for a state: fine, worth a look, a problem.
- **Text** has the same few sizes and weights everywhere, in the dashboard and in Settings.
- **Themes** are one short list of ten colours each. Secondary text and state words now have a contrast of at least
  4.5:1 in every theme, so a few colours moved a little. The theme cards show the page, a bar and the accent.
  Custom themes still apply; colours the app no longer draws are ignored.

### Fixed

- A section of Settings that you picked right after clearing the search was drawn a second time a moment later.
- With Reduce Motion on, every change still started a very short, invisible animation on each part of the page it
  touched. Nothing is animated now, and a change shows at once.

## 5.0.0

**The biggest update yet: new menu bar modules, two insight packs (battery and system), automation with
conditions and outgoing webhooks, 35 bundled plugins with a plugin gallery, and a long list of bug fixes and
hardening.** Everything is local-first and opt-in: nothing starts sampling, notifying or sending until you
switch it on.

### Fixed since beta.15

- **DNS benchmark works again**, and so do the names behind IP addresses: every question the app sent was
  malformed, so no server answered.
- **Keep awake:** a session you start in Battery Saver or Cooldown mode ends on time and at its battery and
  heat limits. Before, it could keep a Mac with a closed lid awake until the battery was empty.
- **Scheduled shutdown and restart** are no longer skipped when readings are updated only once a minute.
- **Automation rules** fire when readings are updated less often than every 30 seconds.
- **Copying** text with accents, emoji or "·" no longer garbles it when the app was started from Finder or at login.
- **Plugins with the "data" permission** can no longer read other plugins' saved keys, the clipboard history or
  the MCP token. Moving a plugin while it runs sticks.
- **Hiding icons** from the dashboard, or after a settings change, uses the layout of the current displays.
- **Power bank mode** no longer switches itself off while it starts, and always puts Low Power Mode back.
- **A click at the very top edge of the screen** counts as a click in the menu bar.
- **Recordings** hold the real disk read and write rates again, not 0. The 24-hour power chart shows all
  24 hours, not the last 20 minutes.
- **Overnight drain** is right between midnight and 07:00, and temperatures are at most about ten seconds older
  than the reading they come with.
- **Alerts:** a notice from the evening no longer shows up after a night's sleep, and headphones that are low do not
  alert again each time the dashboard opens.
- **Network:** "Last 30 days" includes today, traffic from hours when the Network tab was closed is no longer booked in
  the minute it opens, and "other" is one row.
- **Agents:** the peak processor use no longer jumps to thousands of percent when a build ends.
- **Themes:** an installed gallery theme no longer comes back after you chose another one or reset the section.
  Tab stays inside the "More themes" sheet.
- A shortcut pressed at the moment shortcuts are saved can no longer freeze the app, long decimals are
  rounded, and the weather finds `Washington, DC`.

### Faster since beta.15

- With the dashboard open on the charger, no program is started every ten seconds to rank battery use that
  is not counted there.
- While recording, the sensor and graphics lists are kept instead of being built again every ten seconds.

### New in beta.15

- **Phone hotspot statistics, built in and on by default.** A new menu-bar module (`hotspot`) appears
  only while the Mac's internet goes through an iPhone or iPad Personal Hotspot (Wi-Fi or USB; the
  `172.20.10.2–14` address Apple's hotspot hands out). It shows the data used on the hotspot, the live
  download/upload speed, how long it has been connected, and the menu bar tooltip adds the Wi-Fi
  signal, link rate, channel and the Mac's average battery drain while on it. The dashboard gets a
  **Phone hotspot** card with the same readings and the battery drain in watts and %/h. Older
  settings files get the module once (schema 4); it can be unticked like any other module.
- **New bundled plugin: Charging a device** (35 in all). A dashboard plugin that shows when the Mac
  is charging a phone or other USB-C device: total watts, per-port volts and amps, the device's
  reported battery level and capacities when it reports them over USB Power Delivery, and what that
  costs the Mac's own battery (state, drain in W and %/h, time left). It says `Nothing charging` when no port is outputting
  power, and `Charging not reported` when the Mac exposes no USB-PD state.
- **Dashboard plugin output.** The Overview's optional Plugins card now shows a dashboard plugin's
  latest rows (up to eight) under its name — the same preview the Settings plugin list has — so a
  plugin like Charging a device reads its readings right on the Overview.

### Faster in beta.15

- **The menu bar process waits for no other program.** Bluetooth batteries and the volume of HDMI and
  DisplayPort outputs are read on the side, and the way to the internet is looked up without starting
  a program every minute. While no window is open, the apps that use the battery are ranked every
  30 seconds instead of every 10, and Time Machine is asked for its newest backup every half hour and
  after a backup, not every few minutes.
- **Less waking up.** The clipboard history looks at a counter instead of copying the clipboard every
  time, plugins sleep until the next one is due, and a status item is only touched when it has something
  new to show.
- **Saves are gentler.** On a Mac, a small save no longer empties the drive's cache; it still survives a
  crash or a power cut.
- **The dashboard redraws only what changed**: cards, process rows, the plugin list and the battery page.
  Settings and Tools draw the icons of the running apps on the side.
- **Battery plus** reads only what was recorded since its last run. With two full days of history a run
  took seconds of processor time, every minute; now it takes about a tenth of a second.

### Fixed in beta.15

**Dashboard and Settings**

- **An update no longer gets in your way.** A click, the keyboard focus and an open "More" panel survive
  new readings, a folder scan on the Disk card stays, and lists no longer jump while the mouse button
  is down.
- **Settings are no longer overwritten.** An open Settings window takes over what the menu bar, the
  command line or the app itself changed before it saves its own copy.
- **Recording is switched on in Settings › System history**, where the guides and plugins send you. The
  page also says when recording is off, instead of only that there is no history.
- **Escape closes the open sheet**, not the whole window. "Keyboard shortcuts" in the command palette
  opens, and selecting text in a dialog no longer closes it.
- **Details for every card.** The pop-out covers all of them and stays live, and a click on a menu bar
  item always lands on its details. Dragging a tile no longer opens it.
- The **Battery insights** card appears again, a changed output or mute shows at once, and "Back on in
  25 min" is still there when the dashboard is opened again after switching Wi-Fi off for a while.
- **Settings pages:** power bank limits can be set while the mode is off, the days and the repeat of a
  schedule agree, mistakes in a rule are shown, metered Wi-Fi names can be entered, and resetting a row
  or a section resets all of it and keeps your place.
- **Scratchpad:** typing before the saved note was read can no longer replace it.
- **Speed test:** "Clear history" also clears the saved results.
- The "Settings › Battery" link in the Battery card looks like a link again, not like a button, and
  status chips have their colors back.

**Menu bar**

- **No more freezes** when two things touch the menu bar at once: opening Settings › Menu bar, muting a
  module or switching power bank mode while the dashboard is open, or a profile that waits for a password.
  An app icon that macOS never delivers no longer stops Top Frame either: it takes the one inside the app.
- An item that was hidden and comes back shows its picture right away, and one that shows a paused
  reading says so.
- Icon names can be as long as Apple's, any single emoji works as an icon, and `topframe doctor` is right
  about how many items fit.

**Power and keep awake**

- **"Pause for an hour" ends after an hour**, also when the Mac slept or restarted in between. Pausing no
  longer keeps the Mac awake after a session ended.
- **Low Power Mode** can be switched and put back on Macs that also have a High Power Mode, and a second
  timer no longer leaves it on for good.
- **Keep awake:** the old session goes on when a new one cannot start, and the screen stays on when a
  call begins during a download.
- **Lock** works on current macOS, and *Also copy screenshots to the clipboard* saves the file as well.
- The charging presets do what their names say, and the battery totals of the last minutes are kept when
  you quit.
- No more "Scheduled power skipped" for a schedule that was only just switched on.

**Network**

- **VPNs:** macOS's own IKEv2 and L2TP connections count, a VPN that is connecting stays in the list, and
  tunnels such as WireGuard's are seen when they leave the old route in place.
- **TLS expiry** works again; every check failed. The port check tries all addresses of a host, app names
  with spaces are shown right, and names that were not found because the network was down are asked again.
- "Open login" works on more captive portals, and *Slower probes on battery* takes effect at once.

**Calendar, Focus, weather, clipboard and agents**

- **Focus** is recognised on current macOS, with the name you gave it, also when it comes on by schedule.
- A reminder without a time is due all day, not at midnight, and an all-day event is no longer your next
  meeting.
- **Weather** finds `Austin, TX` and `Berlin, DE`, shows the next hours past midnight, and is read again
  after sleep, after a failure and when you change the place.
- **Clipboard history:** Copy and Pin use the entry you clicked, also when something new was copied
  meanwhile. Entries over 256 KB are left out.
- **Claude Code** from its own installer is recognised as an agent.

**Plugins**

- **Homebrew updates** learned about only half of the formulae when many were installed.
- **News feed** reads older text encodings, **JSON value** hides a name and password in the address and
  takes `items[0].name`, **Server check** gives up before it is paused for being slow, **Ask My Mac** keeps
  the API key out of the process list, and **Battery plus** counts today by your clock.
- **Firewall** works on macOS 12, **GPU load** on Intel Macs, where **Chip and cores** now also fits the menu
  bar, and the core groups have the names macOS gives them (Super and Performance on M5 Pro and M5 Max), in
  the app too.
- The memory shown for a plugin is measured again, on an Apple silicon Mac: Homebrew updates needs about 11 MB
  a run, not 297.
- A switched or updated plugin shows at once, and an update that was cut short is put right at the next
  start.

**Windows and Linux**

- **Notifications, links, Copy, the update check, webhooks and rule commands work**, and no console window
  flashes up on Windows.
- **Quit works** while a keep-awake session or a timer runs.
- Process memory, the memory split and the VPN are shown, as is the system disk on Windows. On Linux two
  batteries count together, time left is worked out when the driver does not give it, and a wireless
  mouse is no longer taken for the laptop's battery.
- Cards, settings and commands that need macOS are hidden, shortcuts use Ctrl, and an update opens the
  download page.

**Everything else**

- `barwatch://` links from older versions work, and no link can switch on power bank mode or install the
  power helper.
- A mistyped command such as `topframe pomodoro x` is an error instead of starting something.
- The app is reachable again after a clean-up app emptied the temporary folder.
- **Website:** links in the header no longer run into each other on small windows and tablets, and the
  guides match the app.
- **For plugin authors:** `plugin-lint.sh` applies the app's limits, and shows the rows and the memory a run
  needs.

### Changed in beta.14

- **Moving through the app is smooth.** Switching tabs, opening a Settings section and the command
  palette are now one short fade (about 0.2 seconds) instead of several animations on top of each
  other that ran for up to 0.9 seconds. The system draws that motion, so it keeps moving while the
  app is busy and in Low Power Mode, and a switch takes about half the processor time or less.
- **Calmer controls.** Tiles no longer lift under the pointer and icons no longer pop. Rings and bars
  show a new value at once instead of redrawing for most of every second.
- **ProMotion displays** draw drags and other motion at their full rate.

### Fixed in beta.14

- **Windows open with everything in place.** The dashboard and Settings used to appear a moment
  before their content, which then jumped in.
- **Scrolling no longer jumps** in the dashboard and Settings.
- **Website:** five new guides (Ice, Stats, AlDente and Amphetamine alternatives, and icons hidden by
  the notch), and answers come first on the older ones.

### New in beta.13

- **A first look at Top Frame 2, on the website.** [Four concepts you can play with](https://top-frame.github.io/top-frame/top-frame-2/):
  drag through a sample day, ask what happened, test a rule against that day, and pause coding agents
  at a temperature limit. They are ideas with made-up data, not features of 5.0. Settings › About has
  a link to the page.
- **The 5.0 page has a new scroll scene:** big letters drop into a heap, where you can grab
  and throw them, then fly up and arrange themselves into a macOS menu bar.

### Fixed in beta.13

- **Switching tabs looks right again.** The highlight behind Overview, Network, Processes and Tools
  shot past its tab, and out of the bar on the way to Tools, before it came back.
- **Website:** the 5.0 showcase loads about a quarter of the data and scrolls without dropped frames;
  the home page loads less and runs no script while you scroll. When the countdown ends, the
  site says 5.0 is out only once it really is.

### Changed in beta.12

- **"Shut down when the lid closes" is off until you switch it on.** Betas 9 to 11 armed the lid
  action at every launch for everyone. The first start of beta.12 switches *Settings › Lid action ▸
  Arm again every time Top Frame starts* off once; switch it on again if you want it. Installing the
  power helper no longer arms anything.
- **Small graphs in the Simple view.** CPU, memory, GPU, ping and network tiles show their recent
  history, disk and battery how full they are. The Detailed view is unchanged.
- **Quick actions say what they are doing:** Off, Shown, 25 min, or your last speed test.
- **Shorter texts in Settings.** Same sections, order, names and switches.
- **Clearer plugin names, and an Update button** for an installed plugin when Top Frame ships a newer
  copy. If the new copy asks for a permission the old one did not have, it stays off until you
  switch it on.
- **Plugin settings that are not secret** (a city, a host) are readable in Settings.

### Fixed in beta.12

- **Less work while nobody looks.** Nothing is drawn while the display sleeps or the screen is
  locked, DNS is measured only while you view it, and per-app network use only from the Network tab.
- **Network tab:** cards no longer rebuild every second, which restarted their icons and dropped the
  keyboard focus.
- **Per-app network use counts HTTP/3** (QUIC) traffic.
- **Smart charging:** holding a hot battery no longer cancels a planned top-up.
- **Webhook addresses** with `&`, brackets and `$`, up to 2048 characters, are accepted (Teams and
  Power Automate need them).
- **Several bundled plugins** that could never show a value on current macOS work again.
- **Damaged files are kept.** An unreadable history, rules, schedule or speed file is put aside
  instead of being overwritten.
- **The beta channel** always offers the highest version.
- **⌘K** works again right after closing it; Settings rows no longer squeeze their text.
- **Website:** the live demo works on phones, pages no longer scroll sideways and load less data; new
  help page and three guides.

### Fixed in beta.10

- **The Plugins switches on the dashboard work.** Settings › Plugins ▸ *Plugins on the Overview* /
  *Plugins in the Tools tab* were web-storage preferences, and every window has its own copy: the
  switch reached the Settings window only, never a dashboard that was already open. Both are
  settings now, so flipping one shows the plugin card (or tools rows) on the next refresh.
- **Menu bar items appear when macOS starts the app for you.** Started by LaunchServices
  (`open -a`, Finder, Spotlight), Top Frame 5.0's status items never got a slot on the menu bar
  (they stayed off-screen, even re-created); the app now starts again as its own child, without the
  LaunchServices environment, where macOS places them.
- **Dashboard never off-screen.** Opened from Finder, a hotkey or the menu, the dashboard now sits
  under the first menu bar item macOS actually shows, not under one it left off a full bar (where it
  opened below the bottom of the screen).
- **Compact heap without a restart.** beta.9 restarted itself at launch to switch on macOS's
  space-efficient heap; macOS now sets it from the app's Info.plist, so memory stays at about 10 MB
  with no extra start.

### Changed in beta.10

- **The lid action is on at every launch.** Once the power helper is installed it arms itself at
  every start without a password, so closing the lid does what the settings say with nothing to
  switch on. *Settings › Lid action ▸ Arm again every time Top Frame starts* is now on by default
  and turns it off again.

### Fixed in beta.9

- **About half the memory.** Top Frame now uses macOS's space-efficient heap: idle memory went from
  21–25 MB to 12–13 MB, with no extra CPU.
- **A calmer dashboard.** Rings and bars no longer replay an animation for every small change, only
  for a visible jump. The Overview tab idles at about a quarter of the CPU it used, and the Processes
  cards no longer re-pop their icons every two seconds.
- **No more jumping menu bar.** A ping wavering around 100 ms (or a load at 99–100 %) no longer
  resizes its item on every update and shifts the icons beside it.

### Fixed in beta.8

- **Ask My Mac runs again** when Node comes from Homebrew. The plugin sandbox blocked Node's OpenSSL
  config and its `package.json` lookup, so the plugin quit before answering; neither is read now.

### New in beta.7

- **Hide the clock, Control Center and other system items** (#657). Settings › Hide icons has a
  System items list, like System Settings › Menu Bar: put each item in Visible, Hidden or Always
  hidden. Always hidden items come back only with Reveal all.
- **Settings look closer to Dimble:** line icons in the sidebar, the selected section as a soft
  accent wash, and roomier rows without dividers.

### Fixed in beta.7

- **Settings › Battery was blank.** Two leftovers from a merge threw before the page could draw;
  the Charge limit and Smart charging boxes are back (Smart charging hides on a Mac without a limit).
- **Dashboard tabs:** the lens that slides between Overview, Network, Processes and Tools no longer
  keeps stretching after it lands, and it moves in step with the page it opens.
- **Menu bar spacing:** CPU, memory, GPU and disk readings no longer reserve room for a third digit,
  which left a gap after every usual two-digit value.
- Folders & layouts: the app names under Other apps no longer wrap one word per line.

### Fixed in beta.5

- **No more blank white windows.** The dashboard stays clear until its first frame is drawn, and the
  Settings window stays hidden until its sidebar and page exist (the window title no longer flashes
  before moving into the sidebar).
- **CPU numbers add up.** The CPU ring and its User / System / Idle line come from the same sample.
- **Scrolling.** Dashboard panes fade out behind the floating toolbar instead of being sliced by it,
  and overlay scroll bars no longer cross labels or card borders.
- Disk volumes show sizes in TB past 1,000 GB; "Since launch" reads "Since app launch".
- **Settings.** Power bank options are disabled while power bank mode is off, and the lid-action
  sound while its notification is off; the Presets list marks the active preset; the CPU
  temperature limit says it is the CPU's temperature; Alerts webhooks say plainly that they send once.
- Network: every ping target gets a quality badge, and well-known resolvers show their names
  (Cloudflare, Google, Quad9).
- Keep awake: sessions under a minute are left out of Recent sessions; "Until stopped".
- A long list of wording, consistency and accessibility fixes in Settings and on the website.

### Changed in beta.4

- **Plugins use line icons, not emoji.** Every bundled plugin names one of the app's own icons
  (`batt`, `lock`, `moon`…) and the store draws it as a monochrome line icon; an older manifest's
  emoji falls back to the plug. Moon phase prints `Moon 62%`, Battery plus prints `↑`/`↓`/`full`/`AC`.
- **New bundled plugin: Top Frame Detect** (34 in all) shows whether Top Frame Detect is installed and
  links to it. Plugins are sandboxed, so it cannot see whether Detect is running or read its scores.
- **Site:** the live desktop demo has a macOS 26 menu bar (no bar, white system type, the real status
  items) and a glass Dock with today's app icons.

### Fixed in beta.3

- **Blank dashboard in beta.2**: the dashboard and Settings opened as an empty window. The memory
  saving below now turns off WebKit's accelerated drawing instead, which keeps it and draws normally.

### Fixed — memory and CPU (beta.2)

- **Memory leak**: the menu bar process grew by about 20 MB an hour (183 MB after 8 hours) because the
  running-app list it polls every 2 s was never freed. It now stays near **20 MB**.
- **"Top Frame Graphics and Media" no longer holds ~230 MB** while the dashboard is open: it stays near
  10 MB, at the cost of a few percent more CPU while the dashboard is open. All of it is freed a few
  seconds after the dashboard closes, as before.
- Live CPU meters and the sparkline no longer relayout every second; the website's live demos pause
  when scrolled out of view.

### Added — a calmer, simpler dashboard

- **Health check**: one card that scores the Mac out of 100 and lists only what needs attention (CPU,
  memory, swap, disk, heat, battery, network, uptime, recent outages), each with a button that fixes or
  opens it. **Copy report** (⌘⇧R) puts a Markdown summary on the clipboard for a bug report.
- **Quick actions**: Keep awake, a 25-minute timer, Hide icons and a speed test, one click each; More
  opens every command (⌘K).
- **Fewer cards by default**: the Overview starts with the essentials; everything else is one switch away
  in Customize.
- **Any window shape**: on a wide window the tabs move into a sidebar and the cards flow into columns;
  narrow and short windows keep the single column.
- **Settings restyle**: a System Settings–style sidebar with the selected row in your accent color, large
  titles, grouped boxes, picture cards for Motion, and a Hide icons editor with a live menu bar preview
  and icon tiles. Advanced sections stay hidden until you turn them on.
- **Thanks page** in Settings: the people and open-source projects Top Frame is built on.
- Merged everything from 2.9.0 (alert history, weekly summary, startup items, Wi-Fi scan and more).

### Added — the menu bar and its popover

- **Weather and air quality** in the bar and popover (Open-Meteo, no key): temperature, condition, hourly
  forecast, and PM2.5 / AQI when air quality is on.
- **Time Machine** in the bar and popover: last backup, live progress, and a "stale" warning.
- **VPN session detail**: interface, address, exit location, MTU, connected time and session bytes, with
  the services list.
- **Wi-Fi detail**: signal, noise, link speed, channel, band and PHY, plus a roaming log (joined / roamed).
- **Bluetooth battery levels** for AirPods, mice and keyboards, and an **audio output** module with the
  current device and volume.
- **Next meeting, Reminders and Focus** modules — opt-in, each asking for its own macOS permission.
- **Clipboard history** (opt-in, with pin, search and clear on quit), **scratchpad** (a local note file),
  and **custom countdowns** ("days until" items).
- **Icon designer**: pick an SF Symbol or an emoji and a width per menu bar module.
- **Overflow**: low-priority modules can collapse behind a chevron.
- **Per-app bandwidth history** (7 days, opt-in) and the **App bandwidth history** dashboard card, on top
  of the per-app network monitor.
- **Per-display menu bar layouts** (#265): choose which modules each display shows.
- **Dashboard panels wired for everything above** and for the panels added below.

### Added — automation

- **Rules engine** (#287): if a metric (CPU, memory, temperature, disk, battery, ping) crosses a threshold
  for a sustained stretch, notify, run a shell command or Shortcut (double opt-in), set a charge limit or
  switch DNS.
- **Rules v2 conditions**: weekdays, a local time window (wraps midnight), on battery or on the charger,
  the joined Wi-Fi network (SSID — "at the office" rules), and an external display. **Eight starter
  templates** are included.
- **Outgoing webhooks**: POST JSON for alerts, rule fires, low battery and mode changes to up to eight
  URLs, with an event filter, optional HMAC-SHA256 signing, three attempts with backoff, a bounded queue
  and a Test button. Nothing is ever sent until you add a URL.
- **CLI and `topframe://` verbs** for the new pieces (`topframe insights`, `topframe battery-insights`,
  `topframe rules`, `topframe webhooks`, `topframe bar-rects`, `topframe plugin … clear-cache`), and the
  documented CLI commands that were missing are now registered (#281).

### Added — battery

- **Battery insights card and pack**: charger wattage and a slow-charger warning, a live charge-rate
  graph (W in/out, kWh per session), sleep/wake diagnostics (why it woke, top wake reasons), an overnight
  drain report, and an aging forecast (projected health at 12/24 months).
- **Smart charging** (#273): hold at the charge limit and add one top-up so the pack is full by a time you
  set; pauses a hot pack above 35 °C.
- **Calibration log and reminder** (#274): a calibration entry with dates and capacity, and a quiet
  reminder on the cadence you choose.
- **"Let it drain" nudge and battery advice** (#279, #277): a plain recommendation from time-at-high-charge
  and heat, tailored to whether this Mac can hold a charge limit.
- **Battery health history keeps accruing** without the full DVR (#266).
- Settings › Battery grows a full account of the pack: charge rate, watt-hours to fill, cycles left,
  measured AC time, and the savings estimate opened out.

### Added — system insight

- **System insights card and pack**: disk fill forecast ("full in N days") and the biggest growers, a
  plain-words SMART verdict, thermal history (throttle events), a memory leak hunter (monotonic RSS
  growth), a crash digest from DiagnosticReports, and a listening-ports list with "new port opened" events.
- **Energy attribution** (#289): which apps are draining the battery, with estimated watts and GPU use.
- **Per-app network monitor** (#290): live bytes per app and per-connection "Other".
- **Focus / energy profiles** (#293): one-click Performance / Silent / Battery profiles that change
  Spotlight, Time Machine and other knobs and put back what they changed (also on quit).
- **Timeline replay** (#288), opt-in and off by default: scrub recorded history back and forth.
- **Power helper via `SMAppService`**, with the LaunchDaemon fallback (#263); the dashboard now shows its
  backend and whether it is current.

### Added — plugins

- **33 bundled plugins**, all local and sandboxed, all listed in the new **plugin store in Settings**
  (#292) with search, install, enable, run, remove and clear-cache: system and hardware monitors (battery,
  battery-plus, disk-free, fan-speed, thermal, uptime-load, cpu-arch, gpu-load, memory-pressure,
  swap-used, iostat-disk, macos-version), security (sip-status, firewall-state), network (public-ip,
  tls-expiry, docker-ps, port-check, tailscale-status, pihole-stats, network-interfaces), developer
  (github-ci, github-notifications, hackernews, rss-unread, brew-outdated, json-api, crypto-price,
  stocks-watch, daylight, moon-phase, backup-age), and **ask-my-mac** (your history in plain language).
- A declared, read-only **`data` permission** for the app data directory, refused for pasted blobs and the
  gallery (#291).
- **Plugin authoring kit**: an authoring prompt, a starter template and `scripts/plugin-lint.sh` to check
  a plugin folder before sharing it.

### Added — verified plugin store

- **Every plugin in the store is verified**, and the store only lists verified plugins: each one ships
  with Top Frame, passes `scripts/plugin-lint.sh` in CI (manifest rules, sandboxed run, output rows,
  no secret-looking output, plus the store metadata: quality, RAM, category, icon and a README) and is
  tested with the other store plugins. Plugins you install from outside the store (a folder, pasted
  JSON, a gallery id) are not verified by Top Frame and are your own responsibility.
- Store cards and the detail page now say so: a **✓ Verified** badge, and **+0 MB RAM** — a plugin is a
  short script that runs and exits, so Top Frame's own memory does not change (the card's RAM figure
  for a run stays in the facts on the detail page).
- **Remove from the store detail page** (with the same in-app confirmation as the manager), so a
  plugin can be installed, reinstalled and removed in one click each from where you found it.

### Added — Overview arrange and customize

- **Rearrange the Overview by dragging.** Drag a card by its header (or its grip) and drag any tile
  left, right, up or down — tiles sit in a wrapping grid, so they can cross columns as well as rows.
  The item moves live under the pointer, the drop is matched against the layout captured when the
  drag started (so it no longer jumps a place as the grid reflows), and the order is saved on this
  Mac. With a card's grip or a tile focused, the **arrow keys** move it too. Pointer events replace
  HTML5 drag, so it behaves the same inside the app's web view.
- **Customize without leaving the Overview.** The **Customize** button opens a panel under the view
  bar: every tile and card as a chip (changes apply at once), a line on how arranging works, and
  **Reset layout**. **Open Dashboard settings** is still one click away.
- The **Calendar & Focus** card joins the reorderable cards.
- **More stats on a click.** Click a tile, or double-click a card's header, and its figures spring
  out in a sheet over the Overview — CPU user / system / idle, load, cores, temperature and uptime for
  CPU; used / app / wired / compressed / cached / free and swap for memory; every volume for disk;
  each ping target's average, min, max, jitter and loss; link rate, noise, channel and roaming for
  Wi-Fi; the battery's health, cycles, temperature, adapter and power flow; weather hourly, air
  quality and more. Escape, a click outside or **Close** puts it away, and the focus returns to
  where it was.
- **Find a card** (⌘F on the Overview, or the palette): type a name, press Enter, and that card's
  stats open straight away. **Layout presets** in the Customize panel save the view, tiles, cards and
  both orders under a name (Travel, Desk…) and bring the arrangement back in one click, or remove it.
- **Pin palette commands** — the star on any command keeps it at the top of an empty palette and
  ranks it higher in a search. Pins are kept on this Mac.
- **What's new** in Settings › About: the bundled changelog opens right in the window.

### Added — themes and snow

- **Five more themes**, 38 built in (40 with the two winter ones below): **Bubbly** (candy-bright light), **Sunrise** (warm morning light),
  **Sakura** (blossom pink), **Aurora** (northern-lights dark) and **Cocoa** (warm winter dark). Each
  has its own `Theme: …` command in the palette and a row in `docs/THEMES.md`.
- **Theme during a Focus**: pick a theme in Settings › Appearance and the whole window switches to it
  while any Focus (Work, Sleep…) is running on the Mac, then returns to your own theme when it ends.
- **Appearance on a schedule**: besides Follow the Mac, Light and Dark, Appearance can flip by itself —
  dark from 20:00 until 07:00 by default, with two time fields to pick both times. It is re-checked
  every 20 seconds, so an open window switches over on its own.
- **Snow**: a switch in Settings › Appearance (and the palette) that drifts a few dozen flakes down the
  window using transform and opacity only, so the compositor does the work. Off by default and hidden
  under Reduce Motion.
- **Two winter themes, 40 built in**: **Gingerbread** (warm cookie-light) and **Frosted** (icy
  light blue) — each with its own `Theme: …` command and a row in `docs/THEMES.md`.
- **A shorter theme grid**: Settings › Appearance now shows fifteen featured themes (System, Graphite,
  High Contrast, Midnight, Nord, Dracula, Solarized Light, Solarized Dark, Catppuccin Latte,
  Catppuccin Mocha, Tokyo Night, Gruvbox, Rosé Pine, Monokai, Ocean) and a **More themes (25)** button
  that opens a sheet with the other twenty-five — Escape, the backdrop or Close puts it away. The
  theme in use always stays visible in the grid, and all forty keep their `Theme: …` palette commands.
- **Festive mode** in the command palette: one command turns Snow and the Christmas lights on together
  (and the same command turns both off).

### Changed

- VoiceOver and keyboard pass across the dashboard (#264), including the full WAI-ARIA tabs pattern
  (#282), and accessible names on every control.
- Resetting a settings section now says what it reset and redraws the section at once; the dashboard
  also says when the power helper is installed but not the current backend, and when the network monitor
  is monitor-only.
- The plugin sandbox now reads the timezone database when the app runs it, so dates are local rather than
  UTC.
- Documentation: a plugin authoring kit, launch kit, outreach runbook, and an updated roadmap.

### Fixed

- The Overview pop-out's **Close** button (and Customize's **Done**) now sit at the right edge of
  their header instead of beside the title, and the Network card, Fans tile, Activity rings and
  Calendar & Focus open real figures in the pop-out (Calendar & Focus is also listed in Find a card).
- Find a card returns keyboard focus to where it was after its pop-out closes, and the palette's
  **Find a card…** command opens the finder instead of doing nothing.
- Pinning a palette command keeps the highlight on that command instead of jumping to another one
  (so Enter no longer runs the wrong command).
- The Focus theme rule now applies in the Settings window too, and clearing a schedule time field
  puts the stored time back instead of showing an empty field that was never saved.
- The bundled changelog RPC is covered by a Rust test, and its 24 KiB cut never splits a multibyte
  character.
- The clipboard history card's master switch now turns the card on at once (its state copy used the
  setting key, not the UI's `enabled`), and searching the history no longer pins or copies the wrong
  entry — the search filter runs over the full list so Pin and Copy keep their index into it.
- The crate passes `cargo fmt --check` again (18 files; formatting only), which CI requires before a
  release can be built.
- Overview drag-and-drop: tiles in the two-column layout could not be moved left or right (the drop
  compared Y only), tile grips were zero-size inline spans, and the wide-window grid did not give
  the Customize panel a full row. Cards in the wide grid now order left/right when they share a row
  and up/down in a single column.
- The countdown popover lists upcoming countdowns first (today, then soonest) and past ones after,
  most recent first — an old past date no longer sits above the next one.
- The webhook URL check now matches the tray's rule exactly (ASCII, at most 300 characters) and a
  rejected URL reverts to the last good one instead of leaving a row the tray would drop on the
  next reload.
- The Weather location and custom icon fields validate against the tray's own rules and revert an
  invalid entry with a plain message, instead of letting it be silently cleared.
- **Reset section** on Appearance now turns Snow off too (it was missing from the preference list),
  and the Dashboard and Hide icons resets include the DVR keep-days and per-display bar lists.
- Quitting restores whatever focus profiles changed (#B1).
- The network monitor never blocks the sampler, and the dashboard says when it is monitor-only (#B3).
- Energy figures say when they are estimated, and include GPU load (#B4).
- The power helper reports its status in the dashboard and in `topframe doctor` (#B5).
- The DVR keeps a configurable number of days (1–30, default 2), shows its disk use, and prunes by
  recording day (#B6).
- Plugin caches are capped at 16 MiB per plugin and can be cleared from Settings, the CLI or an RPC (#B7).
- A settings file that had to be reset leaves a note in the dashboard and in Settings, with one button to
  clear it (#B9).
- The menu bar reports how many modules did not fit and why; `topframe doctor` lists them (#B13).
- Broken plugin folders show up as their own card with the error and can be removed by folder name (#B17).
- Copying a plugin folder refuses symlinks (#B10, #B11).
- Settings no longer stutters on the plugin store: the store list is built once and typing or picking
  a category only hides cards, the bundled store data and the gallery lookup are cached instead of
  rebuilt per call, the Christmas lights twinkle on the compositor (opacity only, no per-frame
  brightness filter), and the Settings window starts with the running-apps scan in parallel with its
  other boot calls.

### Fixed — independent bug-hunt pass (Astra reviews, December 2026)

A two-batch source review of the 5.0 snapshot (Rust backend; UI, plugins, scripts, sites and docs) reported findings, all fixed before release:

**Power, safety and scheduling**
- The lid dry-run test refuses to start while the real lid action is armed, so its "nothing runs" promise is true.
- Cancelling a scheduled power countdown consumes that occurrence; it no longer restarts on the next sampler tick.
- Repeating schedules keep a monotonic handled-occurrence watermark (and clear a skip only for its own occurrence), so an old occurrence cannot run twice.
- A countdown whose wall clock moved backwards waits for the new remaining time instead of firing early.
- Pausing monitoring still takes a minimal fresh battery/temperature sample while power bank or a safety-limited keep-awake session is active; a trigger cannot start a session below the battery floor or at the heat limit.
- Smart charging: the "never while hot" preset enables hot-pack protection; pause/resume state is committed only after the command succeeds; a midnight-crossing top-up is keyed by its deadline date (one top-up per deadline).
- Agent lid mode only holds sleep off while a session is actually active (a manual or safety stop ends it); the keep-awake child is stopped on app exit on every platform.
- Calendar and Reminders permission requests are no longer swapped; day bounds use calendar midnights (DST).
- Manual calibration stamps keep the unknown end at 0; an unsupported SMART status is Unknown, not Failing; the charge-rate graph finds the largest chronological rise; the 24-hour sleep figure clips overlaps; the port watcher seeds once instead of on every empty list.
- Rules engine: enabled rules request the measurements they use (temperature, disk, battery, Wi-Fi, charger); a gap in observations restarts a sustained-condition hold; failed rule saves roll back the in-memory list; evicted rules drop their watches.
- Profiles keep a failed restoration's original value for retry; `hide_toggle` uses the effective (layout) hide rules; overflow and priority changes rebuild the bar; Timeline-only recording honours `dvr_keep_days`.

**Updates, plugins, data**
- A bundled-plugin reinstall stages the replacement beside the installed copy and swaps, so a failed copy cannot destroy the plugin or its saved settings; plugin dropdown links survive a tray rebuild.
- Interrupted-update recovery also works from the surviving previous copy; concurrent updates are single-flight; the RPC frame limit is 16 MiB so 1 MB scratchpads and 8 MiB exports are reachable.
- Per-app bandwidth history records actual bytes from consecutive counter snapshots instead of summing rolling-window deltas; the disk forecast records the boot volume's own totals (never the largest mounted volume) and only after a real reading.
- The VPN exit lookup only runs while the VPN module or a window can see it, and its cache/cooldown is keyed by tunnel so a reconnect starts fresh.
- Plugins: battery-plus keeps records separated across DVR files, battery-health uses the documented health/charge math, tls-expiry accepts valid hyphenated hosts and flags certificates expired within a day, hackernews uses one shared 5 s fetch budget, pb-watch treats an RPC failure as unknown rather than the session ending.
- Dashboard and UI: the portable-build platform note no longer breaks the Overview view filter; the scratchpad's late initial read cannot erase typing; dashboard range selectors no longer POST null settings; VPN actions report success for null replies; plugin actions treat null as success; the per-app monitor only polls while the Network tab is visible; the audio card recovers after temporary unavailability; weather and Time Machine stale checks tick every minute; the ring pop-out labels GPU correctly; the power card clears stale wattage; a withheld Wi-Fi signal is not "not connected"; card grips drag, single-column card drags order up/down, arrow keys don't steal arrows from controls; rule and template forms validate inputs and honour removed/found flags; cleared time inputs no longer save midnight; battery estimates never divide by a zero rate.
- Installer and sites: `install.sh` checks the downloaded build runs before replacing the working copy and restores the previous app if the installed copy fails; the Homebrew cask matches the latest published release; the Zola site's Escape handler no longer calls an undefined function; landing-page copy buttons handle failure.
## 2.9.0

_Released on the 2.x line; everything below is part of 5.0 too._

Implements the four open pull requests from forks and works through the open issues. Windows and Linux
gain most of what was missing from their previews.

**Versions renumbered:** 3.0.0–3.1.1 are now 2.7.0–2.8.1, and this release is 2.9.0. A Mac on 3.0.0–3.1.1
does not offer 2.9.0 as an update, because its updater only looks for a higher number. Install it once with
`brew reinstall --cask top-frame`, the install script or the DMG; updates work as before from then on.

### Added

- **Hide: new apps are named** ([#306](https://github.com/top-frame/top-frame/issues/306)). When a newly launched app's menu bar icon is hidden and it is
  in no group yet, the menu says which app it is and offers **Show** in one click.
- **Postpone a scheduled shutdown or restart** by 10 minutes from the menu, the Toolbox card or
  `topframe schedule postpone [min]` ([#543](https://github.com/top-frame/top-frame/issues/543)).
- **Starts at login** card in the Toolbox: launch agents, launch daemons and login items, read only,
  with a button to open the macOS settings page ([#508](https://github.com/top-frame/top-frame/issues/508)).
- **Alerts:** a list of recent notices ([#432](https://github.com/top-frame/top-frame/issues/432)), an optional https webhook for every notice shown
  ([#502](https://github.com/top-frame/top-frame/issues/502)), and an optional weekly summary ([#514](https://github.com/top-frame/top-frame/issues/514)).
- **Keep awake** while a named Bluetooth device is connected ([#501](https://github.com/top-frame/top-frame/issues/501)) or while a full-screen app is
  frontmost ([#500](https://github.com/top-frame/top-frame/issues/500)).
- **Battery:** one plain line of advice from the data already tracked ([#277](https://github.com/top-frame/top-frame/issues/277)), health over time
  ([#266](https://github.com/top-frame/top-frame/issues/266)), per-process energy use ([#289](https://github.com/top-frame/top-frame/issues/289)), a smart charging hold at 80 % for a hot pack and a full
  charge by a set time ([#273](https://github.com/top-frame/top-frame/issues/273)), and automatic detection and export of calibration runs ([#274](https://github.com/top-frame/top-frame/issues/274)).
- **Bluetooth:** battery levels of audio accessories while the dashboard shows them ([#507](https://github.com/top-frame/top-frame/issues/507)).
- **Wi-Fi:** scan nearby networks from the Wi-Fi card ([#505](https://github.com/top-frame/top-frame/issues/505)) and see channel congestion ([#356](https://github.com/top-frame/top-frame/issues/356)).
- **Disk Free** plugin in the gallery ([#236](https://github.com/top-frame/top-frame/issues/236)). The gallery is now pinned to the release tag.
- **Debug symbols** for every platform are attached to each release (dSYM, PDB, DWARF package), so a
  crash report can be matched to source lines ([#619](https://github.com/top-frame/top-frame/issues/619)). See CONTRIBUTING.md.
- Windows and Linux: default gateway and VPN tunnel ([#603](https://github.com/top-frame/top-frame/issues/603)), idle time so breaks reset ([#604](https://github.com/top-frame/top-frame/issues/604)),
  Linux fans and temperatures from hwmon ([#602](https://github.com/top-frame/top-frame/issues/602)), app icons from desktop entries ([#605](https://github.com/top-frame/top-frame/issues/605)), Windows
  battery health and cycles ([#400](https://github.com/top-frame/top-frame/issues/400)), the keep-awake display option on GNOME ([#405](https://github.com/top-frame/top-frame/issues/405)), and the
  dashboard opens by itself when Linux has no tray host ([#606](https://github.com/top-frame/top-frame/issues/606)).

## 3.1.1

### Fixed

- **Hide** requests the new menu bar assertion before it releases the old one, so icons no longer
  flash back for a moment when switching modes ([#300](https://github.com/top-frame/top-frame/issues/300)).
- The Bluetooth low-battery alert is keyed by device id, so two devices with the same name each get
  one ([#430](https://github.com/top-frame/top-frame/issues/430)).
- Disk I/O counts every physical disk, not only the first ([#337](https://github.com/top-frame/top-frame/issues/337)).
- The call and audio keep-awake triggers are no longer offered on Windows and Linux, where they cannot
  work ([#599](https://github.com/top-frame/top-frame/issues/599)).

### Contributions

- Test for the public resolver limit, [#637](https://github.com/top-frame/top-frame/pull/637) by @Maobuchiyugutou.
- Timer commands in the CLI help and README, with input boundary tests, [#638](https://github.com/top-frame/top-frame/pull/638) by @Pybsama.
- Notification limits in Gaming mode documented, [#641](https://github.com/top-frame/top-frame/pull/641) by @limeefun.
- macOS keep-awake documentation clarified, [#644](https://github.com/top-frame/top-frame/pull/644) by @limeefun.

## 2.8.1

### Fixed

- Windows and Linux builds of 2.8.0 did not compile: new macOS-only code (fan stall, charger
  deficit, paging rates, Time Machine and route lookups, per-interface traffic) now has stubs there.

## 2.8.0

Fixes for about 300 issues filed on 2026-12-18 and 2026-12-19, plus three security fixes. The full list
is in the release pull request.

### Fixed

- **Keep awake with the lid closed now works on battery.** 2.7.2 used only the clamshell-mode
  assertion, which macOS honours only on AC power with an external display, so closing the lid
  still slept the Mac. Sessions you start now also switch sleep off through the power helper (one
  password dialog, the first time). The option is on by default and is turned on once for existing
  settings; declining the password switches it off again. Normal sleep returns when the session ends.
- **Security:** installing a plugin from a folder no longer copies that folder's saved state and
  secrets (`.env.json`, `.topframe-state.json`); the public IP lookup uses HTTPS; `install.sh`
  refuses a release without `SHA256SUMS.txt`; the website build checks Zola's checksum.


### Added

- **Let-it-drain nudge** ([#279](https://github.com/top-frame/top-frame/issues/279)). Top Frame now
  counts how long the pack has sat at 95 % or more on the adapter (kept across restarts; only a real
  drop below 95 % starts it over). Set **Settings › Alerts › Suggest a stretch on battery after** to a
  number of days and it says so once per stretch — never at launch, never repeated. The Battery page
  shows the streak under *Time on AC*. Off by default; advice only, there is no active discharge.
- **Battery calibration log and reminder** (first slice of
  [#274](https://github.com/top-frame/top-frame/issues/274)). The Battery page has a **Calibration**
  card with **I calibrated today**, and **Settings › Alerts › Remind me to calibrate every** (months,
  off by default) reminds you once when the next one is due. The copy says plainly that calibration
  keeps the percentage honest and does not improve battery health.
- **Website guides** for keeping the Mac awake while an AI coding agent works, CPU and GPU
  temperatures and fans, Wi-Fi and VPN status, and the pomodoro timer, plus a guides index and a
  press kit with facts, descriptions, the icon and screenshots.

### Improved

- The menu bar process no longer spawns `/sbin/route` every few seconds to find the VPN route: it
  re-reads it only when the network interfaces change, and at least once a minute.
- Reading the network interfaces no longer allocates a name for every address entry on every tick.
- Network byte totals are copied for the quit-time save every 15 s instead of on every tick with
  traffic.
- The memory leak detector watches every process, not only the 12 largest, so a leak that slips out
  of the top list keeps its history.
- Website: redesigned guide pages (header, breadcrumb, styled tables and code, a copy button, more
  guides as cards, a footer), a proper 404 page, Article and breadcrumb structured data, complete
  social preview tags and sitemap dates. The hero's status dot animates on the compositor.
- Dashboard: toasts are announced to VoiceOver, the tab lens and holiday lights respect Reduce Motion
  and repaint less.

### Fixed

- Timers and pomodoros that ran out while the Mac slept now end within seconds of waking, instead of
  picking up where the paused clock left off.
- On a phone, the guide pages' Homebrew commands no longer made the page wider than the screen.
- A failed plugin list read no longer refetches and rebuilds the plugin rows every second.
- A helper process whose status could not be read is now stopped and reaped instead of left behind.
- The website's live demo showed version 2.6.0.

## 2.7.2

### Improved

- Keep-awake sessions with the lid closed now use macOS's process-scoped clamshell-mode assertion
  instead of installing the privileged power helper. macOS requires AC power, an external display
  and input devices for clamshell mode; the assertion ends when the session ends or its timer expires.

## 2.7.1

### Improved

- The command palette and keyboard shortcut sheet now behave as modal dialogs for assistive
  technology, keep keyboard focus inside while open, and return focus to the control that opened
  them when dismissed.

### Fixed

- Tab no longer moves keyboard focus behind the open command palette or shortcut sheet.

## 2.7.0

**Every build from 2.3 to 2.6, rolled into the one version to install: the VPN, the battery page,
plugins that describe and place themselves, the hide-icons fixes, the tidied Settings, and a new
website.** Nothing here is new to anyone already on 2.6.2 — 2.7.0 is the features of 2.3 through
2.6 grown into a single line, and it adds no features of its own. If you have kept up, this is the
same app with a fresh number; if you are coming from 2.3 or older, this is the version that carries
everything at once.

### Added

- **The VPN, from a menu bar stat to a dashboard card.** A `VPN` menu bar module — `ON` with the
  exit country code while a tunnel carries the default route, `OFF` when none does — and a VPN card
  in the dashboard Overview, right after Network: the state, the interface, the tunnel address, the
  exit location, the public IP, the tunnel's MTU and how long it has been connected. All of it comes
  from data already read, so the card costs no new requests; the Settings › Network › VPN exit
  location switch (on by default) asks for the approximate city and country every 15 minutes while a
  tunnel is up.
- **Settings → Battery is the full account of the pack** — five groups instead of three. **Charge**
  adds the charger's headroom, the charge or drain rate macOS's minutes imply, how long a top-up to
  80% or a stretch to empty takes, and the watt-hours still needed to fill. **Health** adds the rated
  cycles used, the cycles left, and which voltage the wear figures used. **Saved by charging gently**
  opens out the estimate the Overview only summed up, and **Time on AC** lists the measured hours,
  the daily average, the average watts, the energy logged and the samples behind them.
- **Plugins can describe themselves.** Three optional manifest fields — `description`, `guide` and
  `open` — give a plugin a one-line blurb, a **Guide** button and an **Open** button in
  Settings › Plugins, all obeying the same rules as the plugin's own dropdown. The same target is
  reachable from the command line with `topframe plugin open <id>`.
- **The same plugins can appear on the dashboard.** Two switches at the top of Settings › Plugins,
  both off by default, add a **Plugins card on the Overview** and **Plugins rows in the Tools tab**,
  each with Open, Guide and Run now, showing only enabled plugins.
- **Settings › Hide icons keeps apps that are not running** in the layout editor, dimmed, so a quit
  app can still be moved between sections; a **×** forgets it. A filter box appears once the editor
  holds more than eight apps, and `topframe move <app> forget` takes an app out of every section.
- The build refuses to package an app whose bundle ID, executable or ZIP entry no longer match what
  installed copies require, and the release workflow checks the finished ZIP.

### Changed

- **The project lives at `github.com/top-frame/top-frame`** and the site at
  `top-frame.github.io/top-frame`. The update checker, the Homebrew cask, `install.sh`, the
  `brew tap` lines, the README, the docs and the website all name the new home;
  `github.com/OLLAMA123/top-frame` still redirects, so copies already installed keep updating.
- **The website is new.** It is built from the app's own front end, so the demos on it are the real
  interface rather than pictures of one, and it now re-reads the latest release by itself, so the
  download button never goes stale.
- The VPN is on the dashboard by default, not in the menu bar; the module still exists for anyone who
  adds it, and the simple view's default numbers include `VPN`.
- The Settings sidebar is grouped — the everyday sections first, then Power, Monitoring and More —
  and **Hide icons** is shorter: Hide now / Reveal / Reveal all at the top, the two rarely used click
  options under **Show advanced settings**.
- The Network tab's ping badge follows your packet-loss levels.

### Fixed

- **Automatic updates work again.** The ZIP holds `Barwatch.app`, the bundle ID stays
  `io.github.ollama123.barwatch` and the executable stays `barwatch` — the three names installed
  copies match on. A failed update now says what actually went wrong instead of blaming the
  signature for all of it, and `barwatch://` links work again alongside `topframe://`.
- **The VPN and the dashboard stopped lying.** The VPN module showed `OFF` on every Mac; the card
  could say `Off` with a tunnel up; and the dashboard could freeze on "Starting…" and the menu bar
  stop updating behind a lock the reply and the sampler fought over. The MTU row and the uptime row
  appear now, under Battery Saver, Cooldown and power bank mode too.
- **The battery numbers add up.** The Charge group called the pack's own flow "System power"; the
  pack temperature row could go missing when macOS published no sensor; the charge-limit controls
  repeated the active limit; the dashboard's low-battery level and the Battery page's bar used the
  wrong level and missed a charge-limited Mac draining while plugged in. All read the real values now.
- **Plugins could not run the usual shell.** A plugin that shells out to `curl` died loading
  `openssl.cnf`, because `/private/etc/ssl` was not readable, and `2>/dev/null` failed because only
  the cache directory was writable. The sandbox reads the system TLS config, `/dev/null` is writable,
  and the sandbox test proves a plugin without the network permission never reaches a socket.
- A plugin set to draw in the menu bar drew nothing; menu-bar items are now created the way macOS
  expects and rebuilt only when what they draw changes. `topframe move` accepts a plugin's id or name.
- Meeting mode's bare menu bar held to the end of the meeting; moving a non-running app into Visible
  applied at once; the automatic hide after a reveal no longer closes the menu you opened; the daily
  data-limit alert fires once each day the limit is crossed.
- Folder creation, renaming and layout saving use in-app dialogs that work in the macOS webview, and
  Alerts, quiet hours and Meeting mode settings apply consistently to notifications.
- The update checker compares padded semantic versions and prereleases correctly; zero-only duration
  units are gone and uptime and timer formatting are safe for invalid values; sizes just under a unit
  boundary read `1.0 MB`.
- The developer guide names the three directories the bridge actually searches
  (`/usr/local/bin`, `/opt/homebrew/bin`, `~/.local/bin`), not `PATH`.

There are more fixes across this run than fit here — the full list is in the
[release history](https://github.com/top-frame/top-frame/releases).

### Note

- Homebrew users can rename their tap, though the old name keeps working through the redirect:
  `brew untap OLLAMA123/top-frame` then
  `brew tap top-frame/top-frame https://github.com/top-frame/top-frame`.
- Anyone still on 2.6.0 has to install 2.7.0 by hand once: the 2.6.0 updater looked for the new
  names and no later release can carry them.
- The macOS 27 hiding backend uses a private allowlist API. Items without identifiable bundle IDs may
  still disappear, newly launched items can briefly disappear before the next scan, and Always hidden
  items can briefly appear when macOS restores other icons.

## 2.2.0

**Scheduled power.** Power off or restart at a clock time, like the lid action but on a schedule.

### Added

- Settings › Scheduled power, the menu bar submenu, and `topframe schedule …`: a local time, an action
  (power off or restart), and a repeat (every day, weekdays, weekends, once).
- The action goes through the same power helper as the lid action: one password the first time, none after.
- A warning countdown before the action, with Cancel in the menu, so a restart that was not meant can be stopped.
- `Skip next` steps over one occurrence without turning the schedule off.
- A missed time (the Mac was asleep or Top Frame was closed) is logged and skipped, never run late. `Once`
  switches itself off after it runs, is skipped or is missed.
- Dry run logs and notifies instead of powering off.
- Schedule state is kept in `schedule-state.json`: an occurrence cannot fire twice, and a `once` schedule
  cannot be re-armed by a restart.

### Changed

- While a schedule countdown is running, automatic updates wait for it to finish or be cancelled.

## 2.1.6

**Small fixes.** The last findings from the 2.1.3 audit.

### Fixed

- The menu bar socket is owner-only from the moment it is created, not a moment later.
- Installing a plugin from a file checks its size before reading it.
- A clock or time zone that goes back a day no longer files network usage twice or out of order.
- Battery cycle tracking starts over after the clock steps back instead of skipping readings until
  it catches up.

## 2.1.5

**A robustness release.** Three gaps found in the 2.1.3 audit.

### Fixed

- One wrong-typed setting (`"bar_interval_s": "2"`, or `null`) no longer resets every setting. Only that
  key goes back to its default; the file is still kept as `settings.json.bad`.
- The DNS latency probe now reaches a link-local IPv6 resolver (`fe80::…%en0`): the interface scope
  is kept instead of being dropped, so the probe no longer always failed for those servers.
- Update recovery: if an update is interrupted after the old app was moved aside, the previous app is
  put back at the next launch from its bundle.

## 2.1.4

**An accessibility pass on the dashboard.** Screen readers follow the command palette and name the
shortcut buttons.

### Fixed

- The command palette is a real combobox: its input names the highlighted command as the arrow keys
  move, and each command reports whether it is selected. Before, arrow-key selection was silent to
  VoiceOver.
- Each shortcut button in Settings › Shortcuts is named with its action and current keys, not just
  the keys.

### Checked

- Every icon-only button already has a name, focus rings show on every control, and Reduce Motion,
  Increase Contrast and 200 % text keep the tabs and controls reachable.

## 2.1.3

**A bug-fix release.** A calmer reveal, honest action results, safer saves and a plugin run that
cannot hang.

### Fixed

- A reveal no longer lets Always Hidden icons flash when nothing hidden is on screen to come
  back: Top Frame swaps its hiding rule in place instead of releasing every icon first (#67). It
  still has to release, and Always Hidden can still flash for a moment, when a running app's icon
  must come back, because macOS 27 does not re-place an icon that a new rule allows again (#30).
- Moving an app that is not running out of Hidden no longer releases every icon: it shows when it
  starts.
- One-click actions (Dark Mode, eject, media keys) checked only that the command ran, not that it
  worked: a refused Automation prompt said "Light Mode on" and a stuck eject said "Ejected". They
  now report the failure.
- "VPN connected" picked the first tunnel and then checked the route, so a VPN listed after another
  tunnel (Tailscale, say) read as disconnected and fired the alert.
- A `tcp:[IPv6]:port` ping target never resolved (the brackets were kept) and counted as an outage.
- A plugin that leaves a background process in its own session could hang its run forever.
- Settings, battery cycles and network history are flushed to disk before they replace the old
  file, so a power cut cannot leave an empty file that resets them.
- The menu bar timer read `60:00` for a one-hour timer; it now reads `1:00:00`.
- A failed first read of the fan count no longer hides the fans until restart.
- Dashboard tiles: turning on a tile after reordering them showed every value on the wrong tile, and
  the tiles were re-ordered every second, which dropped keyboard focus.
- Closing Settings right after a change could switch Pause or Hide back to an older value.
- Sleep, Stop keep-awake and the timer buttons now say why when they fail; Copy diagnostics shows the
  real error.
- Accessibility: names for the Now Playing, reorder and move buttons; IP addresses can be copied
  from the keyboard.
- A lid hook's timeout message gives the real limit.

### Updated

- serde 1.0.230, serde_json 1.0.157, getrandom 0.4.3, windows-sys 0.101.0.

## 2.1.2

**Easier to find.** No changes to the app itself.

- The website has a clearer title and description, a canonical URL, Open Graph and Twitter cards,
  structured data, a full icon set, a web manifest, a sitemap, robots.txt and llms.txt.
- Three new pages on the site: a free Bartender alternative, a free iStat Menus and Stats
  alternative, and keeping your Mac awake. Each says plainly what Top Frame does not do.
- The README opens with a plain description, links the website, and has a visible FAQ.
  docs/COMPARISON.md is titled for the apps it compares.
- Package metadata (Cargo, npm, Homebrew cask) describes the app the same way.

## 2.1.1

**A new website.** No changes to the app itself.

- The project site at ollama123.github.io/top-frame is rebuilt from the best of sixteen design
  variations: the Alpine layout and mountain artwork, Aurora's alpenglow closing scene, a ⌘K quick
  navigation, a hands-on menu bar demo, a platform matrix and a list of every connection the app
  makes.
- Lots of motion, kept cheap: scroll-linked effects run on the compositor, reveals use one
  IntersectionObserver, nothing animates off screen, and reduced motion is respected. No
  animation libraries; images are AVIF with WebP fallback.
- Windows and Linux visitors get their own download button.

## 2.1.0

**Hide exactly the icons you pick.** Turning hiding on no longer empties your menu bar: every app
stays visible until you put it in Hidden or Always hidden, and an app you make visible again
actually comes back.

### New

- **Keep other apps visible** (Settings › Hide icons, on by default): only the apps you put in
  Hidden or Always hidden disappear; apps you have not sorted, and apps you install later, stay.
  Switch it off for the old way, where every app not in Visible hides.
- Settings from earlier versions with a Visible list keep the old way. With an empty Visible list
  (which hid every icon), unsorted apps now stay visible.
- **System items that stay visible** (clock, Wi-Fi, battery, Control Center...) is no longer
  tucked under Advanced.
- With nothing picked to hide yet, the hide shortcut, chevron and middle click open
  Settings › Hide icons instead of silently doing nothing.

### Fixed

- Moving an app to Visible (or out of Hidden) brought nothing back: macOS 27 does not re-place an
  icon that a new hiding rule allows again (#30). Top Frame now releases hiding, waits for the
  icons to return, and hides the rest again.
- The menu bar was re-laid out every time any app launched or quit, even when nothing had to
  change, which could close a menu you had open. Hiding is now re-applied only when the list of
  hidden apps actually changes.
- A normal reveal now also brings back the system items you hid.
- While nothing is picked to hide, Top Frame holds no hiding rule at all, so an app it has not
  seen before can never vanish.

## 2.0.1

**Hiding icons you can rely on.** Hide icons no longer gives up after one failed try, and nothing
undoes a reveal you just made.

### Fixed

- A hide that macOS refused, or dropped later, is applied again with a back-off (2 s up to 60 s)
  instead of silently leaving icons visible.
- A delayed hide (after startup, the auto re-hide timer, Always Hidden after a reveal) can no longer
  land over a reveal or hide you made in the meantime.
- After the Mac wakes or a display is connected or rearranged, the menu bar items are rebuilt and
  hidden again.
- Granting Input Monitoring now turns on hover, middle click and click-away right away, without a
  restart (#114).
- Revealing everything no longer makes icons flash when hiding resumes.

### New

- A showcase website: https://ollama123.github.io/top-frame/

### Known limits

- Always Hidden icons can still flash during an ordinary reveal on macOS 27 (#67, #30).

## 2.0.0

**Windows and Linux, and the reliability release.** The whole open bug backlog — about 60 issues from the audit — is fixed or
answered, four open pull requests are merged, and the dashboard gets a few small features that use
data Top Frame already had.

### New

- **Simple view tiles:** Swap, Thermal state, Disk I/O and VPN (Settings › Dashboard).
- **One-click DNS switch:** hover a public resolver in the Network tab's DNS latency card and press
  **Use**; the fastest one is marked.
- **Speed test:** a **Cancel** button, **Run anyway** when the network is marked metered, readable
  failures (timeouts, networkQuality errors with their own message), and a 150 s limit instead of 120 s.
- **Honest battery wear (#135):** "cycles saved on AC" is now a band, net of the calendar wear of
  sitting at a high charge, using the pack's own design voltage and measured AC hours. It can be
  negative, and the card says so.
- **Input Monitoring hint:** Settings › Hide icons says when hover, middle click and click-away cannot
  work without it, with a button that asks macOS.
- **Command palette:** Copy IP address.

### Windows and Linux (preview)

- The shared Rust core now builds for **Windows** (NSIS `setup.exe` and `msi`) and **Linux** (`deb`
  and `AppImage`). Each release publishes them next to the dmg.
- One tray icon whose tooltip carries the menu bar text; a click opens the same dashboard, settings,
  history, alerts, CLI and MCP bridge.
- CPU, memory, disk, network rates, battery, keep awake, ping and DNS work. Sensors, Wi-Fi details,
  per-app network, icon hiding, charge control and plugins (which need the macOS sandbox) stay
  macOS only; the dashboard hides what a
  platform cannot do.
- They are built and unit-tested in CI on every pull request, but not yet tried by hand on a
  desktop. See [docs/PLATFORMS.md](docs/PLATFORMS.md) and please report what you find.

### Fixed — dashboard and settings

- The Ping tile and the header use the healthiest target, like the menu bar (#87, #102).
- Actions that answer with nothing (Flush DNS, Quick Look reset, media keys, Pomodoro, Stop timer) no
  longer say "Failed" (#77, #84).
- **Use fastest** after a DNS benchmark sends the right argument and never offers the system resolver
  or one that did not answer (#76, #103).
- Network tools start with a host, so Check port and Look up work on first use (#110).
- Process actions sit behind a **⋯** button per row instead of wrapping every row; priority offers
  0–20 only, because raising priority needs an administrator (#91, #101, #108).
- Speed test: elapsed time instead of a guessed phase, missing upload or data shown as "—" / unknown,
  and malformed history can no longer blank the Network tab (#61–#66, #70, #92).
- The Power card shows voltage-, current- and GPU-clock-only sensors (#69).
- Quiet hours can end at 24:00 (#89). **Reset section** resets every control in Network and Appearance
  (#79).
- Plugin gallery themes install; plugin environment variables can be cleared (#82, #112).
- Settings search builds each section once instead of on every keystroke (#88).
- Closing Settings waits for the last change to save (#95).
- World clocks refresh while the dashboard is open; a failed read keeps the last list (#109, #122).
- Reopening the dashboard on a card focuses it after the fresh data, not under the old tab (#121).
- Appearance and dashboard preferences apply in every open window at once (#120).
- Tiles keep their tooltip and highlight, and do not rebuild after a drag (#80); a menu bar click on
  a module switches back to Overview (#81).
- MCP activity shows real times instead of 1970 (#78); System history shows its charts and the power
  icon (#97, #98); Network tools sub-headings use the app's style (#111).
- The palette's "Run a speed test" opens the Network tab, where the test lives.
- Mode: **Undo automatic switch** only appears after an automatic switch. Tab labels are readable.

### Fixed — menu bar, hiding, history

- **Show every icon** stays until you hide again; only a normal reveal hides again on its own (#113).
- A queued startup hide can no longer fire over a manual reveal, and it waits for Top Frame's own
  icons (#119, #74).
- Apps launched while icons are hidden are hidden too, and apps launched during a reveal stay
  visible (#73, #68). Folder apps stay in their folder on a normal reveal (#72).
- Open menus and panels at any window level are no longer mistaken for empty menu bar space; hover
  survives settings saves (#96, #90).
- Pause marks every menu bar value as paused instead of being painted over (#116).
- The ping graph shows a gap for lost probes instead of a drop to 0 ms (#117).
- `topframe doctor` reports the live status items and hide state, and "lost" for dead targets (#118).
- The menu bar order matches Settings in single-item mode (#85, #104).
- System history records High CPU, Thermal pressure and memory events between buckets (#115).
- Sensors keep their IOReport subscription between light reads (#94).

### Fixed — network

- DNS shows and benchmarks the real resolvers from `scutil --dns`, not the local 127.0.0.1 stub (#105).
- The DNS benchmark runs resolvers in parallel, deduplicated, with a real median (#99, #93).
- Top network names apps by their bundle and no longer counts a new socket's lifetime bytes as one
  burst (#83).
- Metered-network refusals say which network and where to change it (#107).

### Performance

- Process sampling never overlaps, and filtering reuses the last sample (#71).
- The derived settings are memoised instead of cloned every tick (#125); cheaper temperature summary,
  process top-N and template cloning (#100).
- Missed ping markers reuse one SVG path (#136, thanks @Sollama123).

### Known limits

- Always hidden icons can still flash during an ordinary reveal on macOS 27 (#67, #30); it needs a
  test on real hardware.
- The calendar-wear constants come from published Li-ion data, not your pack; the band is wide on
  purpose.

## 1.4.0

**Install an app by typing one word.** A top-bar-compatible app no longer needs a plugin file —
Top Frame writes the bridge itself, on your Mac.

### New

- **Type an app code** in Settings → Plugins and Top Frame writes the standard menu-bar bridge for it
  (`topframe plugin install kiosk`). Nothing is downloaded or fetched: the bridge is generated locally
  from the [top-bar convention](docs/TOP-BAR-COMPATIBLE.md) — find the binary, call `state`, offer
  `app://open`.
- **[docs/COMPATIBLE-APPS.md](docs/COMPATIBLE-APPS.md)**: the public list of apps that work, with the
  code to type. Adding an app is one row — there is no plugin to upload and no code to vet.
- Gallery installs are now explicit: `topframe plugin install gallery:ID`.

### Changed

- **The developer guides are rewritten** around the code path:
  [docs/MAKING-YOUR-APP-COMPATIBLE.md](docs/MAKING-YOUR-APP-COMPATIBLE.md) and
  [docs/TOP-BAR-COMPATIBLE.md](docs/TOP-BAR-COMPATIBLE.md). An app needs two things — a `state`
  command and a URL scheme — and the user types its name.
- The **paste**, **folder**, **gallery** and **code** paths now share one staging helper, so they
  cannot drift apart.
- `topframe plugin install` help now reads `SOURCE`: an app code, a folder, plugin JSON, or `gallery:ID`.

## 1.3.1

**A guide for app developers, reachable from the app.** Making a separate app show up in Top Frame
is now documented end to end, and you can print the guide straight from the CLI.

### New

- **[docs/MAKING-YOUR-APP-COMPATIBLE.md](docs/MAKING-YOUR-APP-COMPATIBLE.md)**: a step-by-step guide
  to wrapping your own app — the `state` command, the URL scheme, the wrapper plugin, testing,
  distribution — with shell and Swift examples, a manifest reference and a troubleshooting section.
- **`topframe guide`** prints that guide in the terminal, with or without the app running.
- **Settings → Plugins → App guide** opens it in your browser.

## 1.3.0

**Paste a plugin.** A plugin no longer needs a folder. Paste one JSON object — the manifest fields
plus its own script — and Top Frame writes the package itself.

### New

- **Paste a plugin** in Settings → Plugins. The blob carries the manifest and a `script` string that
  becomes the entry file, so there is nothing to prepare on disk. `topframe plugin install
  ~/Downloads/thing.json` installs the same way, and the UI and the CLI share one code path.
- **`urlScheme`**: a plugin may declare one custom URL scheme that its dropdown rows can open, so a
  wrapper can hand a click back to the app it drives. A row's `href` is still `http`/`https` only by
  default, and `file`, `data`, `javascript`, `blob`, `topframe` and `topframe-lid` can never be
  declared.
- **[docs/TOP-BAR-COMPATIBLE.md](docs/TOP-BAR-COMPATIBLE.md)**: the convention for wrapping a
  separate app in a menu-bar plugin — a `state` command, a `state --json` object, and the one scheme
  it opens — with a copy-pasteable example and a checklist.

### Changed

- **A pasted plugin gets the gallery's rules, not the local ones.** It cannot ask for network access
  (a paste is code that came from somewhere else), the blob, manifest and script are each capped at
  64 KiB, and the script must land as a fresh file at mode `0700` — no symlinks, no absolute paths,
  no `..`. Pasted plugins still install disabled and run only on an explicit click.

## 1.2.0

**Foundations for Windows and Linux.** No new macOS features and no behaviour change on the Mac: this
is the platform boundary, made explicit, plus the measurement of what the port still needs.

### New

- **`topframe platform`** prints what the build in front of you can do, feature by feature, and works
  even when the app is not running. `status` carries the same object, so scripts and the dashboard
  cannot disagree about it.
- **A Portable build card** on the dashboard of any platform that is not macOS, listing the features
  that are not there yet instead of offering switches that would do nothing.
- **[docs/PLATFORMS.md](docs/PLATFORMS.md)**: the status matrix, the boundary contract, the measured
  gap, and the order the port should go in.

### Changed

- **Platform-bound commands refuse cleanly.** Hiding icons, the charge limit, the lid action, Wi-Fi
  details, sensors and menu bar spacing are now gated on the platform contract, so a build that
  cannot do them says so instead of failing somewhere deeper.

### Notes

- The new **Platforms** workflow compiles the tree for Windows and Linux on a schedule and publishes
  the remaining error list as a build artifact. Today that is 161 errors across 18 files, all
  mechanical: Unix process control, resource limits, Unix-only std and tokio types, and Objective-C
  imports in files that are otherwise portable.
- The version moves to 2.0 with the release where Windows and Linux actually ship.

## 1.1.0

**Tools, sorted.** The Tools tab was a 16-card column where toggles, power controls and diagnostics
sat in whatever order they were written. It is now five labelled clusters, and the tab bar finally
divides its width by the number of tabs.

### New

- **Tools is grouped.** Mode, Focus, Power, Menu bar and Mac, Agents. Same cards, and on a wide
  window they flow two or three to a row instead of one long stack.

### Fixed

- **The tab bar reserved six columns.** With four tabs, the buttons packed into the left two thirds
  and the highlight pill was a sixth of the width, so the group looked lopsided with a gap on the
  right. The bar now divides evenly by the number of tabs it has, and the pill follows.

## 1.0.1

A small release with two changes people asked for.

### Changed

- **The lid action is off by default again, and stays off after a restart.** It used to re-arm itself
  at launch whenever the power helper was installed, even if you never asked for that. Arming is now a
  per-session choice: **Settings › Lid action ▸ Arm again every time Top Frame starts** is the switch
  that keeps it armed across restarts. Setups that already had it on keep behaving exactly as before.
- **System history and Plugins moved into Settings.** They were dashboard tabs, which made the
  dashboard six tabs wide for things you open once a month. The dashboard is back to four tabs
  (Overview, Network, Processes, Tools, ⌘1 to ⌘4), and both pages now live under **Settings › System
  history** and **Settings › Plugins**. Same content, same export, and ⌘K still finds them.

## 1.0.0

**The platform (0.18 – 0.20).** Menu bar folders, a plugin runtime and gallery, runtime modes, a local
MCP bridge, and a full docs and trust overhaul.

### New

- **Menu bar folders.** Drag icons into named folders ("AI", "Work", "VPN", "Media") with native
  menus; show a folder as an icon, a count or a dot; hover to peek.
- **Layout snapshots.** Save and restore the menu bar layout by hand, or apply one automatically when
  an external display connects.
- **Threshold markers.** Let a folder's icon show a threshold state, not just membership.
- **Plugins.** Install local xbar-style packages, or choose from the checksum-verified gallery.
  Scripts start disabled, run in a restricted process group, expose run health and per-plugin
  environment settings.
- **Ten new built-in themes**, on top of the existing set.
- **Modes.** Gaming, Work, Meeting, Battery Saver and Cooldown, each a named bundle of settings
  applied at runtime and restored on exit; optional automatic switching with an undo window. Power
  bank and an armed lid action take precedence.
- **Local history (DVR).** Opt in to a 24-hour record of CPU, GPU, memory, disk, network, battery and
  temperatures, with incident export, battery and disk history, and agent resource tracking.
- **MCP bridge.** A local MCP server with five read tools by default; writes need a separate toggle, a
  bearer token and approval on the Mac.
- **Network and processes.** Compare monitoring targets, inspect active connections, benchmark DNS,
  check certificate expiry on HTTPS targets, and manage the priority and signals of eligible
  processes. Metered Wi-Fi rules, per-app quotas and Bluetooth battery alerts.
- **Dashboard.** Keyboard navigation, sortable cards and tiles, settings diffs and section reset,
  configurable alerts, reduced motion, and timestamped chart scrubbing.
- **CLI groundwork.** `topframe status` returns a machine-readable JSON snapshot: CPU, memory, disk,
  network, battery, Wi-Fi, VPN, thermal and the first ping target.

### Fixes

- **The dashboard Ping tile used a hardcoded threshold.** It had a fixed 150 ms amber limit while the
  menu bar used `ping_warn_ms` (200 by default), so a 160-200 ms ping went amber on the dashboard but
  not in the menu bar. The tile now uses the configured threshold.
- **"Check for updates" failed behind GitHub's rate limit.** The check used the GitHub API, which
  allows 60 requests an hour per IP and returns 403 when they are spent; that was shown as "no public
  release found (or offline)" even when a release existed. The check now follows the
  `releases/latest` redirect, which is not rate-limited, and the installer builds the download URLs
  from the tag, so checking and installing both work while the API refuses.
- **Configured warning levels** were not always honoured; they are now.
- **Timer expiry** could leave a finished timer visible; it now clears correctly.
- **Midnight quiet hours** could end a minute early; fixed.
- **Battery and charge-limit edge cases** around the limit and "charge to full once" fixed.
- **Signed SMC readings** were decoded as unsigned for some types; fixed.
- **Outage caps** could hold one entry over the limit; fixed.
- **Version ordering** treated a beta and its final release as equal; fixed.
- **Menu-bar hit testing** was wrong on secondary displays; it is now display-aware.
- **Settings backups** now roll over before an import, and app updates keep the backup.
- **The changelog order** was fixed so releases read newest-first.

## Before 1.0

**1.2 · Themes and Christmas (0.16 – 0.17).** A full theme system, live modules, more tools and alerts, and
the Christmas lights.

#### New

- **18 themes** in Settings › Appearance, then follow-the-Mac or forced Light/Dark, an accent colour,
  text size (90-125%), a compact density and custom JSON themes. A `Theme: …` command for each.
- **Menu bar:** a **Pie** style and a PingBar-style **Status dot** for Ping (centre latency, ring
  loss); **Date**, **Today**, **Load average** and a **Privacy** indicator (● CAM / MIC only while in
  use); separator opacity, a 12-hour clock, three more chevron styles, and pickable menu rows,
  including a Ping graph and Loss.
- **Hiding icons:** middle click reveals everything; hide again after 1 s or 2 s; every global shortcut
  re-recordable or switchable off in Settings › Shortcuts.
- **Keep awake:** triggers for calls (camera or mic in use), audio playback, and a weekly schedule.
- **Alerts:** quiet hours, a daily data cap, swap above N GB, battery charged to N%, Wi-Fi network
  change, VPN connect/disconnect, thermal throttling, and a break reminder.
- **Tools:** Pomodoro, a Mac toolbox (Dark Mode, desktop icons, hidden files, Finder/Dock restart,
  screen saver, mute mic, eject disks, Time Machine), Now Playing (Music/Spotify), port check, DNS
  lookup, Wake-on-LAN, thermal state and Low Power Mode, a process filter, palette aliases, a `?`
  shortcut cheat sheet, CSV/JSON export, and a beta update channel.
- **CLI:** `topframe pomodoro`, `topframe search <text>`, `topframe separator add|remove`.
- **Four Christmas themes** (Candy Cane, Snowfall, Evergreen, Midnight Gold), then the **String
  Lights** theme with **twinkling, toggleable Christmas lights**, and every palette written out in
  `docs/THEMES.md`.

#### Fixes

- **The Welcome sheet closed when saving failed.** It now shows the error and stays open.
- **A saved theme that no longer exists** (or a mistyped id) left the gallery with nothing selected;
  it now falls back to System.
- **The dashboard's Pause button failed silently.** It now reports the settings error.
- **The UI requested a missing favicon** and logged a 404 on every load; removed.
- **The "time for a restart" alert never fired with the window closed.** It read an `uptime` that was
  only filled in while a dashboard was open, so it always saw 0. `uptime` is now read every tick.
- **The power bank heat limit had no lower bound.** 1-49 °C ended the session on its first tick; it now
  uses the same "off, or 50-110 °C" rule as the keep-awake limit.
- **The Wi-Fi band said "2 GHz".** It is now labelled **2.4 GHz** in the tile, the card and the speed
  test.
- **The battery estimate read "0h 47m".** It now reads `47m`.
- **The Wi-Fi tile went amber where the Wi-Fi card said "Weak".** It now uses the card's thresholds.
- **The usage chart read "Last 1 days"** on a fresh install; that row is now only shown when there is
  more than one day to total.
- **Exports were dated in UTC.** CSV and JSON exports now use the local date, so an evening export west
  of Greenwich is no longer dated tomorrow.
- **Changing Temperature or Network speed units did nothing until you reopened the window.** They are
  re-read every tick now.

**1.1 · Power bank (0.15).** Charge a phone from a Mac sitting lid-closed in a bag.

#### New

- **Power bank mode.** One switch keeps the Mac awake with the lid shut (the USB ports stay powered),
  lets the screen sleep, and turns on macOS Low Power Mode. It also quiets Top Frame: network probes,
  icon scans and process scans stop, its windows close, and the sampler reads only the battery and CPU
  temperature, so it adds as little heat as it can.
- **Safety stops.** It stops itself at a battery floor you choose (15% by default, 0 = never) or when
  the CPU reaches 85 °C (configurable, 0 = never), so the Mac is never run flat or cooked in a bag. It
  holds the lid action off while it runs, never changes your saved settings, and puts Low Power Mode
  back when it stops.
- **Where to switch it.** Settings › Power bank, the tray menu, the dashboard's Keep awake card, or
  `topframe powerbank on|off`. Low Power Mode needs the power helper; `topframe helper install` updates
  it once.

#### Fixes

- **The CPU-temperature cutoff was skipped while the mode was quiet**, so a closed Mac in a bag had no
  overheat guard. It now samples the CPU temperature even while quiet and stops at 85 °C by default.

**1.0 · The refined dashboard (0.14).** Rings, a command palette, a resizable window, and the new look.

#### New

- **Activity Rings.** An "At a glance" card shows CPU, memory, disk and battery (or GPU) as Apple
  Watch-style rings, with a one-word verdict such as "All good" or "CPU high".
- **Command palette (⌘K).** Jump to any tab or Settings section, pause, keep the Mac awake, start or
  stop a timer, hide or reveal icons, run a speed test, flush DNS, copy stats or quit.
- **A resizable dashboard** from any edge, up to the whole screen; wide windows lay cards out in
  columns, and the size is remembered.
- **Apple's system colours** for every module, and **spring motion** for the dashboard, cards, tabs and
  switches. Reduce Motion, Reduce Transparency and Increase Contrast are respected.
- **The Top Frame rename** landed: the repository is `github.com/OLLAMA123/top-frame`, the command is
  `topframe`, and links are `topframe://…`.
- **`topframe://` links now open the app.** The URL schemes were never registered
  with macOS before.

#### Fixes

- **Reveal could not bring third-party menu bar icons back** (#30). macOS 27 does not re-place an
  app's icon when a new hiding assertion allows it again; a reveal now releases the assertion and
  re-hides only the Always Hidden apps a moment later.
- **Battery health disagreed with macOS.** It now uses the raw maximum capacity and is capped at 100%
  (#17).
- **The login item went stale after an update or rename.** It is reloaded so launchd starts the new
  copy (#24).
- **Updates keep a rollback copy** (#23): the app being replaced is zipped to Application Support
  first, newest copy only.

**0.1 – 0.13.** One menu bar app that replaced Dimble, PingBar and Stats, then grew into a monitor.

#### New

- **0.1:** the first release merged icon hiding, system stats (CPU, memory, GPU, disks, network,
  battery, sensors, Bluetooth, clocks, top processes) and ping/DNS with captive-portal detection.
- **0.2:** compact menu bar widgets drawn natively, a redesigned dashboard, and a Settings sidebar.
- **0.3:** the Liquid Glass look and optional see-through material; keep awake with timers and
  triggers.
- **0.4:** the lid action (power off/restart on lid close) with a one-password root helper and a hook
  script.
- **0.5:** the helper became a LaunchDaemon (password once, ever); Dimble-parity layout editor,
  middle click, type-to-find; HTTP(S) probes; faster dashboard; physical-footprint memory.
- **0.6:** automatic updates; the Wi-Fi memory leak fixed; the keep awake menu bar module; data usage;
  shortcuts on every Mac.
- **0.7:** the app was renamed **Top Frame**.
- **0.8:** AI-agent keep-awake, more triggers, charge limit, per-app data usage, the speed test.
- **0.8.1:** ping over TCP 443 for VPNs that block ICMP.
- **0.9:** sensors like Stats (fans, power, voltages, currents, clocks), Dimble extras, and lid
  extras (cut power, Lid Page, preview, test, report).
- **0.10:** Simple view and Numbers only; keep awake password fixed; simpler settings and dashboard.
- **0.11:** about 40% less menu bar CPU; tiles open their details; compact tiles; copy; keep awake and
  the timer accept any length or a clock time.
- **0.12:** battery cycle care with avoided-cycle estimates.
- **0.13:** new icons; the dashboard opens about 6x faster; pin, Settings search, network reliability,
  the restart reminder, session extension, pause anywhere, and Copy Stats.

#### Fixes

- **0.13.0:** changing the Lid Action from the menu while the menu was updating could freeze the menu
  bar; a lid preview countdown could replace a real one and the Lid Page stayed open; a save from an
  open Settings window could switch Pause, Hide, text-only or lid options back to an old value, and
  closing Settings within a quarter second lost the last change; a corrupt settings file was silently
  replaced by defaults (now kept as `settings.json.bad`) and two saves could clobber each other; CPU
  and alerts could read 100% after a pause or sleep; Bluetooth devices disappeared four ticks out of
  five and the first Processes list showed lifetime totals; starting a timer said "Could not start"
  and a timed session said "process stopped"; the "agent finished" notification never fired for a
  quiet agent; custom DNS stayed queued and was not restored after portal → offline → online; a host
  like `httpbin.org` was treated as a web URL, one bad UTF-8 byte blanked a reading, and a failed
  `nettop` was booked as a burst; `topframe://` links could quit the app or point `layout` at device
  files; disk rows with the same name overwrote each other, a ping target with no answers showed
  "0.0 ms", and the Lid report copy and find-app row now say when they fail; the release workflow
  refuses a mismatched tag and the installer reports a missing asset.
- **0.13.1:** the Network card showed only the unit ("M/s"), never the number; the Settings sidebar
  icons sat in a corner and the sidebar scrolled sideways.
- **0.11.4:** a CPU or memory value could read "-0%"; latencies of 9.95-9.99 ms read "10.0ms" and a
  missing value read "NaNms"; a second outage inside the cooldown said "down" but never "back"; a TCP
  fallback host that went down was connected to twice per probe; the "Timer finished" notification
  could be lost; a process named "PID" dropped rows; the Processes list was rebuilt every 2 s and a
  click on Quit could miss.
- **0.11.1 security:** `topframe://` links could arm the lid action or change the charge limit (now
  refused); installing the power helper copied files from a temp folder while the password dialog
  waited (files now travel inside the admin command); quitting a process cast the pid through 32 bits
  (a crafted 4294967295 became -1, signalling every process you own); a host starting with `-` was
  passed to `traceroute` as an option.
- **0.11.1 fixes:** hiding or revealing from the dashboard flashed every hidden icon; the "Mac is
  running hot" alert never fired unless the Temperature module or the keep-awake heat limit was set;
  the dashboard's disk rates spiked on open; the timer said "0 minutes are up".
- **0.10.0:** menu bar icons could vanish because click-away fired on clicks inside another app's
  menu; keeping awake with the lid closed asked for a password every session; "Find a menu bar app"
  was blank; the tray now hands memory back right after a process or icon read.
- **0.9.1:** with Hide on, Top Frame looked like it never started; it now places its items first and
  hides two seconds later.
- **0.7.1:** the dashboard never loaded its data (it locked settings twice and froze); the Wi-Fi module
  only got data while the dashboard was open and showed 4 bars when disconnected; the Wi-Fi name
  needed Location Services and was never asked for; settings silently dropped later changes; a manual
  keep-awake stop restarted a second later; status chips were drawn with the wrong style; the
  dashboard always opened on the main display.
- **0.6.0:** every Wi-Fi reading leaked CoreWLAN request objects (82 in 24 s, then none) and the app
  kept growing.
- **0.4.0:** the Wi-Fi keep-awake trigger only worked while the dashboard was open.
- **0.3.0:** the dashboard waited for its first frame before showing; first-run welcome; the release
  pipeline builds a styled universal DMG.