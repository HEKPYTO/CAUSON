# schema

`schema/causon-v1.schema.json` is the JSON Schema draft 2020-12 contract for one JSONL row emitted by `causon analyze`. Its `$id` is `urn:causon:schema:v1`.

## Fields

The schema requires 13 fields in output order and sets `additionalProperties` to `false` for rows. `window` also sets `additionalProperties` to `false`.

| Field | Type | Constraint |
| --- | --- | --- |
| `v` | integer | const `1` |
| `window` | object | required `start` and `end`, integers `>= 0` |
| `source` | string | source column name containing at least one non-whitespace character |
| `target` | string | target column name containing at least one non-whitespace character |
| `measure` | string | const `transfer_entropy` |
| `estimator` | string | enum `discrete`, `ordinal`, `kernel`, `ksg` |
| `lags` | array of two integers | exactly two items, each `>= 1`; each item `<= 8` when `estimator` is `kernel`; array is `[1, 1]` when `estimator` is `ksg` |
| `surrogates` | integer | `>= 1` and `<= 1,000,000` |
| `seed` | integer | `>= 0` and `<= 9,007,199,254,740,991` (2^53 - 1) |
| `alpha` | number | `> 0` and `< 1`, finite in CLI validation; recorded only and does not filter or flag rows |
| `estimate` | number | transfer entropy estimate |
| `p_value` | number | `> 0` and `<= 1` |
| `q_value` | number | `> 0` and `<= 1` |

## Limits

- JSON Schema cannot express `window.end > window.start`. The CLI and window iterator enforce half-open bounds with `end > start`.
- JSON Schema cannot reject non-finite numbers. The CLI validates `alpha` as finite and rejects non-finite estimates.
- `seed` is capped at 2^53 - 1 so emitted integers stay exactly representable as IEEE 754 doubles and safe in JavaScript JSON consumers. Larger `u64` seeds cannot be emitted by the CLI.
- The schema validates one JSONL row at a time. JSONL is newline-delimited, not a JSON array.

## Validation

The repository checks schema structure and emitted field order with Rust integration tests:

```bash
cargo test --locked --test packaging
```

The repository does not bundle a JSON Schema draft 2020-12 validator for arbitrary rows. To validate a report produced by `causon`, split the JSONL into one non-empty JSON object per line with Bash and pass each object to any external draft 2020-12 validator that accepts a local schema file. The validator should reject any row missing a required field, adding an unexpected field, or violating a field constraint or estimator-specific `lags` rule.

## Related documentation

- [Project README](../README.md)
- [Report reference](../src/report/README.md)
- [CLI reference](../src/cli/README.md)
