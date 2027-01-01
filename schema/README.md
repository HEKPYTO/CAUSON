# schema

`schema/causon-v1.schema.json` is the JSON Schema draft 2020-12 contract for one JSONL row emitted by `causon analyze`. Its `$id` is `urn:causon:schema:v1`.

## Fields

The schema requires 13 fields in output order and sets `additionalProperties` to `false` for rows. `window` also sets `additionalProperties` to `false`.

| Field | Type | Constraint |
| --- | --- | --- |
| `v` | integer | const `1` |
| `window` | object | required `start` and `end`, integers `>= 0` |
| `source` | string | non-empty source column name |
| `target` | string | non-empty target column name |
| `measure` | string | const `transfer_entropy` |
| `estimator` | string | enum `discrete`, `ordinal`, `kernel`, `ksg` |
| `lags` | array of two integers | exactly two items, each `>= 1` |
| `surrogates` | integer | `>= 1` |
| `seed` | integer | `>= 0` |
| `alpha` | number | `> 0` and `< 1`, finite in CLI validation |
| `estimate` | number | transfer entropy estimate |
| `p_value` | number | `> 0` and `<= 1` |
| `q_value` | number | `> 0` and `<= 1` |

## Limits

- JSON Schema cannot express `window.end > window.start`. The CLI and window iterator enforce half-open bounds with `end > start`.
- JSON Schema cannot reject non-finite numbers. The CLI validates `alpha` as finite and rejects non-finite estimates.
- The schema validates one JSONL row at a time. JSONL is newline-delimited, not a JSON array.

## Validation

Validate each non-empty JSONL line with a JSON Schema draft 2020-12 validator. This example requires Python 3 and the `jsonschema` package, and reads `report.jsonl` from the repository root:

```bash
python3 -c 'import json, sys; from jsonschema import Draft202012Validator; schema = json.load(open("schema/causon-v1.schema.json")); validate = Draft202012Validator(schema).validate; [validate(json.loads(line)) for line in sys.stdin if line.strip()]' < report.jsonl
```

The command exits non-zero on the first invalid row and prints nothing for valid rows.

## Related documentation

- [Project README](../README.md)
- [Report reference](../src/report/README.md)
- [CLI reference](../src/cli/README.md)
