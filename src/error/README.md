# Causon Errors

## Variants

`CausonError` carries three variants:

| Variant | Payload | Exit code | Meaning |
| --- | --- | --- | --- |
| `Io(std::io::Error)` | Standard I/O error | `1` | File or stream I/O failure |
| `Data(String)` | Message | `1` | Invalid or unusable input data |
| `Usage(String)` | Message | `2` | Invalid command usage or configuration |

## Exit Codes

| Code | Meaning |
| --- | --- |
| `0` | Success |
| `1` | Data or I/O error |
| `2` | Usage error |

`Display` prints one message per line. User data errors do not panic.

## Usage Error Sources

`Config::validate` returns usage errors for:

- Empty `source` or `target`.
- Non-finite `alpha` or `alpha` outside `(0, 1)`.
- `window` equal to `Some(0)`.
- `hop` equal to `Some(0)`.
- `hop` set without `window`.
- Any zero lag value.
- Zero `surrogates`.

## Current CLI Errors

- Invalid command values and `--hop` without `--window` produce usage errors with exit code `2`.
- Valid `analyze` arguments parse and validate `Config`, then produce a data error with exit code `1` because no estimator pipeline is attached.
- I/O failures during file access produce `Io` errors with exit code `1`.

## Related Documentation

- [Project README](../../README.md)
- [CLI reference](../cli/README.md)
- [Library source overview](../README.md)
