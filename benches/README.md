# Causon Benchmarks

## Script

`benches/bench.sh` measures release CLI performance and peak memory from the repository root using GNU time. The baseline file is `benches/baseline.json`.

- `bash benches/bench.sh --write` regenerates `benches/baseline.json`.
- `bash benches/bench.sh --check` enforces the matching-hardware 5% throughput and RSS regression check and the 131072 KiB peak-RSS budget for the two 1,000,000-sample discrete cases. On different hardware, it warns on regression while enforcing the budget.

## Synthetic Input

Synthetic data comes from a fixed Park-Miller linear congruential generator:

`state = state * 48271 % (2^31 - 1)`

The generator is deterministic and uses a fixed initial state, so repeated runs receive the same input series. No wall-clock seed or random device is used.

## Measurement

- Hardware: 13th Gen Intel(R) Core(TM) i9-13900K, 32 logical threads, 33387212800 bytes RAM.
- The first allowed CPU is pinned (`pinned_cpu 0`).
- Five repetitions report median elapsed time and median peak RSS measured by GNU time.
- The release CLI runs the benchmark cases.
- Peak RSS budget: 131072 KiB (128 MiB) for the two 1,000,000-sample discrete cases.

## Results

Lower elapsed time and lower peak RSS are better; higher throughput is better. Bold marks the better measured value within the comparable 1,000,000-sample discrete pair and the comparable 5,000-sample pair; rows differing in sample count or surrogate count are not ranked.

| Case | Samples | Estimator | Surrogates | Window/hop | Elapsed s | Throughput samples/s | Peak RSS KiB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `discrete_50000` | 50000 | `discrete` | 199 | none | 0.20 | 250000.00 | 6456 |
| `discrete_1000000` | 1000000 | `discrete` | 199 | none | 4.66 | 214592.27 | 43452 |
| `discrete_rolling_1000000` | 1000000 | `discrete` | 199 | 50000/50000 | **3.97** | **251889.17** | **13664** |
| `ordinal_50000` | 50000 | `ordinal` | 19 | none | 11.24 | 4448.40 | 12152 |
| `kernel_5000` | 5000 | `kernel` | 19 | none | 3.62 | 1381.22 | 9904 |
| `ksg_5000` | 5000 | `ksg` | 19 | none | **1.17** | **4273.50** | **5856** |

All continuous cases finish in under 30 s. Both 1,000,000-sample discrete cases stay under the 131072 KiB peak-RSS budget.

All benchmark cases use lags 1,1. infomeasure 0.7.0 KSG ignores configured lags, history, and step, so the KSG case has no lag-sensitivity claim.

## Reproduction

From the repository root:

```bash
cargo build --release
bash benches/bench.sh --write
bash benches/bench.sh --check
```

GNU time must be installed. `--write` regenerates the baseline file; `--check` verifies regression and budget checks and exits non-zero when a check fails.

## Related Documentation

- [Project README](../README.md)
- [CLI reference](../src/cli/README.md)
- [Report reference](../src/report/README.md)
- [Module overview](../src/README.md)
- [License](../LICENSE)
