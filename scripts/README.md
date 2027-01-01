# scripts

`release.sh` builds and packages one release target into `dist/`.

## Usage

Run from the repository root:

```bash
scripts/release.sh x86_64-unknown-linux-gnu
```

Supported target is `x86_64-unknown-linux-gnu`; no other target is built. Missing or extra arguments, or an unsupported target, exit 2. The script exits non-zero when a prerequisite is missing, the repository root lacks `Cargo.toml`, or a build or packaging step fails.

## Prerequisites

- `bash`, `awk`, and `date`.
- Rust 1.92 or newer with the `x86_64-unknown-linux-gnu` target installed (`cargo` and `rustc`). `Cargo.toml` sets `rust-version = "1.92"`, and the release workflow uses Rust 1.101.0.
- A C compiler (`cc`) and `make`.
- Network access during the first build on a clean target: the `openblas-src` build dependency downloads the upstream OpenBLAS 0.3.32 source archive from GitHub. `--locked` pins Cargo crates but not that out-of-band OpenBLAS source fetch.
- `cargo-sbom` 0.10.0.
- `jq`, `tar` (GNU tar for deterministic archive options), and `gzip`.
- `sha256sum` or `shasum`.
- `cargo-deny` 0.22.3 for the repository `cargo deny check` gate (not used by `release.sh`).

The release workflow installs `cargo-sbom` version `0.10.0`. CI installs `cargo-deny` version `0.22.3`. The script prefers `sha256sum` when both checksum tools exist.

`causon` runtime is CPU-only and the release binary does not link GPU libraries. The locked Cargo build graph includes `infomeasure 0.7.0` dependencies that transitively compile `wgpu`, `plotters`, and `openblas-src`; only the CPU estimator paths are used at runtime.

## Environment and reproducibility

- `release.sh` exports `RUST_FONTCONFIG_DLOPEN=1`. The repository `.cargo/config.toml` and the CI and release workflows set the same variable, so no manual value is needed.
- `CARGO_ENCODED_RUSTFLAGS` gains `--remap-path-prefix` entries mapping the Cargo home, repository root, rustc sysroot (`rustc --print sysroot`), and `RUSTUP_HOME` when set and nonempty to `/cargo`, `/causon`, `/rustc`, and `/rustup`; existing `RUSTFLAGS` entries are split and kept, and `RUSTFLAGS` is unset after encoding so paths with spaces remain single flags. The script exits non-zero when `CARGO_HOME` or `RUSTUP_HOME` is relative, or when `rustc --print sysroot` fails or prints an empty path. The release profile strips symbols.
- `SOURCE_DATE_EPOCH` defaults to `0`; if set, it must be a non-negative integer.
- The archive and SBOM are deterministic for the same commit, toolchain, target, and `SOURCE_DATE_EPOCH`; repeated runs produce byte-identical files.

## Behavior

- Reads `<version>` from `[package] version` in `Cargo.toml`.
- Builds with `cargo build --release --locked --target <target>`.
- Stages the package tree under `causon-<version>-<target>/`, including the binary, root `README.md` and `LICENSE`, man page, completions, schema, 14 nested README files under their repository paths, all `src/*.rs` and `src/*/*.rs` source files, `.github/workflows/*.yml`, `benches/bench.sh`, `benches/baseline.json`, and `scripts/release.sh`. Staging checks every relative Markdown link in staged `*.md` files: a link that escapes the package root or does not resolve in the staged tree aborts packaging.
- Writes an inner `SHA256SUMS` over every staged file except `SHA256SUMS` itself in sorted order, and checks it with `sha256sum -c` or `shasum -a 256 -c`.
- Creates the `.tar.gz` with GNU tar in POSIX format, sorted member names, fixed modification time from `SOURCE_DATE_EPOCH`, numeric owner and group `0`, normalized modes, and `gzip -n` without a gzip timestamp.
- Generates an SPDX 2.3 JSON SBOM with `cargo sbom --output-format spdx_json_2_3 --cargo-package causon` and normalizes it with `jq`: keeps packages emitted by `cargo-sbom` 0.10.0 that are in the `x86_64-unknown-linux-gnu` graph reported by `cargo metadata --locked --offline --filter-platform x86_64-unknown-linux-gnu` plus root `causon`, deduplicates file entries by SPDXID, drops relationships that reference removed packages, sorts packages and relationships, sets `creationInfo.created` from `SOURCE_DATE_EPOCH` in UTC, sets `creationInfo.comment` to the SBOM scope, and sets a deterministic document namespace. `cargo-sbom` 0.10.0 omits build-only dependencies such as `openblas-build`, `cc`, `pkg-config`, `cmake`, `aws-lc-rs`, `anyhow`, `bytes`, and `http`; the SBOM is not a complete build graph.
- Writes an outer `.SHA256SUMS` over the archive and SBOM in sorted order and checks it.
- Moves the archive, SBOM, and outer sums to `dist/`, replacing files with the same names and keeping other files. A temporary `mktemp -d` work directory is removed on exit.
- Does not publish or upload artifacts.

## License scope

`causon` is licensed under Apache-2.0. The repository `deny.toml` checks the `x86_64-unknown-linux-gnu` dependency graph and allows `Apache-2.0`, `MIT`, `ISC`, `BSD-3-Clause`, `Zlib`, `Unicode-3.0`, and `CDLA-Permissive-2.0`, with an `MPL-2.0` exception for `option-ext`. The SBOM describes packages emitted by `cargo-sbom` 0.10.0 in the Linux `x86_64-unknown-linux-gnu` target graph, not all-platform packages in `Cargo.lock` or build-only dependencies omitted by `cargo-sbom` 0.10.0.

## Package layout

The archive root is `causon-<version>-<target>/`. `<version>` is the `[package] version` from `Cargo.toml` (`0.1.0`).

```text
causon-<version>-<target>/
  causon
  README.md
  LICENSE
  SHA256SUMS
  .github/workflows/*.yml
  benches/README.md
  benches/bench.sh
  benches/baseline.json
  completions/causon.bash
  completions/_causon
  completions/causon.fish
  completions/README.md
  man/causon.1
  man/README.md
  schema/causon-v1.schema.json
  schema/README.md
  scripts/README.md
  scripts/release.sh
  src/README.md
  src/*.rs
  src/cli/README.md
  src/cli/mod.rs
  src/error/README.md
  src/error/mod.rs
  src/estimate/README.md
  src/estimate/mod.rs
  src/input/README.md
  src/input/mod.rs
  src/report/README.md
  src/report/mod.rs
  src/stats/README.md
  src/stats/mod.rs
  src/surrogate/README.md
  src/surrogate/mod.rs
  src/window/README.md
  src/window/mod.rs
```

## Artifacts

| File under `dist/` | Contents |
| --- | --- |
| `causon-<version>-<target>.tar.gz` | Deterministic gzip-compressed package tree |
| `causon-<version>-<target>.spdx.json` | Deterministic SPDX 2.3 JSON SBOM for packages emitted by `cargo-sbom` 0.10.0 in the Linux `x86_64-unknown-linux-gnu` target graph (not a complete build graph) |
| `causon-<version>-<target>.SHA256SUMS` | SHA-256 sums for the archive and SBOM |

## Release workflow

[.github/workflows/release.yml](../.github/workflows/release.yml) runs `scripts/release.sh` for one target:

| Runner | Target |
| --- | --- |
| `ubuntu-24.04` | `x86_64-unknown-linux-gnu` |

The workflow triggers on `workflow_dispatch` and on pushes of `v*` tags. A step derives the version from `Cargo.toml`; a tag push fails unless the pushed tag equals `v<version>`. Artifact name and upload paths use the derived version. The workflow sets `contents: read` permissions, uses pinned action commits and `persist-credentials: false`, installs Rust 1.101.0, adds the target, installs `cargo-sbom` `0.10.0` unless that version is already present, verifies the `cargo-sbom` version, runs the script, and uploads `causon-<version>-<target>` with the archive, SBOM, and checksum file as a workflow artifact. The package job has a 60-minute timeout. It does not create a GitHub Release.

## Continuous integration

[.github/workflows/ci.yml](../.github/workflows/ci.yml) runs on pushes and pull requests with read-only `contents: read` permissions and pinned action commits. All jobs run on `ubuntu-24.04`.

| Job | Timeout | Toolchain | Steps |
| --- | --- | --- | --- |
| `ci` | 30 minutes | Rust 1.101.0 with `clippy` and `rustfmt` | Build, format check, clippy with `-D warnings`, tests, reproducibility test, `analyze --help`, and `cargo deny check` with `cargo-deny` 0.22.3 |
| `bench` | 20 minutes | Rust 1.101.0 | Release build and `bash benches/bench.sh --check`; GitHub-hosted hardware differs from the baseline, so this enforces the 128 MiB peak-RSS budget and skips throughput and RSS regression comparison |
| `msrv` | 20 minutes | Rust 1.92.0 | `cargo check --locked --all-targets` |

## Related documentation

- [Project README](../README.md)
- [Man page](../man/README.md)
- [Completions](../completions/README.md)
- [JSON Schema](../schema/README.md)
- [Release workflow](../.github/workflows/release.yml)
- [License](../LICENSE)
