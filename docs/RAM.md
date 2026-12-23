# Memory and CPU

All numbers are the *footprint* that `footprint(1)` reports, which Activity Monitor calls Memory. `ps` shows a
number several times larger because it counts framework pages that all apps share. They were measured on one
Mac (M3 Max, 96 GB). Yours will differ with the readings you show, the sensors and the number of ping hosts.

## 5.0 beta

| What | Result | How |
| --- | --- | --- |
| Menu bar process at idle | **16 MB** | `footprint -p` on the running app, 22 December 2026 |
| Menu bar process in everyday use | **13 MB** after 12 hours | `footprint` on the running app, macOS 27.3, 22 December 2026 |
| Processor time | 153 seconds in those 12 hours, about 0.35% of one core | `ps -o time,etime` on the same process |

5.0 uses macOS's space-efficient heap, which is where most of the difference to the older numbers comes from.

## 1.0 release candidate

Measured on macOS 27.2.1 with CPU, memory and ping items, a local ping target and no dashboard standby. The
2.x releases are built the same way and were not measured again.

| What | Footprint |
| --- | --- |
| Tray process at a fresh idle | **19 MB**, 9 threads |
| Tray process with Settings open | 23 MB |
| Settings process | 27 MB |
| Additional WebKit helpers | About 65 MB together |
| After closing Settings | **22 MB**, zero new WebKit helpers remaining |

The menu bar process used about 0.30 CPU seconds in 33 seconds of idle sampling in this run.

## What keeps it small

1. No web view in the tray process (see ARCHITECTURE.md).
2. `opt-level = "s"`, fat LTO, `panic = "abort"`, stripped.
3. Tauri without default features (no brotli, no dynamic ACL), two tokio workers, a 1 MB sampler stack.
4. Selective refreshes. Heavy reads respond to visible modules, an open window, or enabled monitoring options.
5. `malloc_zone_pressure_relief` after start-up and after every UI close.

## Reproduce

```bash
cargo build --manifest-path src-tauri/Cargo.toml --release --features custom-protocol
scripts/measure-ram.sh src-tauri/target/release/barwatch
```
