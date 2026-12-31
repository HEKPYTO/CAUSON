# Causon Input

## API

`read_table(path, &[(name, ColumnKind)])` reads named columns from a CSV or JSONL file and returns `Result<Table, CausonError>`.

| Type | Definition or role |
| --- | --- |
| `ColumnKind` | `Discrete` or `Continuous` selects the column type |
| `Column` | `Column::Discrete(Vec<i32>)` or `Column::Continuous(Vec<f64>)` |
| `Table` | Typed column collection passed to `analyze` |

Each requested column name maps to one `Column`. A discrete column holds `i32` values; a continuous column holds `f64` values. File open and read failures return `CausonError::Io`. Format, header, line, and selected value failures return `CausonError::Data`.

## Format Detection

Format is auto-detected by the first non-whitespace byte:

| First non-whitespace byte | Format |
| --- | --- |
| `{` | JSONL |
| Any other byte | CSV |

Empty input is a data error.

## CSV

CSV input is parsed with the `csv` crate with headers enabled.

- Header names must match requested column names exactly.
- An empty header or a duplicate header is a data error for the whole file, including when the affected column is not selected.
- A row with the wrong number of fields is a data error.
- Selected column values are trimmed of ASCII whitespace before numeric parsing.
- An empty trimmed value in a selected column is a data error.
- A non-numeric selected value is a data error.
- `ColumnKind::Discrete` values parse as `i32`; `ColumnKind::Continuous` values parse as `f64`.
- Unselected columns are ignored, even when their values are malformed.
- Missing selected columns are data errors.

Example:

```csv
X,Y
0,0
1,1
0,0
1,1
```

## JSONL

Each line must contain one JSON object.

- Blank lines are data errors.
- A line that is not a JSON object is a data error.
- Every selected key must exist in each object and must be non-null.
- `ColumnKind::Discrete` requires an integer JSON number fitting `i32`. Numbers written with a fraction or exponent, such as `1.0` and `1e2`, are rejected even when numerically integral.
- `ColumnKind::Continuous` requires a finite JSON number.
- Extra keys are ignored.
- Missing selected keys, null selected values, wrong value types, and non-finite continuous values are data errors.

Example:

```json
{"X":0,"Y":0}
{"X":1,"Y":1}
{"X":0,"Y":0}
{"X":1,"Y":1}
```

## Errors

| Condition | Variant | Exit code |
| --- | --- | --- |
| File open or read failure | `Io` | `1` |
| Empty input, malformed CSV or JSONL, invalid selected value, or missing selected column | `Data` | `1` |

See [error/README.md](../error/README.md) for display format and exit codes.

## Related Documentation

- [Project README](../../README.md)
- [Library source overview](../README.md)
- [CLI reference](../cli/README.md)
- [Estimate reference](../estimate/README.md)
- [Report reference](../report/README.md)
