# Causon Errors

## Variants

`CausonError` carries three variants:

| Variant | Payload | Exit code | Meaning |
| --- | --- | --- | --- |
| `Io(std::io::Error)` | Standard I/O error | `1` | File or stream I/O failure |
| `Data(String)` | Message | `1` | Invalid or unusable input data or estimation result |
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

- Invalid CLI values: malformed `--lags`, invalid numeric or enum arguments, missing required arguments, zero `--window` or `--hop`, zero lag values, zero `--surrogates`, non-finite `--alpha`, or `--alpha` outside `(0, 1)`.
- `Config::validate` failures: empty `source` or `target`, non-finite or out-of-range `alpha`, `window` equal to `Some(0)`, `hop` equal to `Some(0)`, `hop` without `window`, zero lag values, or zero `surrogates`.
- Unsupported `analyze` settings: estimator other than `discrete`, `format: table`, or a set `window` or `hop`.

Unsupported settings are rejected before the input file is opened.

## Data and I/O Error Sources

- `Io` errors cover input file open and read failures.
- `Data` errors cover empty input, malformed CSV or JSONL content, missing or invalid selected column values, missing, wrong-kind, mismatched, empty, or short selected columns, a series too short to form embedding rows, and a non-finite observed estimate.
- A non-finite surrogate estimate during `analyze` returns `Data`.
- `surrogate::circular_shift_indices` returns `Data` when `len < 2`.
- `surrogate::block_shuffle` returns `Data` when `block_len == 0`.
- `stats::empirical_p_value` returns `Data` when `surrogates == 0` or `exceedances > surrogates`.
- `stats::benjamini_hochberg` returns `Data` when any p-value is non-finite or outside `(0, 1]`.

See [input/README.md](../input/README.md) for input rules, [estimate/README.md](../estimate/README.md) for estimator guards, [surrogate/README.md](../surrogate/README.md) for null generator guards, [stats/README.md](../stats/README.md) for statistical guards, and [cli/README.md](../cli/README.md) for command behavior.

## Related Documentation

- [Project README](../../README.md)
- [CLI reference](../cli/README.md)
- [Library source overview](../README.md)
- [Input reference](../input/README.md)
- [Estimate reference](../estimate/README.md)
- [Surrogate reference](../surrogate/README.md)
- [Stats reference](../stats/README.md)
- [Report reference](../report/README.md)
