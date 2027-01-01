# Causon

![license](https://img.shields.io/badge/license-Apache--2.0-blue)
![version](https://img.shields.io/badge/version-0.1.0-green)
![rust](https://img.shields.io/badge/rust-stable%2C%20edition%202024-orange)
![cpu](https://img.shields.io/badge/runtime-CPU%20only-black)

Causon is a CPU-only Rust CLI and library for directed information analysis of stationary multi-column series. It estimates transfer entropy from a source column to a target column with discrete, ordinal, kernel, or KSG estimators, evaluates full-series or rolling windows, and reports each estimate with a seeded surrogate p-value and Benjamini-Hochberg q-value. Directed information is evidence, not proof of causation.

## What it does

- Reads CSV with a header row or JSONL objects, detected from the first non-whitespace byte.
- Computes transfer entropy with `discrete`, `ordinal`, `kernel`, or `ksg` estimators.
- Evaluates one full-series window by default or rolling windows with `--window` and optional `--hop`, which defaults to the window length.
- Generates seeded circular-shift or IAAFT surrogates and reports empirical p-values with Benjamini-Hochberg q-values across rows.
- Writes JSONL schema `v:1` or deterministic TSV with `--format table`, and optional per-window timing to stderr with `--verbose`.
- Produces byte-identical output for the same input, options, and seed.

## Quick start

Prerequisites: stable Rust with edition 2024 support. No GPU is required. The benchmark check needs GNU time and `taskset`. `cargo deny check` needs `cargo-deny`. Packaging needs `cargo-sbom`.

Run from the repository root:

```bash
cat > series.csv <<'EOF'
X,Y
0,0
1,1
0,0
1,1
0,0
1,1
0,0
1,1
EOF
cargo build --release --locked
./target/release/causon analyze series.csv --source X --target Y
```

`causon analyze` prints one JSONL row with default options (discrete estimator, lags `1,1`, 199 surrogates, seed `0`, alpha `0.05`, format `jsonl`):

```json
{"v":1,"window":{"start":0,"end":8},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":0,"alpha":0.05,"estimate":0.0,"p_value":1.0,"q_value":1.0}
```

Exit codes are `0` for success, `1` for data or I/O errors, and `2` for usage errors.

## Trust and limits

Analysis assumes a stationary series and does not test stationarity or establish a causal mechanism.

- Estimator settings other than lags are fixed. Ordinal uses order 3, step 1, and stable embedding. Kernel uses a box kernel, bandwidth 1.0, and step 1, so results depend on series scale. KSG uses k=3 and noise 0.0 through `infomeasure 0.7.0`.
- KSG ignores configured lags, history, and step. Output rows record the configured lags without lag sensitivity.
- Surrogate p-values use `(1 + count(surrogate >= observed)) / (surrogates + 1)`. Constant series produce identical surrogates for any seed.
- Rolling windows are half-open `[start, end)`. Trailing incomplete windows are dropped. A window longer than the series is a data error.
- JSON Schema cannot express `window.end > window.start` or reject non-finite numbers. The CLI and window iterator enforce both.
- Peak RSS stays at or below 131072 KiB (128 MiB) for the two 1,000,000-sample discrete cases. See [benches/README.md](benches/README.md).

## Results

Null calibration passes for all four estimators at alpha `0.05` with fixed seeds.

| Estimator | Calibration |
| --- | --- |
| `discrete` | pass |
| `ordinal` | pass |
| `kernel` | pass |
| `ksg` | pass |

False-positive counts, the 9-per-estimator bound, and the reproduction command are in [src/stats/README.md](src/stats/README.md#calibration).

Benchmark hardware, methodology, measured results, reproduction commands, regression checks, and the peak-RSS budget are in [benches/README.md](benches/README.md).

## Development

The test suite has 128 tests. Run the development checks from the repository root:

```bash
cargo build --locked --all-targets
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo deny check
cargo build --release --locked
bash benches/bench.sh --check
```

## Packaging and release

`scripts/release.sh <target>` builds a locked release for `x86_64-unknown-linux-gnu` or `aarch64-apple-darwin` and writes three files under `dist/`:

- `causon-0.1.0-<target>.tar.gz`
- `causon-0.1.0-<target>.spdx.json` (SPDX 2.3 SBOM)
- `causon-0.1.0-<target>.SHA256SUMS`

The archive contains the `causon` binary, supporting files, and an inner `SHA256SUMS` under `causon-0.1.0-<target>/`. Checksums use `sha256sum` or `shasum`. The script does not publish or upload artifacts.

`.github/workflows/release.yml` runs the script for tag `v0.1.0` or manual dispatch, builds `x86_64-unknown-linux-gnu` on `ubuntu-24.04` and `aarch64-apple-darwin` on `macos-15`, and uploads the three files as workflow artifacts. See [scripts/README.md](scripts/README.md) for prerequisites, package layout, and behavior.

## Documentation

- [src/README.md](src/README.md): module map, public API, types, and defaults.
- [src/cli/README.md](src/cli/README.md): command surface, options, behavior, determinism, and exit codes.
- [src/error/README.md](src/error/README.md): error variants, display format, and exit codes.
- [src/input/README.md](src/input/README.md): CSV and JSONL formats, column typing, errors, and API.
- [src/estimate/README.md](src/estimate/README.md): estimator parameters, adapters, guards, and errors.
- [src/window/README.md](src/window/README.md): full-series and rolling window bounds, iteration, and errors.
- [src/surrogate/README.md](src/surrogate/README.md): circular-shift, block shuffle, and IAAFT null generators.
- [src/stats/README.md](src/stats/README.md): empirical p-values, Benjamini-Hochberg adjustment, calibration, and examples.
- [src/report/README.md](src/report/README.md): report fields, JSONL and TSV formats, and schema examples.
- [benches/README.md](benches/README.md): benchmark script, synthetic input, hardware, measured results, and memory budget.
- [man/README.md](man/README.md): man page coverage, viewing, and installation.
- [completions/README.md](completions/README.md): Bash, Zsh, and Fish completion files and install paths.
- [schema/README.md](schema/README.md): JSON Schema v1 fields, constraints, validation, and limits.
- [scripts/README.md](scripts/README.md): release script usage, targets, package layout, artifacts, and workflow.

## License

Apache License 2.0. See [LICENSE](LICENSE).
