# Plugins

A plugin is a small script that adds one reading to Top Frame: free disk space, a build result, a
Pi-hole counter. It shows as text in the menu bar with a dropdown, on the dashboard, or both. Plugins
need macOS.

- [Use the plugins that come with Top Frame](#the-store)
- [Add one from somewhere else](#add-one-from-somewhere-else)
- [Write your own](PLUGIN-AUTHORING.md), starting from the [template](plugin-template/)

## The store

**Settings › Plugins** lists the 38 plugins that ship with Top Frame. Click **Install**, fill in the
settings if it has any, and switch it on. It starts switched off.

Each one is checked before a release: the manifest is valid, it runs inside the sandbox, its output can
be read, and it does not print secrets. A plugin runs for a moment and exits, so it does not add to Top
Frame's own memory.

| Plugin | What it shows |
| --- | --- |
| **System** | |
| Free disk space | Free space on the startup disk, with a warning under 10% |
| Disk activity | Reads and writes of the startup disk |
| Memory pressure | Memory macOS can still use, and what uses the rest |
| Swap used | Memory macOS moved to the disk |
| GPU load | How busy the graphics processor is |
| CPU temperature, Fan speed | Temperature, throttling, fan revolutions |
| Uptime and load | Time since the last restart and average load |
| Chip and cores, macOS version | What this Mac is and runs |
| **Battery** | |
| Battery health, Battery plus | Health, cycles, charger power, last night's drain |
| Charging a device | Charging speed of a phone or other USB-C device on the Mac, its battery level, and what that costs the Mac |
| **Network** | |
| Local IP address, Public IP address * | Addresses, router, VPN |
| Server check * | Whether a server answers on a port, and how fast |
| Website check * | Whether your websites answer without an error, and since when one is down |
| Tailscale * | Connected or not, devices online |
| **Developer** | |
| GitHub Actions *, GitHub notifications * | The runs of the newest commit, unread notifications |
| Service status * | Whether GitHub, Claude, Cloudflare, npm and others report a problem |
| Docker containers * | What is running, and what is failing |
| Homebrew updates * | Outdated formulae |
| JSON value * | One value from any JSON address |
| **Security** | |
| Firewall, System protection | Whether macOS's protections are on |
| Certificate expiry * | Days left on the certificates of your servers |
| Pi-hole * | Blocked today |
| **Data and more** | |
| Stocks *, Crypto price * | Prices and today's change |
| Exchange rates * | What your currency is worth in others |
| News feed (RSS) *, Hacker News * | New items |
| Daylight *, Moon phase | Sunrise, sunset, the moon |
| Backup age | Time since your last backup |
| Ask My Mac * | Answers from your own history. [Guide](../ASK-MY-MAC.md) |
| Top Frame Detect | Whether our AI-text checker is installed |

\* uses the network. Every other plugin is blocked from it.

**Settings of a plugin.** Tokens and passwords are kept in a file only your user can read, and are cut
out of anything the plugin prints. They are never shown again after you save them.
A plugin that is on runs again as soon as you save.

**Updates.** When Top Frame brings a newer version of a plugin, its row offers the update. Your settings
stay. If the new version needs a permission the old one did not have, it is switched off until you switch
it on again.

**Where plugins appear.** In the menu bar, and with two switches in Settings › Plugins also on the
Overview and in the Tools tab. Only plugins that are switched on appear.

**When something is wrong.** The plugin's row shows the last run, how long it took and its error text. A
plugin that takes too long is paused until you switch it on again.

## Add one from somewhere else

Top Frame checks only the plugins in its store. For anything else you decide whether you trust it. The
sandbox still applies, and you see what it asks for before you switch it on.

| What you enter in Settings › Plugins | What happens |
| --- | --- |
| **An app's name**, such as `kiosk` | Top Frame writes a small bridge to that app on your Mac. Nothing is downloaded. [Apps that work](COMPATIBLE-APPS.md) |
| **A folder** with `plugin.json` and a script | It is copied. The only way to add a plugin that needs the network or your recordings |
| **Pasted JSON** | The manifest plus a `script` field in one text. No network, no recordings, 64 KiB at most |
| **`gallery:disk-free`** | A script from this repository, checked against a fixed SHA-256 before it is saved |

The same from the command line:

```console
$ topframe plugin install ~/my-plugin     # a folder, an app's name, or gallery:ID
$ topframe plugin enable my-plugin
$ topframe plugin run my-plugin           # run it once now
$ topframe plugin list                    # everything as JSON
$ topframe plugin gallery                 # what the gallery has
$ topframe plugin clear-cache my-plugin
$ topframe plugin remove my-plugin        # also deletes its settings
```

A pasted plugin looks like this:

```json
{
  "id": "hello",
  "name": "Hello",
  "entry": "hello.sh",
  "render": "menu-bar",
  "script": "#!/bin/sh\necho Hello\necho ---\necho 'Open the site | href=https://example.com'\n"
}
```

## What a plugin can and cannot do

Every run happens in macOS's sandbox. If the sandbox is not available, the plugin does not run. That is
also why there are no plugins on Windows and Linux.

- **Read:** system folders, Homebrew's folders and its own folder. Not your home folder.
- **Write:** only its own cache, 16 MiB at most.
- **Network:** only if it says so (`permissions.network`). This includes programs on your own Mac.
- **Your recordings:** only if it says so (`permissions.data`), and read only. Never your settings, which can hold webhook
  secrets, your clipboard history or your scratchpad.
- **Click targets:** web links, or the one app it names. Never a command.

## For maintainers: the gallery

`gallery/index.json` and each script in `gallery/plugins/` are pinned by SHA-256 to one release tag in
`src-tauri/src/plugins.rs`. To add an entry, add the script and its hash to the index, then move the pin to
the next release tag together with the index's new hash. A test fails until both match.
