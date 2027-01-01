#!/usr/bin/env bash
set -euo pipefail
export RUST_FONTCONFIG_DLOPEN=1
shopt -s globstar nullglob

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

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
repo_root="$(cd "${script_dir}/.." && pwd -P)"
if [[ ! -f "${repo_root}/Cargo.toml" ]]; then
    echo "error: repository root Cargo.toml not found: ${repo_root}/Cargo.toml" >&2
    exit 1
fi
cd "${repo_root}"

for tool in awk bash cargo cargo-sbom cc date gzip jq make rustc sort tar; do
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

source_date_epoch="${SOURCE_DATE_EPOCH:-0}"
case "${source_date_epoch}" in
    ''|*[!0-9]*)
        echo "error: SOURCE_DATE_EPOCH must be a non-negative integer" >&2
        exit 1
        ;;
esac
export SOURCE_DATE_EPOCH="${source_date_epoch}"

if [[ -n "${CARGO_HOME:-}" ]]; then
    cargo_home="${CARGO_HOME}"
elif [[ -n "${HOME:-}" ]]; then
    cargo_home="${HOME}/.cargo"
else
    echo "error: CARGO_HOME or HOME must be set to remap Cargo paths" >&2
    exit 1
fi
if [[ "${cargo_home}" != /* ]]; then
    echo "error: CARGO_HOME must be an absolute path for remapping" >&2
    exit 1
fi
if ! rust_sysroot="$(rustc --print sysroot)"; then
    echo "error: failed to determine rustc sysroot" >&2
    exit 1
fi
rust_sysroot="${rust_sysroot%/}"
if [[ -z "${rust_sysroot}" ]]; then
    echo "error: rustc sysroot is empty" >&2
    exit 1
fi
remap_args=(
    "--remap-path-prefix=${cargo_home}=/cargo"
    "--remap-path-prefix=${repo_root}=/causon"
)
if [[ -n "${RUSTUP_HOME:-}" ]]; then
    if [[ "${RUSTUP_HOME}" != /* ]]; then
        echo "error: RUSTUP_HOME must be an absolute path for remapping" >&2
        exit 1
    fi
    remap_args+=("--remap-path-prefix=${RUSTUP_HOME}=/rustup")
fi
remap_args+=("--remap-path-prefix=${rust_sysroot}=/rustc")
existing_flags=()
if [[ -n "${RUSTFLAGS:-}" ]]; then
    read -r -a existing_flags <<< "${RUSTFLAGS}"
fi
encoded_rustflags=""
for flag in "${existing_flags[@]}" "${remap_args[@]}"; do
    if [[ -n "${encoded_rustflags}" ]]; then
        encoded_rustflags+=$'\x1f'
    fi
    encoded_rustflags+="${flag}"
done
export CARGO_ENCODED_RUSTFLAGS="${encoded_rustflags}"
unset RUSTFLAGS

check_staged_links() {
    local root="$1"
    local readme relative base report resolved original
    for readme in "${root}"/**/*.md; do
        relative="${readme#"${root}"/}"
        base="${relative%/*}"
        if [[ "${base}" == "${relative}" ]]; then
            base="."
        fi
        report="$(awk -v base="${base}" '
            function fail(message) {
                print "error: " FILENAME ": " message > "/dev/stderr"
                failed = 1
            }
            function normalize(target,    parts, count, index_, segment, stack, depth, result) {
                count = split(base "/" target, parts, "/")
                depth = 0
                for (index_ = 1; index_ <= count; index_++) {
                    segment = parts[index_]
                    if (segment == "" || segment == ".") {
                        continue
                    }
                    if (segment == "..") {
                        if (depth == 0) {
                            fail("relative link escapes staging root: " target)
                            return ""
                        }
                        depth--
                        continue
                    }
                    stack[++depth] = segment
                }
                if (depth == 0) {
                    return "."
                }
                result = stack[1]
                for (index_ = 2; index_ <= depth; index_++) {
                    result = result "/" stack[index_]
                }
                return result
            }
            function handle_target(raw,    target, resolved) {
                sub(/^[ \t]+/, "", raw)
                sub(/[ \t]+$/, "", raw)
                if (substr(raw, 1, 1) == "<" && index(raw, ">") > 1) {
                    raw = substr(raw, 2, index(raw, ">") - 2)
                }
                split(raw, fields, /[ \t]+/)
                target = fields[1]
                if (target == "") {
                    fail("empty markdown link")
                    return
                }
                sub(/#.*$/, "", target)
                if (target == "") {
                    return
                }
                if (target ~ /^[A-Za-z][A-Za-z0-9+.-]*:/) {
                    return
                }
                if (substr(target, 1, 1) == "/") {
                    fail("absolute markdown link: " target)
                    return
                }
                resolved = normalize(target)
                if (resolved != "") {
                    printf "%s\t%s\n", resolved, target
                }
            }
            function mask_code_spans(line,    out, i, n, run, j, close_run, k, found) {
                out = ""
                i = 1
                n = length(line)
                while (i <= n) {
                    if (substr(line, i, 1) != "`") {
                        out = out substr(line, i, 1)
                        i++
                        continue
                    }
                    run = 0
                    while (substr(line, i + run, 1) == "`") {
                        run++
                    }
                    j = i + run
                    found = 0
                    close_run = 0
                    while (j <= n) {
                        if (substr(line, j, 1) == "`") {
                            close_run = 0
                            while (substr(line, j + close_run, 1) == "`") {
                                close_run++
                            }
                            if (close_run == run) {
                                found = 1
                                break
                            }
                            j += close_run
                        } else {
                            j++
                        }
                    }
                    if (found) {
                        for (k = i; k < j + close_run; k++) {
                            out = out " "
                        }
                        i = j + close_run
                    } else {
                        for (k = 0; k < run; k++) {
                            out = out "`"
                        }
                        i += run
                    }
                }
                return out
            }
            BEGIN {
                failed = 0
                in_fence = 0
                fence_char = ""
                fence_len = 0
            }
            {
                trimmed = $0
                sub(/^[ \t]*/, "", trimmed)
                fence_run = 0
                fence_token = ""
                if (substr(trimmed, 1, 1) == "`" || substr(trimmed, 1, 1) == "~") {
                    fence_token = substr(trimmed, 1, 1)
                    while (substr(trimmed, fence_run + 1, 1) == fence_token) {
                        fence_run++
                    }
                }
                if (in_fence) {
                    if (fence_run >= 3 && fence_token == fence_char && fence_run >= fence_len && substr(trimmed, fence_run + 1) ~ /^[ \t]*$/) {
                        in_fence = 0
                    }
                    next
                }
                if (fence_run >= 3) {
                    in_fence = 1
                    fence_char = fence_token
                    fence_len = fence_run
                    next
                }
                line = $0
                masked = mask_code_spans(line)
                if (match(masked, /^[ \t]*\[[^]]+\]:[ \t]*/)) {
                    handle_target(substr(line, RSTART + RLENGTH))
                }
                while (match(masked, /\]\([^)]*\)/)) {
                    if (index(substr(masked, 1, RSTART - 1), "](") > 0) {
                        fail("malformed markdown link")
                    }
                    raw = substr(line, RSTART + 2, RLENGTH - 3)
                    line = substr(line, RSTART + RLENGTH)
                    masked = substr(masked, RSTART + RLENGTH)
                    handle_target(raw)
                }
                if (index(masked, "](") > 0) {
                    fail("malformed markdown link")
                }
            }
            END {
                if (failed) {
                    exit 1
                }
            }
        ' "${readme}")" || return 1
        while IFS=$'\t' read -r resolved original; do
            if [[ -z "${resolved}" ]]; then
                continue
            fi
            if [[ ! -e "${root}/${resolved}" ]]; then
                echo "error: broken relative link in ${relative}: ${original} (expected ${resolved})" >&2
                return 1
            fi
        done <<< "${report}"
    done
}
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
    "${stage_dir}/scripts" \
    "${stage_dir}/.github" \
    "${stage_dir}/.github/workflows"

staged_files=(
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
)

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

for source_file in src/**/*.rs; do
    mkdir -p "${stage_dir}/${source_file%/*}"
    cp "${source_file}" "${stage_dir}/${source_file}"
    staged_files+=("${source_file}")
done

for workflow_file in .github/workflows/*.yml; do
    cp "${workflow_file}" "${stage_dir}/${workflow_file}"
    staged_files+=("${workflow_file}")
done

cp benches/bench.sh benches/baseline.json "${stage_dir}/benches/"
cp scripts/release.sh "${stage_dir}/scripts/release.sh"
staged_files+=(benches/bench.sh benches/baseline.json scripts/release.sh)

check_staged_links "${stage_dir}"

(
    cd "${stage_dir}"
    "${checksum_cmd[@]}" "${staged_files[@]}" | LC_ALL=C sort -k2 > SHA256SUMS
    "${checksum_cmd[@]}" -c SHA256SUMS >/dev/null
)

tar \
    --format=posix \
    --sort=name \
    --mtime="@${source_date_epoch}" \
    --owner=0 \
    --group=0 \
    --numeric-owner \
    --pax-option=exthdr.name=%d/PaxHeaders/%f,delete=atime,delete=ctime \
    --mode='u=rwX,go=rX' \
    -cf - \
    -C "${work_dir}" \
    "${package_name}" | gzip -n > "${work_dir}/${package_name}.tar.gz"

cargo metadata --locked --offline --filter-platform "${target}" --format-version 1 > "${work_dir}/metadata.json"
cargo sbom --output-format spdx_json_2_3 --cargo-package causon > "${work_dir}/${package_name}.spdx.raw.json"

created_at="$(date -u -d "@${source_date_epoch}" +%Y-%m-%dT%H:%M:%SZ)"
document_namespace="https://spdx.org/spdx/${package_name}"
jq \
    --arg created "${created_at}" \
    --arg namespace "${document_namespace}" \
    --arg comment "Scope: packages emitted by cargo-sbom 0.10.0 and filtered to the x86_64-unknown-linux-gnu runtime and normal dependency graph, plus root causon. cargo-sbom 0.10.0 omits build-only dependencies such as openblas-build, cc, pkg-config, cmake, aws-lc-rs, anyhow, bytes, and http; this is not a complete build graph." \
    --slurpfile metadata "${work_dir}/metadata.json" '
        ($metadata[0].packages | map({key: (.name + "@" + .version), value: true}) | from_entries) as $allowed
        | .creationInfo.created = $created
        | .creationInfo.comment = $comment
        | .documentNamespace = $namespace
        | .files = ((.files // []) | unique_by(.SPDXID) | sort_by(.SPDXID))
        | .packages = ((.packages // [])
            | map(select(. as $pkg | $allowed | has($pkg.name + "@" + $pkg.versionInfo)))
            | sort_by(.SPDXID))
        | ([.packages[].SPDXID, .files[].SPDXID, "SPDXRef-DOCUMENT"]
            | map({key: ., value: true})
            | from_entries) as $ids
        | .relationships = ((.relationships // [])
            | map(select(. as $rel | ($ids | has($rel.spdxElementId)) and ($ids | has($rel.relatedSpdxElement))))
            | sort_by(.spdxElementId, .relatedSpdxElement, .relationshipType))
    ' "${work_dir}/${package_name}.spdx.raw.json" > "${work_dir}/${package_name}.spdx.json"

jq -e --arg version "${version}" '
    . as $doc
    | ([$doc.packages[].SPDXID, $doc.files[].SPDXID]) as $ids
    | (($ids | length) == ($ids | unique | length))
      and (($doc.packages | map(select(.name == "causon" and .versionInfo == $version)) | length) == 1)
      and ($doc.relationships | all(
          (.spdxElementId as $id | ((["SPDXRef-DOCUMENT"] + $ids) | index($id)) != null)
          and (.relatedSpdxElement as $id | ((["SPDXRef-DOCUMENT"] + $ids) | index($id)) != null)
      ))
' "${work_dir}/${package_name}.spdx.json" >/dev/null

(
    cd "${work_dir}"
    "${checksum_cmd[@]}" \
        "${package_name}.spdx.json" \
        "${package_name}.tar.gz" | LC_ALL=C sort -k2 > "${package_name}.SHA256SUMS"
    "${checksum_cmd[@]}" -c "${package_name}.SHA256SUMS" >/dev/null
)

mv \
    "${work_dir}/${package_name}.tar.gz" \
    "${work_dir}/${package_name}.spdx.json" \
    "${work_dir}/${package_name}.SHA256SUMS" \
    "${dist_dir}/"
