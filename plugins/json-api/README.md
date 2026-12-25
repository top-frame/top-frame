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
| `JSON_API_URL` | The address, starting with `http://` or `https://`. Required |
| `JSON_API_PATH` | Where the value is, with dots: `data.temperature`, or `items.0.name` for the first item of a list (`items[0].name` works too). Required |
| `JSON_API_UNIT` | Text added after the value, for example ` °C` |

## Good to know

- Network: only the address you set, every 2 minutes.
- A name and password in the address, and everything after `?`, are hidden in the menu, in case they hold a key.
- JSON `null` is shown as `null`; only a path that does not exist gets the “no value” marker. Values, units, paths and display URLs are flattened so they cannot add rows.
- It cannot send headers, sign in, or read keys that contain a dot. For more than that, copy this folder and edit the script: see the [plugin guide](../../docs/PLUGINS.md).
