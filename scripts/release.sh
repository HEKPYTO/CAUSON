#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
    echo "usage: scripts/release.sh <x86_64-unknown-linux-gnu>" >&2
    exit 2
fi

target="$1"
case "${target}" in
    x86_64-unknown-linux-gnu)
        ;;
    *)
        echo "error: unsupported target: ${target}" >&2
        exit 2
        ;;
esac

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/.." && pwd)"
if [[ ! -f "${repo_root}/Cargo.toml" ]]; then
    echo "error: repository root Cargo.toml not found: ${repo_root}/Cargo.toml" >&2
    exit 1
fi
cd "${repo_root}"

for tool in awk bash cargo cargo-sbom tar gzip; do
    if ! command -v "${tool}" >/dev/null 2>&1; then
        echo "error: missing required tool: ${tool}" >&2
        exit 1
    fi
done

if command -v sha256sum >/dev/null 2>&1; then
    checksum_cmd=(sha256sum)
elif command -v shasum >/dev/null 2>&1; then
    checksum_cmd=(shasum -a 256)
else
    echo "error: missing required tool: sha256sum or shasum" >&2
    exit 1
fi

version="$(awk -F '"' '/^\[package\]/ { found = 1 } found && /^[[:space:]]*version[[:space:]]*=/ { print $2; exit }' Cargo.toml)"
if [[ -z "${version}" ]]; then
    echo "error: failed to read package version from Cargo.toml" >&2
    exit 1
fi

package_name="causon-${version}-${target}"
dist_dir="${repo_root}/dist"
mkdir -p "${dist_dir}"
rm -f \
    "${dist_dir}/${package_name}.tar.gz" \
    "${dist_dir}/${package_name}.spdx.json" \
    "${dist_dir}/${package_name}.SHA256SUMS"

tmp_root="${TMPDIR:-/tmp}"
work_dir="$(mktemp -d "${tmp_root%/}/causon-release.XXXXXX")"
trap 'rm -rf "${work_dir}"' EXIT
trap 'rm -f "${dist_dir}/${package_name}.tar.gz" "${dist_dir}/${package_name}.spdx.json" "${dist_dir}/${package_name}.SHA256SUMS"' ERR

cargo build --release --locked --target "${target}"

stage_dir="${work_dir}/${package_name}"

mkdir -p \
    "${stage_dir}/man" \
    "${stage_dir}/completions" \
    "${stage_dir}/schema" \
    "${stage_dir}/src" \
    "${stage_dir}/src/cli" \
    "${stage_dir}/src/error" \
    "${stage_dir}/src/estimate" \
    "${stage_dir}/src/input" \
    "${stage_dir}/src/report" \
    "${stage_dir}/src/stats" \
    "${stage_dir}/src/surrogate" \
    "${stage_dir}/src/window" \
    "${stage_dir}/benches" \
    "${stage_dir}/scripts"
cp "target/${target}/release/causon" "${stage_dir}/causon"
chmod 755 "${stage_dir}/causon"
cp README.md LICENSE "${stage_dir}/"
cp man/causon.1 "${stage_dir}/man/causon.1"
cp completions/causon.bash completions/_causon completions/causon.fish "${stage_dir}/completions/"
cp schema/causon-v1.schema.json "${stage_dir}/schema/causon-v1.schema.json"
cp src/README.md "${stage_dir}/src/README.md"
cp src/cli/README.md "${stage_dir}/src/cli/README.md"
cp src/error/README.md "${stage_dir}/src/error/README.md"
cp src/estimate/README.md "${stage_dir}/src/estimate/README.md"
cp src/input/README.md "${stage_dir}/src/input/README.md"
cp src/report/README.md "${stage_dir}/src/report/README.md"
cp src/stats/README.md "${stage_dir}/src/stats/README.md"
cp src/surrogate/README.md "${stage_dir}/src/surrogate/README.md"
cp src/window/README.md "${stage_dir}/src/window/README.md"
cp benches/README.md "${stage_dir}/benches/README.md"
cp completions/README.md "${stage_dir}/completions/README.md"
cp man/README.md "${stage_dir}/man/README.md"
cp schema/README.md "${stage_dir}/schema/README.md"
cp scripts/README.md "${stage_dir}/scripts/README.md"

(
    cd "${stage_dir}"
    "${checksum_cmd[@]}" \
        causon \
        README.md \
        LICENSE \
        man/causon.1 \
        completions/causon.bash \
        completions/_causon \
        completions/causon.fish \
        schema/causon-v1.schema.json \
        src/README.md \
        src/cli/README.md \
        src/error/README.md \
        src/estimate/README.md \
        src/input/README.md \
        src/report/README.md \
        src/stats/README.md \
        src/surrogate/README.md \
        src/window/README.md \
        benches/README.md \
        completions/README.md \
        man/README.md \
        schema/README.md \
        scripts/README.md > SHA256SUMS
    "${checksum_cmd[@]}" -c SHA256SUMS >/dev/null
)

tar -czf "${work_dir}/${package_name}.tar.gz" -C "${work_dir}" "${package_name}"
cargo sbom --output-format spdx_json_2_3 --cargo-package causon > "${work_dir}/${package_name}.spdx.json"

(
    cd "${work_dir}"
    "${checksum_cmd[@]}" \
        "${package_name}.tar.gz" \
        "${package_name}.spdx.json" > "${package_name}.SHA256SUMS"
    "${checksum_cmd[@]}" -c "${package_name}.SHA256SUMS" >/dev/null
)

mv \
    "${work_dir}/${package_name}.tar.gz" \
    "${work_dir}/${package_name}.spdx.json" \
    "${work_dir}/${package_name}.SHA256SUMS" \
    "${dist_dir}/"
