# benches

`benches/bench.sh` measures release binary runtime and peak RSS on deterministic synthetic series. `benches/baseline.json` stores hardware metadata, reference measurements, and the peak-RSS budget.

## Script

Run from the repository root:

```bash
bash benches/bench.sh [--write|--check]
```

No argument defaults to `--check`.

- `--write` generates the inputs, measures every case, enforces the 131072 KiB peak-RSS budget for the three budget cases, and replaces `benches/baseline.json`.
- `--check` generates the inputs, enforces the same budget, and compares every case with `benches/baseline.json`. On matching hardware and a quiet host, it exits non-zero when throughput drops more than 5% below baseline or median RSS rises more than 5% above baseline. On different hardware, it warns and skips throughput and RSS regression checks while still enforcing the budget. Peak RSS above 131072 KiB fails for budget cases on any hardware.

The release binary `target/release/causon`, GNU time at `/usr/bin/time`, `date` with nanosecond `%N` support (GNU coreutils), and `taskset` from util-linux must exist. Missing prerequisites exit 1. `--check` exits 1 when `benches/baseline.json` is missing or fails validation. An unknown mode or extra arguments exit 2.

GitHub-hosted CI hardware differs from the baseline hardware in `benches/baseline.json`, so the CI `bench` job enforces the 128 MiB peak-RSS budget and skips throughput and RSS regression comparison. The 5% regression gate is a local gate for hardware matching the baseline record (CPU model, threads, RAM bytes, and pinned CPU) on a quiet host with no competing builds or tests. CI is budget-only.

## Synthetic input

Each generator uses a Park-Miller linear congruential generator, `state = state * 48271 % (2^31 - 1)`, with initial state 7 and two draws per sample. Discrete cases map draws to `0..3`. Continuous cases map draws into `[-1.0, 1.0]` with four decimal places. When the second draw modulo 100 is below 85, `Y` couples to the previous `X`: `(previous X + 1) mod 4` for discrete and the previous `X` value for continuous. Otherwise `Y` keeps its previous value for discrete and uses the current draw for continuous. No wall-clock seed or random device is used.

## Measurement

- Hardware: 13th Gen Intel(R) Core(TM) i9-13900K, 32 logical threads, 33387212800 bytes RAM.
- Each repetition is pinned to the first allowed CPU with `taskset`. `benches/baseline.json` records `pinned_cpu` 0.
- Each case runs seven repetitions. Wall time uses `date +%s%N` immediately before and after each pinned invocation; GNU time provides only per-run maximum RSS with `/usr/bin/time -f '%M'`.
- `elapsed_seconds` is the minimum elapsed time across the seven repetitions. Throughput is `samples / elapsed_seconds`, printed to two decimals. Minimum elapsed is used because scheduling interference and transient frequency drops only add time, so the fastest repetition tracks unloaded CPU speed with less variance than the median while keeping the 5% threshold. `--write` and `--check` use the same minimum-of-seven aggregation.
- Per case, `peak_rss_kib` in `benches/baseline.json` is the median of the seven per-run maximum RSS values and `max_rss_kib` is the maximum. The peak-RSS budget compares `max_rss_kib` so any repetition above 131072 KiB fails; the 5% RSS regression check compares the median values.
- All cases run with `--source X --target Y --lags 1,1 --seed 0 --format jsonl`. Discrete cases use 199 surrogates and continuous cases use 19. The rolling case uses `--window 50000 --hop 50000`. The many-window case uses 200000 samples with 1 surrogate and `--window 100 --hop 1`, producing 199901 rows. Other cases use one full-series window.
- Peak-RSS budget: 131072 KiB (128 MiB) for `discrete_1000000`, `discrete_rolling_1000000`, and `discrete_many_windows_200000`. `Report` retains all window rows per the frozen API; the CLI streams JSONL rows after Benjamini-Hochberg adjustment. The many-window case guards this retained-row path.

## Results

Lower elapsed time, lower peak RSS, and higher throughput are better. Bold marks the better value in the comparable 1,000,000-sample discrete pair and the comparable 5,000-sample pair. Rows with different sample count, surrogate count, or window settings are not ranked.

| Case | Samples | Estimator | Surrogates | Window/hop | Elapsed s | Throughput samples/s | Median RSS KiB | Max RSS KiB | Losses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `discrete_50000` | 50000 | `discrete` | 199 | none | 0.328442 | 152233.68 | 6592 | 6812 | none measured |
| `discrete_1000000` | 1000000 | `discrete` | 199 | none | 4.688341 | 213295.08 | 43832 | 43944 | none measured |
| `discrete_rolling_1000000` | 1000000 | `discrete` | 199 | 50000/50000 | **4.078973** | **245159.72** | **13976** | **14304** | none measured |
| `discrete_many_windows_200000` | 200000 | `discrete` | 1 | 100/1 | 1.717118 | 116474.24 | 62328 | 62488 | none measured |
| `ordinal_50000` | 50000 | `ordinal` | 19 | none | 11.471393 | 4358.67 | 13492 | 13696 | none measured |
| `kernel_5000` | 5000 | `kernel` | 19 | none | 3.738748 | 1337.35 | 10840 | 11252 | bandwidth fixed 1.0 |
| `ksg_5000` | 5000 | `ksg` | 19 | none | **1.310286** | **3815.96** | **6468** | **6760** | KSG lags fixed at 1,1; other lag pairs rejected |

All continuous cases finish in under 30 s per repetition on baseline hardware. The three budget cases stay at or below 131072 KiB maximum RSS.

## Null calibration

Null calibration runs 100 independent trials per estimator at alpha 0.05 with fixed deterministic seeds and deterministic output. False positives are rows with `p_value <= 0.05`; each estimator is bounded at 9 or fewer. Method and test command are in [Stats calibration](../src/stats/README.md#calibration).

| Estimator | Trials | Alpha | False positives | Bound |
| --- | --- | --- | --- | --- |
| `discrete` | 100 | 0.05 | 8 | <= 9 |
| `ordinal` | 100 | 0.05 | 5 | <= 9 |
| `kernel` | 100 | 0.05 | 2 | <= 9 |
| `ksg` | 100 | 0.05 | 1 | <= 9 |

## Known limitations and losses

- KSG lags are fixed at 1,1 and other lag pairs are rejected as usage errors. KSG ignores history and step in `infomeasure 0.7.0`; `ksg_5000` records lags 1,1 without lag sensitivity.
- Kernel uses a fixed box-kernel bandwidth of 1.0, so results depend on series scale.
- Continuous cases use 19 surrogates and discrete cases use 199.
- No benchmark case measures runtime reduction.
- `none measured` in the Losses column means no loss was measured for that case.
- Throughput and median-RSS regression checks require matching baseline hardware and a quiet host. CI enforces only the peak-RSS budget.

## Reproduction

From the repository root:

```bash
cargo build --release --locked
bash benches/bench.sh --check
```

To replace `benches/baseline.json` with new measurements, run `bash benches/bench.sh --write` on a quiet host matching the baseline hardware.

## Related documentation

- [Project README](../README.md)
- [CLI reference](../src/cli/README.md)
- [Report reference](../src/report/README.md)
- [Source overview](../src/README.md)
- [License](../LICENSE)
