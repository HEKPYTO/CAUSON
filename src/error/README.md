# error

Typed errors for `causon`, their display format, and exit code mapping. Implemented in [`mod.rs`](mod.rs).

## Variants

| Variant | Payload | Exit code | Meaning |
| --- | --- | --- | --- |
| `Io(std::io::Error)` | Standard I/O error | `1` | File or stream I/O failure |
| `Data(String)` | Message | `1` | Invalid or unusable input data, window bounds, or estimation result |
| `Usage(String)` | Message | `2` | Invalid command usage or configuration |

## Display and source

| Variant | `Display` format |
| --- | --- |
| `Io` | `io error: <message>` |
| `Data` | `data error: <message>` |
| `Usage` | `usage error: <message>` |

`Display` joins embedded newlines with spaces, escapes control characters, and replaces U+2028 and U+2029 with spaces, so each error prints on one line without raw control bytes. `std::error::Error::source` returns the inner `std::io::Error` for `Io` and `None` for `Data` and `Usage`. `From<std::io::Error>` converts an I/O error into `CausonError::Io`.

`CausonError::exit_code` maps `Io` and `Data` to `1` and `Usage` to `2`.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success, including `-h`, `--help`, `-V`, `--version`, and `help` |
| `1` | Data or I/O error |
| `2` | Usage error or argument parsing error |

Successful non-verbose runs have empty stderr. For errors detected before output begins, including input, configuration, and analysis failures, `main` prints the formatted error as one stderr line and emits no stdout. Errors returned after output begins, including a broken stdout pipe, exit `1` and can leave partial stdout; with `--verbose`, timing lines are written to stderr before report output, so a later output error can leave timing lines plus the error line on stderr. If stderr itself fails, the error print is skipped. Data errors do not panic.

## Usage errors

`CausonError::Usage` with exit code `2` comes from:

- `AnalyzeArgs::into_config` when `--lags` has invalid syntax or a wrong number of parts.
- `Config::validate` when `source` or `target` is whitespace-only, `alpha` is non-finite or outside `(0, 1)`, `window` or `hop` is `Some(0)`, `hop` is set without `window`, either lag is zero, `estimator` is `Kernel` with either lag above 8, `estimator` is `Ksg` with any lag pair other than `1,1`, `seed` is above `MAX_SEED` (9,007,199,254,740,991), `surrogates` is zero or above `MAX_SURROGATES` (1,000,000), or `format` is `Table` and `source` or `target` contains any ASCII control character (including tab, carriage return, newline, vertical tab, form feed, and escape) or U+0085, U+2028, or U+2029.

`MAX_SURROGATES` (`1,000,000`) is public and re-exported from the crate root. `MAX_SEED` (`9,007,199,254,740,991`) is public as `causon::config::MAX_SEED`.

`Cli::run` calls `AnalyzeArgs::into_config`, which calls `Config::validate`, before opening the input file; `analyze` validates again after reading the `Table`. The CLI writes `usage error: <message>` to stderr and emits no stdout. In the CLI, argument parsing also rejects missing required options, unknown flags, and invalid numeric or enum arguments before configuration validation. Argument parsing exits `2` and prints a usage message to stderr.

`--window 0`, `--hop 0`, `--hop` without `--window`, `--surrogates 0`, surrogate counts above 1,000,000, zero lag values, kernel lags outside 1 through 8, ksg lags other than 1,1, seeds above 9,007,199,254,740,991, whitespace-only `--source` and `--target`, table-format column names containing ASCII control characters or U+0085, U+2028, or U+2029, and non-finite or out-of-range `--alpha` exit `2` before the input file is opened.

## Data and I/O errors

`Io` errors with exit code `1` cover input file open and read failures and output write failures for stdout and stderr. Input I/O messages include the path.

`Data` errors with exit code `1` cover:

- Input format and parsing failures from [input/README.md](../input/README.md): empty input, more than 64 KiB of leading ASCII whitespace during format detection, JSONL record lines longer than 16 MiB, malformed CSV or JSONL content, empty, duplicate, or non-UTF-8 CSV headers, blank CSV lines outside quoted fields, duplicate top-level JSONL keys, missing selected columns, wrong CSV field counts, blank JSONL lines, non-object JSONL lines, missing or null selected keys, wrong JSON value types, invalid selected values, non-finite continuous values, invalid UTF-8 in CSV headers or selected values, and invalid UTF-8 JSONL lines.
- Column checks in `analyze`: missing, wrong-kind, empty, or mismatched-length selected columns.
- Window iteration in [window/README.md](../window/README.md): `WindowIter::new` rejects zero window, zero hop, and hop without window. `analyze` returns `Data` when no complete window exists, including when the window is longer than the series. Window iteration is overflow-safe.
- Estimation in [estimate/README.md](../estimate/README.md): a series shorter than `max(L, K) + 1` for `discrete`, `max(L, K) + 3` for `ordinal` and `kernel`, or `max(L, K) + 5` for `ksg`, kernel lags outside 1 through 8 in a direct adapter call, and a non-finite observed estimate. KSG returns 0.0 for constant source or target columns after the length guard.
- Surrogates in [surrogate/README.md](../surrogate/README.md): `circular_shift_indices` rejects `len < 2`, `block_shuffle` rejects `block_len == 0`, and `iaaft_surrogate` rejects empty input or non-finite input values. A non-finite surrogate estimate during `analyze` returns `Data`.
- Statistics in [stats/README.md](../stats/README.md): `empirical_p_value` rejects `surrogates == 0` and `exceedances > surrogates`. `benjamini_hochberg` rejects any p-value that is non-finite or outside `(0, 1]`.

CLI configuration errors, including zero window or hop, hop without window, kernel lags above 8, ksg lags other than 1,1, seeds above 9,007,199,254,740,991, surrogates outside 1 through 1,000,000, and table column names containing ASCII control characters or U+0085, U+2028, or U+2029, exit `2` before the input file is opened. Runtime data checks, including no complete window and a window longer than the series, exit `1`.

## Examples

Malformed JSONL input exits `1` with empty stdout and one stderr line starting `data error: `.

With the release binary built from the repository root, running `./target/release/causon analyze missing.csv --source X --target Y --alpha 1.5` exits `2` before the input file is opened, with empty stdout and one stderr line starting `usage error: `.

## Related documentation

- [Project README](../../README.md)
- [Source overview](../README.md)
- [CLI reference](../cli/README.md)
- [Input reference](../input/README.md)
- [Estimate reference](../estimate/README.md)
- [Window reference](../window/README.md)
- [Surrogate reference](../surrogate/README.md)
- [Stats reference](../stats/README.md)
- [Report reference](../report/README.md)
