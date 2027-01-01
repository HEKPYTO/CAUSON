# Causon Window

## Overview

`causon::window::WindowIter` yields complete analysis windows over a series. Window bounds are half-open `[start, end)`, so a window covers observation indices `start..end` and has length `end - start`.

Full-series analysis uses one window `[0, n)` where `n` is the series length. Rolling analysis uses a window length `W` and hop `H`, producing starts `0, H, 2 * H, ...` and corresponding ends `start + W`. Only complete windows with `end <= n` are yielded; trailing incomplete windows are dropped. Windows are emitted in increasing start order.

## Public API

| Item | Kind | Role |
| --- | --- | --- |
| `causon::window::WindowIter` | Iterator | Yields half-open `[start, end)` bounds for complete windows |

- When `W` is set and `H` is unset, hop defaults to `W`.
- `W` must be greater than zero and `H` must be greater than zero.
- `H` is valid only when `W` is set.
- Window iteration is overflow-safe: bound arithmetic cannot wrap, and invalid bounds are never yielded.
- Direct construction or iteration with a zero window, zero hop, or hop without window returns `CausonError::Data`.
- `analyze` returns `CausonError::Data` when no complete window exists, including when the window is longer than the series.

`Config::validate` maps invalid CLI configuration values, including zero window or hop and hop without window, to `CausonError::Usage` (exit code `2`) before the input file is opened. Direct `WindowIter` use reports invalid construction values as `CausonError::Data` (exit code `1`).

## Bounds

| Series length `n` | Window `W` | Hop `H` | Complete windows |
| --- | --- | --- | --- |
| `8` | unset | unset | `[0, 8)` |
| `8` | `4` | `4` | `[0, 4)`, `[4, 8)` |
| `8` | `4` | `2` | `[0, 4)`, `[2, 6)`, `[4, 8)` |
| `9` | `4` | `2` | `[0, 4)`, `[2, 6)`, `[4, 8)` |
| `3` | `4` | `2` | none; `Data` error in `analyze` |

Each window bound maps to the report `window.start` and `window.end` fields in [report/README.md](../report/README.md) and to the `window_start` and `window_end` table columns.

## Errors

| Condition | Variant | Exit code |
| --- | --- | --- |
| Zero window or zero hop in `WindowIter` | `Data` | `1` |
| Hop without window in `WindowIter` | `Data` | `1` |
| No complete window during `analyze`, including window longer than series | `Data` | `1` |
| Zero window or hop in CLI configuration | `Usage` | `2` |
| Hop without window in CLI configuration | `Usage` | `2` |

## Related Documentation

- [Project README](../../README.md)
- [Library source overview](../README.md)
- [CLI reference](../cli/README.md)
- [Error reference](../error/README.md)
- [Estimate reference](../estimate/README.md)
- [Report reference](../report/README.md)
- [Stats reference](../stats/README.md)
