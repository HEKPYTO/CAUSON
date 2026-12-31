# Causon CLI

## Command Surface

```text
causon analyze <INPUT> --source COL --target COL [--window N] [--hop N] [--estimator discrete|ordinal|kernel|ksg] [--lags L,K] [--surrogates N] [--alpha 0.05] [--seed N] [--format jsonl|table]
```

Analysis assumes stationary series. Results report directed information, not proof of causation.

## Options

| Option | Value | Default | Behavior |
| --- | --- | --- | --- |
| `<INPUT>` | Path | Required | Input series file |
| `--source COL` | Non-empty string | Required | Source column name |
| `--target COL` | Non-empty string | Required | Target column name |
| `--window N` | Positive integer | Unset | Window length in observations; unset uses the full series |
| `--hop N` | Positive integer | Unset, or window when `--window` is set | Hop length between windows; requires `--window` |
| `--estimator` | `discrete`, `ordinal`, `kernel`, `ksg` | `discrete` | Transfer entropy estimator |
| `--lags L,K` | Exactly two positive integers | `1,1` | Comma-separated lag pair |
| `--surrogates N` | Positive integer | `199` | Number of seeded surrogates |
| `--alpha 0.05` | Finite float in `(0, 1)` | `0.05` | Significance threshold |
| `--seed N` | Unsigned 64-bit integer | `0` | Surrogate seed |
| `--format` | `jsonl`, `table` | `jsonl` | Output format |
| `--help` | Flag | Not applicable | Prints usage and exits `0` |
| `--version` | Flag | Not applicable | Prints version and exits `0` |

## Behavior

- `causon analyze` parses arguments into `Config` and calls `Config::validate`.
- `--help` exits `0`. Help text lists every option and enum value and states that results report directed information, not proof of causation.
- `--version` exits `0`.
- Invalid values and `--hop` without `--window` exit `2` with a usage error. Invalid values include empty `--source` or `--target`, non-positive `--window` or `--hop`, zero lag values, zero `--surrogates`, non-finite `--alpha`, and `--alpha` outside `(0, 1)`.
- `--lags` takes exactly two positive integers in `L,K` form.
- With `--window` set and `--hop` unset, hop defaults to the window value.
- With `--window` unset, analysis covers the full series and `--hop` is not allowed.
- Valid `analyze` arguments parse and validate `Config`, then exit `1` with a data error because no estimator pipeline is attached. No estimates or report rows are emitted in this state.
- User data errors do not panic.

## Exit Codes

| Code | Meaning |
| --- | --- |
| `0` | Success, including `--help` and `--version` |
| `1` | Data or I/O error |
| `2` | Usage error |

See [error/README.md](../error/README.md) for error variants and [report/README.md](../report/README.md) for the report schema.
