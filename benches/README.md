# benches

`benches/bench.sh` measures release binary runtime and peak RSS on deterministic synthetic series. `benches/baseline.json` stores hardware metadata, reference measurements, and the peak-RSS budget.

## Script

Run from the repository root:

```bash
bash benches/bench.sh [--write|--check]
```

No argument defaults to `--check`.

- `--write` generates the inputs, measures every case, enforces the 131072 KiB peak-RSS budget for the two 1,000,000-sample discrete cases, and replaces `benches/baseline.json`.
- `--check` generates the inputs, enforces the same budget, and compares every case with `benches/baseline.json`. On matching hardware, it exits non-zero when throughput drops more than 5% below baseline or peak RSS rises more than 5% above baseline. On different hardware, it warns and skips throughput and RSS regression checks while still enforcing the budget.

The release binary `target/release/causon`, GNU time at `/usr/bin/time`, and `taskset` from util-linux must exist. Missing prerequisites exit 1. `--check` exits 1 when `benches/baseline.json` is missing. An unknown mode or extra arguments exit 2.

## Synthetic input

Each generator uses a Park-Miller linear congruential generator, `state = state * 48271 % (2^31 - 1)`, with initial state 7 and two draws per sample. Discrete cases map draws to `0..3`. Continuous cases map draws into `[-1.0, 1.0]` with four decimal places. When the second draw modulo 100 is below 85, `Y` couples to the previous `X`: `(previous X + 1) mod 4` for discrete and the previous `X` value for continuous. Otherwise `Y` keeps its previous value for discrete and uses the current draw for continuous. No wall-clock seed or random device is used.

## Measurement

- Hardware: 13th Gen Intel(R) Core(TM) i9-13900K, 32 logical threads, 33387212800 bytes RAM.
- Each repetition is pinned to the first allowed CPU with `taskset`. `benches/baseline.json` records `pinned_cpu` 0.
- Five repetitions per case report median elapsed time and median peak RSS measured by `/usr/bin/time -f '%e %M'`.
- Throughput is `samples / elapsed_seconds`, printed to two decimals.
- All cases run with `--source X --target Y --lags 1,1 --seed 0 --format jsonl`. Discrete cases use 199 surrogates and continuous cases use 19. The rolling case uses `--window 50000 --hop 50000`. Other cases use one full-series window.
- Peak-RSS budget: 131072 KiB (128 MiB) for `discrete_1000000` and `discrete_rolling_1000000`.

## Results

Lower elapsed time, lower peak RSS, and higher throughput are better. Bold marks the better value in the comparable 1,000,000-sample discrete pair and the comparable 5,000-sample pair. Rows with different sample count or surrogate count are not ranked.

| Case | Samples | Estimator | Surrogates | Window/hop | Elapsed s | Throughput samples/s | Peak RSS KiB | Losses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `discrete_50000` | 50000 | `discrete` | 199 | none | 0.20 | 250000.00 | 6456 | none measured |
| `discrete_1000000` | 1000000 | `discrete` | 199 | none | 4.66 | 214592.27 | 43452 | none measured |
| `discrete_rolling_1000000` | 1000000 | `discrete` | 199 | 50000/50000 | **3.97** | **251889.17** | **13664** | none measured |
| `ordinal_50000` | 50000 | `ordinal` | 19 | none | 11.24 | 4448.40 | 12152 | none measured |
| `kernel_5000` | 5000 | `kernel` | 19 | none | 3.62 | 1381.22 | 9904 | bandwidth fixed 1.0 |
| `ksg_5000` | 5000 | `ksg` | 19 | none | **1.17** | **4273.50** | **5856** | configured lags ignored by infomeasure |

All continuous cases finish in under 30 s. Both 1,000,000-sample discrete cases stay under the 131072 KiB peak-RSS budget.

## Known limitations and losses

- KSG ignores configured lags, history, and step in `infomeasure 0.7.0`. `ksg_5000` records lags 1,1 without lag sensitivity.
- Kernel uses a fixed box-kernel bandwidth of 1.0, so results depend on series scale.
- Continuous cases use 19 surrogates and discrete cases use 199.
- No benchmark case measures runtime reduction.
- `none measured` in the Losses column means no loss was measured for that case.

## Reproduction

From the repository root:

```bash
cargo build --release --locked
bash benches/bench.sh --check
```

To replace `benches/baseline.json` with new measurements, run `bash benches/bench.sh --write`.

## Related documentation

- [Project README](../README.md)
- [CLI reference](../src/cli/README.md)
- [Report reference](../src/report/README.md)
- [Source overview](../src/README.md)
- [License](../LICENSE)
