# scripts

`release.sh` builds and packages one release target into `dist/`.

## Usage

Run from the repository root:

```bash
scripts/release.sh x86_64-unknown-linux-gnu
```

Supported target is `x86_64-unknown-linux-gnu`. Missing or extra arguments, or an unsupported target, exit 2. The script exits non-zero when a prerequisite is missing, the repository root lacks `Cargo.toml`, or a build or packaging step fails.

## Prerequisites

- `bash` and `awk`.
- Rust toolchain with the selected target installed (`cargo`). `Cargo.toml` sets `rust-version = "1.92"`, and the release workflow uses Rust 1.101.0.
- `cargo-sbom`.
- `tar` and `gzip`.
- `sha256sum` or `shasum`.

The release workflow installs `cargo-sbom` version `0.10.0`. The script prefers `sha256sum` when both exist.

## Behavior

- Reads `<version>` from `[package] version` in `Cargo.toml`.
- Builds with `cargo build --release --locked --target <target>`.
- Stages the package tree under `causon-<version>-<target>/`, including the binary, root `README.md` and `LICENSE`, man page, completions, schema, and 14 nested README files under their repository paths. Writes an inner `SHA256SUMS` over every staged file except `SHA256SUMS` itself, and checks it with `sha256sum -c` or `shasum -a 256 -c`.
- Archives the package tree as `.tar.gz` and generates an SPDX 2.3 JSON SBOM with `cargo sbom --output-format spdx_json_2_3 --cargo-package causon`.
- Writes an outer `.SHA256SUMS` over the archive and SBOM and checks it.
- Moves the archive, SBOM, and outer sums to `dist/`, replacing files with the same names and keeping other files. A temporary `mktemp -d` work directory is removed on exit.
- Does not publish or upload artifacts.

## Package layout

The archive root is `causon-<version>-<target>/`. `<version>` is the `[package] version` from `Cargo.toml` (`0.1.0`).

```text
causon-<version>-<target>/
  causon
  README.md
  LICENSE
  man/causon.1
  man/README.md
  completions/causon.bash
  completions/_causon
  completions/causon.fish
  completions/README.md
  schema/causon-v1.schema.json
  schema/README.md
  src/README.md
  src/cli/README.md
  src/error/README.md
  src/estimate/README.md
  src/input/README.md
  src/report/README.md
  src/stats/README.md
  src/surrogate/README.md
  src/window/README.md
  benches/README.md
  scripts/README.md
  SHA256SUMS
```

## Artifacts

| File under `dist/` | Contents |
| --- | --- |
| `causon-<version>-<target>.tar.gz` | Gzip-compressed package tree |
| `causon-<version>-<target>.spdx.json` | SPDX 2.3 JSON SBOM |
| `causon-<version>-<target>.SHA256SUMS` | SHA-256 sums for the archive and SBOM |

## Release workflow

[.github/workflows/release.yml](../.github/workflows/release.yml) runs `scripts/release.sh` for a matrix of targets:

| Runner | Target |
| --- | --- |
| `ubuntu-24.04` | `x86_64-unknown-linux-gnu` |

The workflow triggers on `workflow_dispatch` and on pushes of tag `v0.1.0`. It sets `contents: read` permissions, uses pinned action commits and `persist-credentials: false`, installs Rust 1.101.0, adds the target, installs `cargo-sbom` `0.10.0` unless that version is already present, runs the script, and uploads `causon-0.1.0-<target>` with the archive, SBOM, and checksum file as a workflow artifact. The package job has a 60-minute timeout. It does not create a release.

## Continuous integration

[.github/workflows/ci.yml](../.github/workflows/ci.yml) runs on pushes and pull requests with read-only `contents: read` permissions and pinned action commits. All jobs run on `ubuntu-latest`.

| Job | Timeout | Toolchain | Steps |
| --- | --- | --- | --- |
| `ci` | 30 minutes | Rust 1.101.0 with `clippy` and `rustfmt` | Build, format check, clippy with `-D warnings`, tests, reproducibility test, `analyze --help`, and `cargo deny check` |
| `bench` | 20 minutes | Rust 1.101.0 | Release build and `bash benches/bench.sh --check`; GitHub-hosted hardware differs from the baseline, so this enforces the 128 MiB peak-RSS budget and skips throughput and RSS regression comparison |
| `msrv` | 20 minutes | Rust 1.92.0 | `cargo check --locked --all-targets` |

## Related documentation

- [Project README](../README.md)
- [Man page](../man/README.md)
- [Completions](../completions/README.md)
- [JSON Schema](../schema/README.md)
- [Release workflow](../.github/workflows/release.yml)
- [License](../LICENSE)
