# input

CSV and JSONL readers that return typed `Table` columns for `analyze`. Implemented in [`mod.rs`](mod.rs).

## API

`read_table(path: &Path, columns: &[(&str, ColumnKind)]) -> Result<Table, CausonError>` reads the requested columns from a CSV or JSONL path, including non-UTF-8 paths and non-seekable paths such as FIFOs and `/dev/stdin`. Format detection replays the sniffed prefix without seeking.

| Type | Definition or role |
| --- | --- |
| `ColumnKind` | `Discrete` or `Continuous`, selecting the column type and parser |
| `Column` | `Column::Discrete(Vec<i32>)` or `Column::Continuous(Vec<f64>)` |
| `Table` | `BTreeMap<String, Column>` holding the requested columns keyed by name |
| `MAX_LEADING_PREFIX_BYTES` | `65_536`, the maximum leading ASCII whitespace bytes allowed during format detection |
| `MAX_JSONL_LINE_BYTES` | `16_777_216`, the maximum JSONL record line content length in bytes excluding the trailing line feed |

Each requested column name maps to one `Column`. Unrequested columns are not stored. When the same column name appears more than once in the request, the last requested kind determines the returned column. Every request entry is still parsed, so an earlier duplicate kind can still reject a value. A discrete column holds `i32` values. A continuous column holds `f64` values. File open and read failures return `CausonError::Io`. Format, header, line, and selected value failures return `CausonError::Data`. Error messages include the path and, where available, line, column, or header context.

## Format detection

Format is detected from the first byte that is not ASCII whitespace after stripping an optional UTF-8 BOM for CSV or JSONL. Format detection buffers the sniffed prefix and replays it to the parser without seeking, so non-seekable paths such as FIFOs and `/dev/stdin` work:

| First non-whitespace byte | Format |
| --- | --- |
| `{` | JSONL |
| Any other byte | CSV |

Empty input and whitespace-only input return `CausonError::Data`. Format detection stores at most `MAX_LEADING_PREFIX_BYTES` (64 KiB, 65,536 bytes) of leading ASCII whitespace; the UTF-8 BOM does not count toward the limit. A further leading whitespace byte returns `CausonError::Data` (`excessive leading whitespace`).

## CSV

CSV input is parsed with the `csv` crate with headers enabled, exact field counts, and no header trimming.

- Header names must be valid UTF-8, non-empty, and unique for the whole file. Empty, duplicate, or non-UTF-8 headers are data errors, including when the affected column is not selected.
- Header names must match requested column names exactly and are not trimmed. Missing selected headers are data errors.
- Every row must have the same number of fields as the header. Short or long rows are data errors with line context.
- Blank lines outside quoted fields are data errors with path and line context. Blank lines inside quoted multiline fields are part of the field value and remain valid. A single normal trailing newline is accepted.
- Selected values are trimmed of ASCII whitespace before numeric parsing. Quoted selected values are unquoted by the CSV parser and then trimmed.
- An empty or whitespace-only selected value is a data error.
- `ColumnKind::Discrete` parsed values must be `i32` values. `ColumnKind::Continuous` parsed values must be finite `f64` values. Non-numeric, overflowing, and non-finite values are data errors.
- Unselected columns are ignored, including malformed values and quoted embedded commas. A structurally invalid CSV file still fails.

Example:

```csv
X,Y
0,0
1,1
0,0
1,1
```

## JSONL

Each line must contain one JSON object. A record line may contain at most `MAX_JSONL_LINE_BYTES` (16 MiB, 16,777,216 bytes) of content, excluding its trailing line feed; a longer line returns `CausonError::Data`. There is no row-count or file-size cap.

- Blank and whitespace-only lines are data errors.
- Duplicate top-level keys are data errors with path, line, and key, including keys that resolve to the same name through JSON escapes. Duplicate keys are rejected even when the key is not selected.
- Malformed JSON and non-object lines are data errors with path and line context, plus a column position where available.
- Every selected key must exist in each object and must be non-null.
- `ColumnKind::Discrete` requires an integer JSON number fitting `i32`. Numbers written with a fraction or exponent, such as `1.0` and `1e2`, are rejected even when numerically integral. Out-of-range integers are rejected. The JSON parser represents negative zero as a floating-point number, so `-0` is rejected; write `0` instead.
- `ColumnKind::Continuous` requires a finite JSON number. Wrong value types and non-finite numbers are data errors.
- Extra keys are ignored, including arbitrary values under those keys, except duplicate keys are rejected.
- Invalid UTF-8 lines are data errors.
- Lines longer than 16 MiB excluding the trailing line feed are data errors.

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
| Empty input, excessive leading whitespace, JSONL line longer than 16 MiB, CSV blank line outside quoted fields, malformed CSV or JSONL, duplicate top-level JSONL key, invalid header or selected value, missing selected column, or non-finite continuous value | `Data` | `1` |

See [error/README.md](../error/README.md) for display format and exit codes.

## Related documentation

- [Project README](../../README.md)
- [Source overview](../README.md)
- [CLI reference](../cli/README.md)
- [Estimate reference](../estimate/README.md)
- [Report reference](../report/README.md)
- [Error reference](../error/README.md)
