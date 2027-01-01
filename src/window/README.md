# window

Half-open window iteration for full-series and rolling analysis. Implemented in [`mod.rs`](mod.rs).

## Window model

`causon::window::WindowIter` yields complete analysis windows over a series of length `n`. Window bounds are half-open `[start, end)`, so a window covers observation indices `start..end` and has length `end - start`. Windows are emitted in increasing start order.

Full-series analysis uses `window: None`. For `n > 0`, it yields one window `[0, n)`. An empty series yields no windows.

Rolling analysis uses a window length `W` and hop `H`. Starts are `0, H, 2 * H, ...` and each end is `start + W`. Only complete windows with `end <= n` are yielded. Trailing incomplete windows are dropped.

## API

`WindowIter::new(len: usize, window: Option<usize>, hop: Option<usize>) -> Result<Self, CausonError>` constructs the iterator. Its `Item` is `WindowBounds` with public `start: usize` and `end: usize` fields.

| Item | Kind | Role |
| --- | --- | --- |
| `causon::window::WindowIter` | Iterator | Yields half-open `[start, end)` bounds for complete windows |
| `causon::WindowBounds` | Struct | `start` and `end` window indices, re-exported from the crate root |

Rules:

- When `W` is set and `H` is unset, hop defaults to `W`.
- `W` must be greater than zero and `H` must be greater than zero.
- `H` is valid only when `W` is set.
- Window iteration is overflow-safe. Bound arithmetic uses checked addition, cannot wrap, and never yields invalid bounds.
- Direct construction with zero window, zero hop, or hop without window returns `CausonError::Data`.
- `analyze` returns `CausonError::Data` when no complete window exists, including when the window is longer than the series.
- `analyze` consumes `WindowIter` sequentially and retains one report row per complete window.
- `Config::validate` maps invalid CLI configuration values, including zero window or hop and hop without window, to `CausonError::Usage` with exit code `2` before the input file is opened.

## Bounds

| Series length `n` | Window `W` | Hop `H` | Complete windows |
| --- | --- | --- | --- |
| `0` | unset | unset | none |
| `8` | unset | unset | `[0, 8)` |
| `8` | `4` | unset | `[0, 4)`, `[4, 8)` |
| `8` | `4` | `4` | `[0, 4)`, `[4, 8)` |
| `8` | `4` | `2` | `[0, 4)`, `[2, 6)`, `[4, 8)` |
| `9` | `4` | `2` | `[0, 4)`, `[2, 6)`, `[4, 8)` |
| `3` | `4` | `2` | none. `analyze` returns `Data`. |

Each window bound maps to the report `window.start` and `window.end` fields in [report/README.md](../report/README.md) and to the `window_start` and `window_end` table columns.

## Errors

| Condition | Variant | Exit code |
| --- | --- | --- |
| Zero window or zero hop in `WindowIter::new` | `Data` | `1` |
| Hop without window in `WindowIter::new` | `Data` | `1` |
| No complete window during `analyze`, including window longer than the series | `Data` | `1` |
| Zero window or hop in `Config::validate` (CLI configuration or direct `analyze`) | `Usage` | `2` |
| Hop without window in `Config::validate` | `Usage` | `2` |

Direct `WindowIter::new` use reports invalid constructor values as `CausonError::Data` with exit code `1`. `Config::validate` reports invalid configuration values as `CausonError::Usage` with exit code `2`. `analyze` calls `Config::validate` before window iteration.

## Related documentation

- [Project README](../../README.md)
- [Source overview](../README.md)
- [Error reference](../error/README.md)
- [CLI reference](../cli/README.md)
- [Estimate reference](../estimate/README.md)
- [Report reference](../report/README.md)
- [Stats reference](../stats/README.md)
