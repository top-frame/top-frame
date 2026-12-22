# Fan speed

How fast the fans turn.

Turn it on in **Settings › Plugins**. It refreshes every 1 minute.

## Sample output

```text
Fan 1350 rpm
---
Fan 1: 1200 rpm
Fan 2: 1350 rpm
```

## Good to know

- The number comes from Top Frame itself: plugins cannot read the sensors. That is why it has the `data` permission.
- MacBook Air has no fan and shows `No fan`. Many Macs stop their fans while cool and show `Fan off`.
- Needs Top Frame 5.0 or later.
