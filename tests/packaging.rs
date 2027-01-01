use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use causon::{Estimator, MAX_SURROGATES, Report, SCHEMA_VERSION, WindowBounds, WindowResult};
use serde_json::{Value, json};

const SCHEMA: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/schema/causon-v1.schema.json"
));
const MAN_PAGE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/man/causon.1"));
const BASH_COMPLETION: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/completions/causon.bash"
));
const ZSH_COMPLETION: &str =
    include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/completions/_causon"));
const FISH_COMPLETION: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/completions/causon.fish"
));
const RELEASE_SCRIPT: &str =
    include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/release.sh"));
const RELEASE_WORKFLOW: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/release.yml"
));
const CI_WORKFLOW: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/ci.yml"
));
const DENY_CONFIG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/deny.toml"));
const CARGO_CONFIG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/.cargo/config.toml"));
const GITIGNORE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/.gitignore"));
const PRE_COMMIT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/.githooks/pre-commit"));
const CONFIG_SOURCE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/config.rs"));
const README_MD: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"));

const FIXED_STAGED_FILES: [&str; 21] = [
    "README.md",
    "LICENSE",
    "man/causon.1",
    "man/README.md",
    "completions/causon.bash",
    "completions/_causon",
    "completions/causon.fish",
    "completions/README.md",
    "schema/causon-v1.schema.json",
    "schema/README.md",
    "src/README.md",
    "src/cli/README.md",
    "src/error/README.md",
    "src/estimate/README.md",
    "src/input/README.md",
    "src/report/README.md",
    "src/stats/README.md",
    "src/surrogate/README.md",
    "src/window/README.md",
    "benches/README.md",
    "scripts/README.md",
];

const REQUIRED_FIELDS: [&str; 13] = [
    "v",
    "window",
    "source",
    "target",
    "measure",
    "estimator",
    "lags",
    "surrogates",
    "seed",
    "alpha",
    "estimate",
    "p_value",
    "q_value",
];

fn sample_row() -> WindowResult {
    WindowResult {
        v: SCHEMA_VERSION,
        window: WindowBounds { start: 0, end: 8 },
        source: "X".to_string(),
        target: "Y".to_string(),
        measure: "transfer_entropy".to_string(),
        estimator: Estimator::Discrete,
        lags: [1, 1],
        surrogates: 199,
        seed: 0,
        alpha: 0.05,
        estimate: 0.5,
        p_value: 0.01,
        q_value: 0.02,
    }
}

fn assert_contains_all<T: AsRef<str>>(subject: &str, haystack: &str, needles: &[T]) {
    let missing: Vec<&str> = needles
        .iter()
        .map(|needle| needle.as_ref())
        .filter(|needle| !haystack.contains(*needle))
        .collect();
    assert!(missing.is_empty(), "{subject} missing: {missing:?}");
}

fn config_usize_constant(name: &str) -> usize {
    let marker = format!("const {name}: usize = ");
    let start = CONFIG_SOURCE
        .find(&marker)
        .unwrap_or_else(|| panic!("missing const {name} in src/config.rs"))
        + marker.len();
    let end = CONFIG_SOURCE[start..]
        .find(';')
        .unwrap_or_else(|| panic!("unterminated const {name} in src/config.rs"));
    CONFIG_SOURCE[start..start + end]
        .replace('_', "")
        .parse()
        .unwrap_or_else(|_| panic!("non-numeric const {name} in src/config.rs"))
}

fn collect_files_with_extension(
    dir: &Path,
    extension: &str,
    prefix: &str,
    out: &mut BTreeSet<String>,
) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", dir.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    for entry in entries {
        let name = entry
            .file_name()
            .expect("file name")
            .to_string_lossy()
            .into_owned();
        let relative = format!("{prefix}/{name}");
        if entry.is_dir() {
            collect_files_with_extension(&entry, extension, &relative, out);
        } else if entry.extension().and_then(|value| value.to_str()) == Some(extension) {
            out.insert(relative);
        }
    }
}

fn staged_files() -> BTreeSet<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: BTreeSet<String> = ["causon"]
        .into_iter()
        .chain(FIXED_STAGED_FILES)
        .map(String::from)
        .collect();
    files.extend([
        "benches/bench.sh".to_string(),
        "benches/baseline.json".to_string(),
        "scripts/release.sh".to_string(),
    ]);
    collect_files_with_extension(&root.join("src"), "rs", "src", &mut files);
    collect_files_with_extension(
        &root.join(".github/workflows"),
        "yml",
        ".github/workflows",
        &mut files,
    );
    files
}

fn is_external_link(target: &str) -> bool {
    let Some((scheme, _)) = target.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
}

fn mask_inline_code(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'`' {
            let ch = line[index..].chars().next().expect("character");
            out.push(ch);
            index += ch.len_utf8();
            continue;
        }
        let run_start = index;
        while index < bytes.len() && bytes[index] == b'`' {
            index += 1;
        }
        let run_len = index - run_start;
        let mut search = index;
        let mut close_end = None;
        while search < bytes.len() {
            if bytes[search] == b'`' {
                let close_start = search;
                while search < bytes.len() && bytes[search] == b'`' {
                    search += 1;
                }
                if search - close_start == run_len {
                    close_end = Some(search);
                    break;
                }
            } else {
                let ch = line[search..].chars().next().expect("character");
                search += ch.len_utf8();
            }
        }
        if let Some(end) = close_end {
            for _ in run_start..end {
                out.push(' ');
            }
            index = end;
        } else {
            for _ in 0..run_len {
                out.push('`');
            }
        }
    }
    out
}

fn push_relative_target(raw: &str, links: &mut Vec<String>) {
    let raw = raw.trim();
    let without_angle = if let Some(inner) = raw.strip_prefix('<') {
        inner
            .split_once('>')
            .map(|(inside, _)| inside)
            .unwrap_or(raw)
    } else {
        raw
    };
    let target = without_angle.split_whitespace().next().unwrap_or("");
    if target.is_empty() {
        return;
    }
    let path = target.split('#').next().unwrap_or("");
    if path.is_empty() || is_external_link(path) {
        return;
    }
    assert!(!path.starts_with('/'), "absolute markdown link {target}");
    links.push(path.to_string());
}

fn reference_destination<'a>(line: &'a str, masked: &str) -> Option<&'a str> {
    let leading = line.len() - line.trim_start_matches(&[' ', '\t'][..]).len();
    if masked.as_bytes().get(leading) != Some(&b'[') {
        return None;
    }
    let close = masked[leading..].find("]:")?;
    let label = &masked[leading + 1..leading + close];
    if label.is_empty() || label.contains('[') || label.contains(']') {
        return None;
    }
    Some(&line[leading + close + 2..])
}

fn relative_markdown_links(markdown: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut in_fence = false;
    let mut fence_char = '\0';
    let mut fence_len = 0usize;
    for raw_line in markdown.lines() {
        let trimmed = raw_line.trim_start_matches(&[' ', '\t'][..]);
        let fence_token = trimmed.chars().next().filter(|ch| matches!(*ch, '`' | '~'));
        let fence_run = fence_token
            .map(|token| trimmed.chars().take_while(|ch| *ch == token).count())
            .unwrap_or(0);
        if in_fence {
            if let Some(token) = fence_token
                && token == fence_char
                && fence_run >= fence_len
                && fence_run >= 3
                && trimmed[fence_run..].trim().is_empty()
            {
                in_fence = false;
            }
            continue;
        }
        if fence_run >= 3 {
            in_fence = true;
            fence_char = fence_token.expect("fence token");
            fence_len = fence_run;
            continue;
        }
        let masked = mask_inline_code(raw_line);
        if let Some(destination) = reference_destination(raw_line, &masked) {
            push_relative_target(destination, &mut links);
        }
        let mut line_rest = raw_line;
        let mut masked_rest = masked.as_str();
        while let Some(start) = masked_rest.find("](") {
            let after = &masked_rest[start + 2..];
            let end = after.find(')').expect("unterminated markdown link");
            let raw = &line_rest[start + 2..start + 2 + end];
            let consumed = start + 2 + end + 1;
            line_rest = &line_rest[consumed..];
            masked_rest = &masked_rest[consumed..];
            push_relative_target(raw, &mut links);
        }
    }
    links
}

fn resolve_relative_link(base_dir: &str, target: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let base_parts = if base_dir.is_empty() {
        None
    } else {
        Some(base_dir)
    };
    let segments = base_parts
        .into_iter()
        .flat_map(|base| base.split('/'))
        .chain(target.split('/'));
    for segment in segments {
        match segment {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    panic!("markdown link escapes staged root: {target}");
                }
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

#[test]
fn schema_matches_window_result_fields() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema is valid JSON");

    assert_eq!(
        schema["$schema"],
        json!("https://json-schema.org/draft/2020-12/schema")
    );
    assert_eq!(schema["$id"], json!("urn:causon:schema:v1"));
    assert_eq!(schema["title"], json!("Causon v1 window result"));
    assert_eq!(schema["type"], json!("object"));
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(schema["required"], json!(REQUIRED_FIELDS));
    assert_eq!(
        schema["properties"]
            .as_object()
            .expect("root properties")
            .len(),
        REQUIRED_FIELDS.len()
    );
    let missing_properties: Vec<&str> = schema["required"]
        .as_array()
        .expect("root required")
        .iter()
        .map(|field| field.as_str().expect("required field name"))
        .filter(|field| schema["properties"].get(*field).is_none())
        .collect();
    assert!(
        missing_properties.is_empty(),
        "schema properties missing required fields: {missing_properties:?}"
    );

    let window_schema = &schema["properties"]["window"];
    assert_eq!(window_schema["type"], json!("object"));
    assert_eq!(window_schema["additionalProperties"], json!(false));
    assert_eq!(window_schema["required"], json!(["start", "end"]));
    assert_eq!(
        window_schema["properties"]["start"],
        json!({"type": "integer", "minimum": 0})
    );
    assert_eq!(
        window_schema["properties"]["end"],
        json!({"type": "integer", "minimum": 0})
    );
    assert_eq!(
        window_schema["properties"]
            .as_object()
            .expect("window properties")
            .len(),
        2
    );

    assert_eq!(schema["properties"]["v"], json!({"const": 1}));
    assert_eq!(
        schema["properties"]["source"],
        json!({"type": "string", "minLength": 1, "pattern": "\\S"})
    );
    assert_eq!(
        schema["properties"]["target"],
        json!({"type": "string", "minLength": 1, "pattern": "\\S"})
    );

    assert_eq!(
        schema["properties"]["measure"],
        json!({"const": "transfer_entropy"})
    );
    assert_eq!(
        schema["properties"]["estimator"],
        json!({
            "type": "string",
            "enum": [
                Estimator::Discrete,
                Estimator::Ordinal,
                Estimator::Kernel,
                Estimator::Ksg
            ]
        })
    );
    assert_eq!(
        schema["properties"]["lags"],
        json!({
            "type": "array",
            "prefixItems": [
                {"type": "integer", "minimum": 1},
                {"type": "integer", "minimum": 1}
            ],
            "minItems": 2,
            "maxItems": 2
        })
    );
    let max_kernel_lag = config_usize_constant("MAX_KERNEL_LAG");
    assert_eq!(max_kernel_lag, 8);
    assert_eq!(config_usize_constant("MAX_SURROGATES"), MAX_SURROGATES);
    assert_eq!(
        schema["properties"]["surrogates"],
        json!({
            "type": "integer",
            "minimum": 1,
            "maximum": MAX_SURROGATES as u64
        })
    );
    assert_eq!(
        schema["properties"]["seed"],
        json!({
            "type": "integer",
            "minimum": 0,
            "maximum": 9007199254740991u64
        })
    );
    assert_eq!(
        schema["properties"]["seed"]["maximum"].as_u64(),
        Some((1u64 << 53) - 1)
    );
    let rules = schema["allOf"].as_array().expect("schema allOf rules");
    assert_eq!(rules.len(), 2);
    let kernel_rule = rules
        .iter()
        .find(|rule| rule["if"]["properties"]["estimator"]["const"] == json!("kernel"))
        .expect("kernel estimator rule");
    assert_eq!(kernel_rule["if"]["required"], json!(["estimator"]));
    let kernel_items = kernel_rule["then"]["properties"]["lags"]["prefixItems"]
        .as_array()
        .expect("kernel lags prefixItems");
    assert_eq!(kernel_items.len(), 2);
    for item in kernel_items {
        assert_eq!(item["type"], json!("integer"));
        assert_eq!(item["minimum"], json!(1));
        assert_eq!(item["maximum"], json!(max_kernel_lag as u64));
    }
    let ksg_rule = rules
        .iter()
        .find(|rule| rule["if"]["properties"]["estimator"]["const"] == json!("ksg"))
        .expect("ksg estimator rule");
    assert_eq!(ksg_rule["if"]["required"], json!(["estimator"]));
    assert_eq!(ksg_rule["then"]["properties"]["lags"]["minItems"], json!(2));
    assert_eq!(ksg_rule["then"]["properties"]["lags"]["maxItems"], json!(2));
    let ksg_items = ksg_rule["then"]["properties"]["lags"]["prefixItems"]
        .as_array()
        .expect("ksg lags prefixItems");
    assert_eq!(ksg_items.len(), 2);
    for item in ksg_items {
        assert_eq!(item["type"], json!("integer"));
        assert_eq!(item["minimum"], json!(1));
        assert_eq!(item["maximum"], json!(1));
    }
    assert_eq!(
        schema["properties"]["alpha"],
        json!({"type": "number", "exclusiveMinimum": 0, "exclusiveMaximum": 1})
    );
    assert_eq!(schema["properties"]["estimate"], json!({"type": "number"}));
    assert_eq!(
        schema["properties"]["p_value"],
        json!({"type": "number", "exclusiveMinimum": 0, "maximum": 1})
    );
    assert_eq!(
        schema["properties"]["q_value"],
        json!({"type": "number", "exclusiveMinimum": 0, "maximum": 1})
    );
}

#[test]
fn wire_field_order_matches_schema() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema is valid JSON");
    let wire = Report {
        rows: vec![sample_row()],
    }
    .to_jsonl();
    let keys: Vec<String> = schema["required"]
        .as_array()
        .expect("root required")
        .iter()
        .map(|field| format!("\"{}\":", field.as_str().expect("required field name")))
        .collect();
    let positions: Vec<usize> = keys
        .iter()
        .map(|key| {
            wire.find(key)
                .unwrap_or_else(|| panic!("wire output missing key {key}"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "wire field order does not match schema required order: {keys:?}"
    );

    let window_keys: Vec<String> = schema["properties"]["window"]["required"]
        .as_array()
        .expect("window required")
        .iter()
        .map(|field| format!("\"{}\":", field.as_str().expect("window field name")))
        .collect();
    let window_positions: Vec<usize> = window_keys
        .iter()
        .map(|key| {
            wire.find(key)
                .unwrap_or_else(|| panic!("wire window output missing key {key}"))
        })
        .collect();
    assert!(
        window_positions.windows(2).all(|pair| pair[0] < pair[1]),
        "wire window field order does not match schema required order: {window_keys:?}"
    );
}

#[test]
fn man_page_covers_cli_surface() {
    let title = format!(
        ".TH CAUSON 1 \"\" \"causon {}\" \"User Commands\"",
        env!("CARGO_PKG_VERSION")
    );
    let sections = [
        title.as_str(),
        ".SH NAME",
        ".SH SYNOPSIS",
        ".SH OPTIONS",
        ".SH ESTIMATORS",
        ".SH OUTPUTS",
        ".SH EXIT STATUS",
        ".SH EXAMPLES",
        ".SH LIMITATIONS",
        ".SH LICENSE",
    ];
    assert_contains_all("man page", MAN_PAGE, &sections);

    let options = [
        r"\fBINPUT\fR",
        r"\fB\-\-source\fR",
        r"\fB\-\-target\fR",
        r"\fB\-\-window\fR",
        r"\fB\-\-hop\fR",
        r"\fB\-\-estimator\fR",
        r"\fB\-\-lags\fR",
        r"\fB\-\-surrogates\fR",
        r"\fB\-\-alpha\fR",
        r"\fB\-\-seed\fR",
        r"\fB\-\-format\fR",
        r"\fB\-\-verbose\fR",
        r"\fB\-\-help\fR",
        r"\fB\-\-version\fR",
    ];
    assert_contains_all("man page options", MAN_PAGE, &options);

    let details = [
        r"causon \- directed information analysis for multi-column series",
        "Estimator to use: discrete, ordinal, kernel, or ksg. Default: discrete.",
        "Output format: jsonl or table. Default: jsonl.",
        "Default: unset (full series).",
        "Default: the window length.",
        "Default: 1,1.",
        "Default: 199.",
        "Default: 0.05.",
        "Default: 0.",
        "Default: off.",
        "Discrete MLE transfer entropy",
        "fixed order 3, step 1, and stable embedding enabled",
        "box kernel, fixed bandwidth 1.0, and step 1",
        "fixed k=3, noise 0.0, and fixed lags 1,1",
        "infomeasure 0.7.0",
        "KSG lags are fixed at 1,1 and any other lag pair is a usage error",
        "KSG ignores history and step",
        "fields in this order: v, window (start then end), source, target, measure, estimator, lags, surrogates, seed, alpha, estimate, p_value, q_value",
        "window_start, window_end, source, target, measure, estimator, lags, surrogates, seed, alpha, estimate, p_value, q_value",
        "tab-separated (TSV)",
        "not proof of causation",
        "Apache License, Version 2.0 (Apache-2.0)",
    ];
    assert_contains_all("man page details", MAN_PAGE, &details);

    assert!(MAN_PAGE.contains("\n.B 0\nSuccess"));
    assert!(MAN_PAGE.contains("\n.B 1\nData or I/O error"));
    assert!(MAN_PAGE.contains("\n.B 2\nUsage error"));
    assert!(MAN_PAGE.is_ascii());
}

#[test]
fn completions_cover_cli_surface() {
    let flag_names = [
        "source",
        "target",
        "window",
        "hop",
        "estimator",
        "lags",
        "surrogates",
        "alpha",
        "seed",
        "format",
        "verbose",
        "help",
        "version",
    ];
    let dash_flags: Vec<String> = flag_names.iter().map(|flag| format!("--{flag}")).collect();
    let fish_flags: Vec<String> = flag_names.iter().map(|flag| format!("-l {flag}")).collect();

    assert_contains_all(
        "bash completion",
        BASH_COMPLETION,
        &[
            "analyze",
            "discrete ordinal kernel ksg",
            "jsonl table",
            "compgen -f",
        ],
    );
    assert_contains_all(
        "zsh completion",
        ZSH_COMPLETION,
        &[
            "analyze",
            "discrete ordinal kernel ksg",
            "jsonl table",
            ":input file:_files",
        ],
    );
    assert!(ZSH_COMPLETION.starts_with("#compdef causon\n"));
    assert_contains_all(
        "fish completion",
        FISH_COMPLETION,
        &[
            "-a analyze",
            "discrete ordinal kernel ksg",
            "jsonl table",
            "-F -d 'Input data file'",
        ],
    );
    assert_contains_all("bash completion flags", BASH_COMPLETION, &dash_flags);
    assert_contains_all("zsh completion flags", ZSH_COMPLETION, &dash_flags);
    assert_contains_all("fish completion flags", FISH_COMPLETION, &fish_flags);
}

#[test]
fn cargo_config_gitignore_and_pre_commit_match_packaging_policy() {
    assert_contains_all(
        "cargo config",
        CARGO_CONFIG,
        &["[env]", "RUST_FONTCONFIG_DLOPEN = \"1\""],
    );
    assert_contains_all(
        "gitignore",
        GITIGNORE,
        &["*", "!/.cargo/", "!/.cargo/config.toml"],
    );
    let home_root = ["/", "ho", "me", "/"].concat();
    let user_name = String::from_utf8(vec![116, 115, 117, 110]).expect("utf8");
    let research_root = String::from_utf8(vec![82, 69, 83, 69, 65, 82, 67, 72]).expect("utf8");
    assert!(!GITIGNORE.contains(&home_root));
    assert!(!GITIGNORE.contains(&user_name));
    assert!(!GITIGNORE.contains(&research_root));
    assert_contains_all(
        "pre-commit hook",
        PRE_COMMIT,
        &[
            "RUST_FONTCONFIG_DLOPEN=1",
            "cargo fmt --check",
            "cargo clippy --locked --all-targets -- -D warnings",
        ],
    );
}

#[test]
fn deny_config_denies_wildcards_and_documents_duplicates() {
    assert_contains_all(
        "deny config",
        DENY_CONFIG,
        &[
            "\"x86_64-unknown-linux-gnu\"",
            "multiple-versions = \"deny\"",
            "wildcards = \"deny\"",
            "skip = [",
        ],
    );
    assert!(!DENY_CONFIG.contains("multiple-versions = \"allow\""));
    assert!(!DENY_CONFIG.contains("wildcards = \"allow\""));
    let skipped = [
        "bitflags@1.3.2",
        "hashbrown@0.16.1",
        "miniz_oxide@0.8.9",
        "rand@0.10.5",
        "rand_core@0.10.1",
        "rustc-hash@1.1.0",
        "syn@2.0.119",
    ];
    for crate_spec in skipped {
        let needle = format!("crate = \"{crate_spec}\", reason = \"");
        assert!(
            DENY_CONFIG.contains(&needle),
            "deny config missing skip reason for {crate_spec}"
        );
    }
}

#[test]
fn release_script_preflights_tools_and_sets_reproducible_build() {
    let version = env!("CARGO_PKG_VERSION");
    let script_parts = [
        "#!/usr/bin/env bash",
        "set -euo pipefail",
        "export RUST_FONTCONFIG_DLOPEN=1",
        "for tool in awk bash cargo cargo-sbom cc date gzip jq make rustc sort tar; do",
        "missing required tool",
        "sha256sum",
        "shasum -a 256",
        "package_name=\"causon-${version}-${target}\"",
        "x86_64-unknown-linux-gnu",
        "source_date_epoch=\"${SOURCE_DATE_EPOCH:-0}\"",
        "export SOURCE_DATE_EPOCH=\"${source_date_epoch}\"",
        "if [[ -n \"${CARGO_HOME:-}\" ]]; then",
        "cargo_home=\"${CARGO_HOME}\"",
        "elif [[ -n \"${HOME:-}\" ]]; then",
        "cargo_home=\"${HOME}/.cargo\"",
        "echo \"error: CARGO_HOME or HOME must be set to remap Cargo paths\" >&2",
        "if [[ \"${cargo_home}\" != /* ]]; then",
        "echo \"error: CARGO_HOME must be an absolute path for remapping\" >&2",
        "\"--remap-path-prefix=${cargo_home}=/cargo\"",
        "\"--remap-path-prefix=${repo_root}=/causon\"",
        "if ! rust_sysroot=\"$(rustc --print sysroot)\"; then",
        "echo \"error: failed to determine rustc sysroot\" >&2",
        "rust_sysroot=\"${rust_sysroot%/}\"",
        "echo \"error: rustc sysroot is empty\" >&2",
        "if [[ -n \"${RUSTUP_HOME:-}\" ]]; then",
        "remap_args+=(\"--remap-path-prefix=${RUSTUP_HOME}=/rustup\")",
        "remap_args+=(\"--remap-path-prefix=${rust_sysroot}=/rustc\")",
        "encoded_rustflags+=$'\\x1f'",
        "export CARGO_ENCODED_RUSTFLAGS=\"${encoded_rustflags}\"",
        "unset RUSTFLAGS",
        "cargo build --release --locked --target \"${target}\"",
        "target/${target}/release/causon",
        "chmod 755 \"${stage_dir}/causon\"",
        "trap 'rm -rf \"${work_dir}\"' EXIT",
        "--format=posix",
        "--sort=name",
        "--mtime=\"@${source_date_epoch}\"",
        "--owner=0",
        "--group=0",
        "--numeric-owner",
        "--pax-option=exthdr.name=%d/PaxHeaders/%f,delete=atime,delete=ctime",
        "--mode='u=rwX,go=rX'",
        "gzip -n",
        "LC_ALL=C sort -k2 > SHA256SUMS",
        "\"${checksum_cmd[@]}\" -c SHA256SUMS >/dev/null",
        "LC_ALL=C sort -k2 > \"${package_name}.SHA256SUMS\"",
    ];
    assert_contains_all("release script", RELEASE_SCRIPT, &script_parts);
    assert!(!RELEASE_SCRIPT.contains(&format!("causon-{version}-")));
    assert!(!RELEASE_SCRIPT.contains("tar -czf"));
    assert!(!RELEASE_SCRIPT.contains("--remap-path-prefix=${HOME}"));
}

#[test]
fn release_script_normalizes_sbom_deterministically() {
    let sbom_parts = [
        "cargo metadata --locked --offline --filter-platform \"${target}\" --format-version 1 > \"${work_dir}/metadata.json\"",
        "cargo sbom --output-format spdx_json_2_3 --cargo-package causon > \"${work_dir}/${package_name}.spdx.raw.json\"",
        "date -u -d \"@${source_date_epoch}\" +%Y-%m-%dT%H:%M:%SZ",
        "document_namespace=\"https://spdx.org/spdx/${package_name}\"",
        "--arg comment \"Scope: packages emitted by cargo-sbom 0.10.0 and filtered to the x86_64-unknown-linux-gnu runtime and normal dependency graph, plus root causon. cargo-sbom 0.10.0 omits build-only dependencies such as openblas-build, cc, pkg-config, cmake, aws-lc-rs, anyhow, bytes, and http; this is not a complete build graph.\"",
        "--slurpfile metadata",
        "$metadata[0].packages | map({key: (.name + \"@\" + .version), value: true}) | from_entries",
        ".creationInfo.created = $created",
        ".creationInfo.comment = $comment",
        ".documentNamespace = $namespace",
        "unique_by(.SPDXID)",
        "sort_by(.SPDXID)",
        "$allowed | has($pkg.name + \"@\" + $pkg.versionInfo)",
        "sort_by(.spdxElementId, .relatedSpdxElement, .relationshipType)",
        "jq -e --arg version \"${version}\"",
        "SPDXRef-DOCUMENT",
        "($doc.packages | map(select(.name == \"causon\" and .versionInfo == $version)) | length) == 1",
    ];
    assert_contains_all("sbom normalization", RELEASE_SCRIPT, &sbom_parts);
    assert!(!RELEASE_SCRIPT.contains("--filter-platform x86_64-unknown-linux-gnu"));
    assert!(!RELEASE_SCRIPT.contains("cargo sbom --locked"));
}

#[test]
fn release_script_stages_linked_files_and_sorts_checksums() {
    for file in FIXED_STAGED_FILES {
        assert!(
            RELEASE_SCRIPT.contains(file),
            "release script missing staged path {file}"
        );
    }
    let staged_parts = [
        "shopt -s globstar nullglob",
        "for source_file in src/**/*.rs; do",
        "cp \"${source_file}\" \"${stage_dir}/${source_file}\"",
        "staged_files+=(\"${source_file}\")",
        "for workflow_file in .github/workflows/*.yml; do",
        "cp \"${workflow_file}\" \"${stage_dir}/${workflow_file}\"",
        "staged_files+=(\"${workflow_file}\")",
        "cp benches/bench.sh benches/baseline.json \"${stage_dir}/benches/\"",
        "cp scripts/release.sh \"${stage_dir}/scripts/release.sh\"",
        "staged_files+=(benches/bench.sh benches/baseline.json scripts/release.sh)",
        "check_staged_links \"${stage_dir}\"",
        "escapes staging root",
        "broken relative link",
        "function mask_code_spans",
        "in_fence = 1",
        r"if (match(masked, /^[ \t]*\[[^]]+\]:[ \t]*/)) {",
        "handle_target(substr(line, RSTART + RLENGTH))",
        "\"${checksum_cmd[@]}\" \"${staged_files[@]}\" | LC_ALL=C sort -k2 > SHA256SUMS",
        "\"${checksum_cmd[@]}\" -c SHA256SUMS >/dev/null",
    ];
    assert_contains_all("release script staging", RELEASE_SCRIPT, &staged_parts);
    let docs_dir = ["do", "cs/"].concat();
    let agent_file = ["AG", "ENTS.md"].concat();
    for forbidden in [
        "tests/".to_string(),
        format!("cp {docs_dir}"),
        agent_file,
        "tar -czf".to_string(),
    ] {
        assert!(
            !RELEASE_SCRIPT.contains(&forbidden),
            "release script unexpectedly contains {forbidden}"
        );
    }
}

#[test]
fn staged_readme_links_resolve_to_staged_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let staged = staged_files();
    let mut checked = 0usize;
    for file in staged.iter().filter(|file| file.ends_with(".md")) {
        let markdown = fs::read_to_string(root.join(file))
            .unwrap_or_else(|error| panic!("failed to read {file}: {error}"));
        let base = file.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
        for target in relative_markdown_links(&markdown) {
            let resolved = resolve_relative_link(base, &target);
            assert!(
                staged.contains(&resolved),
                "{file} links {target} resolved to unstaged {resolved}"
            );
            assert!(
                root.join(&resolved).is_file(),
                "staged link target missing from repository: {resolved}"
            );
            checked += 1;
        }
    }
    assert!(
        checked >= 40,
        "expected staged README links to be checked, got {checked}"
    );
    for required in [
        "src/lib.rs",
        "src/config.rs",
        "src/cli/mod.rs",
        ".github/workflows/ci.yml",
        ".github/workflows/release.yml",
        "benches/bench.sh",
        "benches/baseline.json",
        "scripts/release.sh",
    ] {
        assert!(
            staged.contains(required),
            "expected staged file missing: {required}"
        );
    }
}

#[test]
fn markdown_link_parser_ignores_code_and_reads_reference_definitions() {
    let fixture = concat!(
        "[ok](ok.md)\n",
        "inline `[inline](ignored-inline.md)` and ``[double](ignored-double.md)``\n",
        "```md\n",
        "[fenced](ignored-fence.md)\n",
        "[fenced-ref]: ignored-def.md\n",
        "```\n",
        "~~~\n",
        "[tilde](ignored-tilde.md)\n",
        "~~~\n",
        "[reference][missing]\n",
        "\n",
        "[missing]: missing-target.md \"title\"\n",
    );
    let links = relative_markdown_links(fixture);
    assert_eq!(
        links,
        vec!["ok.md".to_string(), "missing-target.md".to_string()]
    );
    assert_eq!(
        resolve_relative_link("src/cli", &links[1]),
        "src/cli/missing-target.md"
    );
}

#[test]
fn release_workflow_derives_version_dynamically() {
    let workflow_parts = [
        "workflow_dispatch:",
        "push:",
        "tags:",
        "- \"v*\"",
        "permissions:",
        "contents: read",
        "timeout-minutes: 60",
        "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        "persist-credentials: false",
        "dtolnay/rust-toolchain@e3de266d830a87de7ef0d2a8fd0427848d6e58f1",
        "toolchain: 1.101.0",
        "id: version",
        "REF_NAME: ${{ github.ref_name }}",
        "REF_TYPE: ${{ github.ref_type }}",
        "Cargo.toml",
        "/^\\[package\\]/",
        "if [ -z \"${version}\" ]; then",
        "if [ \"${REF_TYPE}\" = \"tag\" ] && [ \"${REF_NAME}\" != \"v${version}\" ]; then",
        "echo \"version=${version}\" >> \"${GITHUB_OUTPUT}\"",
        "rustup target add ${{ matrix.target }}",
        "ubuntu-24.04",
        "x86_64-unknown-linux-gnu",
        "cargo install cargo-sbom --version 0.10.0 --locked --force",
        "cargo sbom --version",
        "^cargo-sbom 0\\.10\\.0",
        "./scripts/release.sh ${{ matrix.target }}",
        "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9",
        "name: causon-${{ steps.version.outputs.version }}-${{ matrix.target }}",
        "if-no-files-found: error",
        "dist/causon-${{ steps.version.outputs.version }}-${{ matrix.target }}.tar.gz",
        "dist/causon-${{ steps.version.outputs.version }}-${{ matrix.target }}.spdx.json",
        "dist/causon-${{ steps.version.outputs.version }}-${{ matrix.target }}.SHA256SUMS",
    ];
    assert_contains_all("release workflow", RELEASE_WORKFLOW, &workflow_parts);
    assert!(!RELEASE_WORKFLOW.contains("v0.1.0"));
    assert!(!RELEASE_WORKFLOW.contains("causon-0.1.0"));
    assert!(!RELEASE_WORKFLOW.contains("secrets."));
    assert!(!RELEASE_WORKFLOW.contains("softprops/action-gh-release"));
    assert!(!RELEASE_WORKFLOW.contains("gh release"));
    assert!(!RELEASE_WORKFLOW.contains("contents: write"));
    assert!(!RELEASE_WORKFLOW.contains("@v"));
    assert!(!RELEASE_WORKFLOW.contains("@stable"));
}

#[test]
fn readme_badge_matches_package_version() {
    let badge = format!("badge/version-{}-green", env!("CARGO_PKG_VERSION"));
    assert!(README_MD.contains(&badge), "README missing {badge}");
}

#[test]
fn ci_workflow_pins_actions_and_runs_msrv() {
    let parts = [
        "permissions:",
        "contents: read",
        "timeout-minutes: 30",
        "runs-on: ubuntu-24.04",
        "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        "persist-credentials: false",
        "dtolnay/rust-toolchain@e3de266d830a87de7ef0d2a8fd0427848d6e58f1",
        "toolchain: 1.101.0",
        "components: clippy, rustfmt",
        "cargo build --locked --all-targets",
        "cargo fmt --check",
        "cargo clippy --locked --all-targets -- -D warnings",
        "cargo test --locked",
        "taiki-e/install-action@3e258e9f8bebcb4a8b78db183a4c155b8469827b",
        "tool: cargo-deny@0.22.3",
        "cargo deny --version | grep -q '^cargo-deny 0\\.22\\.3'",
        "cargo deny check",
        "msrv:",
        "toolchain: 1.92.0",
        "cargo check --locked --all-targets",
    ];
    assert_contains_all("ci workflow", CI_WORKFLOW, &parts);
    assert_eq!(CI_WORKFLOW.matches("runs-on: ubuntu-24.04").count(), 3);
    assert!(!CI_WORKFLOW.contains("ubuntu-latest"));
    assert!(!CI_WORKFLOW.contains("@v"));
    assert!(!CI_WORKFLOW.contains("@stable"));
}
