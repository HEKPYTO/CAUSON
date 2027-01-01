# Causon Errors

## Variants

`CausonError` carries three variants:

| Variant | Payload | Exit code | Meaning |
| --- | --- | --- | --- |
| `Io(std::io::Error)` | Standard I/O error | `1` | File or stream I/O failure |
| `Data(String)` | Message | `1` | Invalid or unusable input data, window bounds, or estimation result |
| `Usage(String)` | Message | `2` | Invalid command usage or configuration |

## Display

`Display` formats each variant on one line:

| Variant | Format |
| --- | --- |
| `Io` | `io error: <message>` |
| `Data` | `data error: <message>` |
| `Usage` | `usage error: <message>` |

Embedded newlines in the message are collapsed to spaces. `std::error::Error::source` returns the inner `std::io::Error` for `Io` and `None` for `Data` and `Usage`. `From<std::io::Error>` converts into `CausonError::Io`.

## Exit Codes

| Code | Meaning |
| --- | --- |
| `0` | Success, including `--help` and `--version` |
| `1` | Data or I/O error |
| `2` | Usage error |

`CausonError::exit_code` maps `Io` and `Data` to `1` and `Usage` to `2`. On failure, the CLI writes the formatted error as one stderr line and emits no stdout. Data errors do not panic.

## Usage Error Sources

Usage errors with exit code `2` come from:

- Invalid CLI values: malformed `--lags`, invalid numeric or enum arguments, missing required arguments, zero `--window` or `--hop`, `--hop` without `--window`, zero lag values, zero `--surrogates`, non-finite `--alpha`, or `--alpha` outside `(0, 1)`.
- `Config::validate` failures: empty `source` or `target`, non-finite or out-of-range `alpha`, `window` equal to `Some(0)`, `hop` equal to `Some(0)`, `hop` without `window`, zero lag values, or zero `surrogates`.

All estimators, rolling window settings, and output formats are supported. Invalid configuration is rejected before the input file is opened.

## Data and I/O Error Sources

- `Io` errors cover input file open and read failures.
- `Data` errors cover empty input, malformed CSV or JSONL content, missing or invalid selected column values, missing, wrong-kind, mismatched, empty, or short selected columns, no complete window, a window longer than the series, a series too short for the estimator or lags, and a non-finite observed estimate.
- A non-finite surrogate estimate during `analyze` returns `Data`.
- `window::WindowIter` returns `Data` for zero window, zero hop, or hop without window; window iteration is overflow-safe and `analyze` returns `Data` when no complete window exists.
- `surrogate::circular_shift_indices` returns `Data` when `len < 2`.
- `surrogate::block_shuffle` returns `Data` when `block_len == 0`.
- `surrogate::iaaft_surrogate` returns `Data` on failed generation or a non-finite value.
- `stats::empirical_p_value` returns `Data` when `surrogates == 0` or `exceedances > surrogates`.
- `stats::benjamini_hochberg` returns `Data` when any p-value is non-finite or outside `(0, 1]`.

CLI configuration errors for zero window or hop and hop without window exit `2`. Runtime data checks, including no complete window and a window longer than the series, exit `1`.

Malformed JSONL input exits `1` with empty stdout and one stderr line starting `data error: `. Running `causon analyze missing.csv --source X --target Y --alpha 1.5` exits `2` before the input file is opened, with empty stdout and one stderr line starting `usage error: `.

See [input/README.md](../input/README.md) for input rules, [estimate/README.md](../estimate/README.md) for estimator guards, [window/README.md](../window/README.md) for window bounds and errors, [surrogate/README.md](../surrogate/README.md) for null generator guards, [stats/README.md](../stats/README.md) for statistical guards, and [cli/README.md](../cli/README.md) for command behavior.

## Related Documentation

- [Project README](../../README.md)
- [CLI reference](../cli/README.md)
- [Library source overview](../README.md)
- [Input reference](../input/README.md)
- [Estimate reference](../estimate/README.md)
- [Window reference](../window/README.md)
- [Surrogate reference](../surrogate/README.md)
- [Stats reference](../stats/README.md)
- [Report reference](../report/README.md)
