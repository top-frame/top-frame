# JSON value

Shows one value from any web address that answers with JSON: a home sensor, a build number, your own service.

Turn it on in **Settings › Plugins**. It refreshes every 2 minutes.

## Sample output

```text
21.5 °C
---
Value: 21.5 °C
Path: living_room.temperature
URL: http://sensor.local/state.json
```

## Settings

| Setting | What it does |
| --- | --- |
| Web address (`JSON_API_URL`) | The address, starting with `http://` or `https://`. Required |
| Where the value is (`JSON_API_PATH`) | Where the value is, with dots: `data.temperature`, or `items.0.name` for the first item of a list (`items[0].name` works too). Required |
| Unit (`JSON_API_UNIT`) | Text added after the value, for example ` °C` |
| Access token (`JSON_API_TOKEN`) | Optional: an access token, sent as `Authorization: Bearer …`. For a service that wants another header, write the whole one: `X-API-Key: abc123` |

## Good to know

- Network: only the address you set, every 2 minutes.
- A name and password in the address, and everything after `?`, are hidden in the menu, in case they hold a key.
- JSON `null` is shown as `null`; only a path that does not exist gets the “no value” marker. Values, units, paths and display URLs are flattened so they cannot add rows.
- For Home Assistant: the address `http://homeassistant.local:8123/api/states/sensor.living_room`, the path `state`, and a long-lived access token from your profile there.
- The token goes only to the address you set; a redirect is not followed. Over `http://` it can be read on the way, so use that only in your own network.
- It cannot read keys that contain a dot. For that, copy this folder and edit the script: see the [plugin guide](../../docs/PLUGINS.md).
