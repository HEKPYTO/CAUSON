use causon::{Estimator, Report, SCHEMA_VERSION, WindowBounds, WindowResult};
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
        json!({"type": "string", "minLength": 1})
    );
    assert_eq!(
        schema["properties"]["target"],
        json!({"type": "string", "minLength": 1})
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
    assert_eq!(
        schema["properties"]["surrogates"],
        json!({"type": "integer", "minimum": 1})
    );
    assert_eq!(
        schema["properties"]["seed"],
        json!({"type": "integer", "minimum": 0})
    );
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
        "fixed k=3 and noise 0.0",
        "infomeasure 0.7.0",
        "KSG ignores configured lags, history, and step",
        "fixed-lag limitation",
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
fn release_assets_and_configured_targets_present() {
    let version = env!("CARGO_PKG_VERSION");
    let script_parts = [
        "#!/usr/bin/env bash",
        "set -euo pipefail",
        "Cargo.toml",
        "for tool in awk bash cargo cargo-sbom tar gzip",
        "package_name=\"causon-${version}-${target}\"",
        "x86_64-unknown-linux-gnu",
        "cargo build --release --locked --target \"${target}\"",
        "target/${target}/release/causon",
        "README.md",
        "LICENSE",
        "man/causon.1",
        "completions/causon.bash",
        "completions/_causon",
        "completions/causon.fish",
        "schema/causon-v1.schema.json",
        "cp src/README.md \"${stage_dir}/src/README.md\"",
        "cp src/cli/README.md \"${stage_dir}/src/cli/README.md\"",
        "cp src/error/README.md \"${stage_dir}/src/error/README.md\"",
        "cp src/estimate/README.md \"${stage_dir}/src/estimate/README.md\"",
        "cp src/input/README.md \"${stage_dir}/src/input/README.md\"",
        "cp src/report/README.md \"${stage_dir}/src/report/README.md\"",
        "cp src/stats/README.md \"${stage_dir}/src/stats/README.md\"",
        "cp src/surrogate/README.md \"${stage_dir}/src/surrogate/README.md\"",
        "cp src/window/README.md \"${stage_dir}/src/window/README.md\"",
        "cp benches/README.md \"${stage_dir}/benches/README.md\"",
        "cp completions/README.md \"${stage_dir}/completions/README.md\"",
        "cp man/README.md \"${stage_dir}/man/README.md\"",
        "cp schema/README.md \"${stage_dir}/schema/README.md\"",
        "cp scripts/README.md \"${stage_dir}/scripts/README.md\"",
        "SHA256SUMS",
        "chmod 755",
        "trap 'rm -rf \"${work_dir}\"' EXIT",
        "tar -czf",
        "cargo sbom --output-format spdx_json_2_3 --cargo-package causon",
        "sha256sum",
        "shasum -a 256",
    ];
    assert_contains_all("release script", RELEASE_SCRIPT, &script_parts);
    assert!(!RELEASE_SCRIPT.contains(&format!("causon-{version}-")));

    let tag = format!("\"v{version}\"");
    let artifact = format!("causon-{version}-${{{{ matrix.target }}}}");
    let artifact_name = format!("name: {artifact}");
    let tarball_path = format!("dist/{artifact}.tar.gz");
    let sbom_path = format!("dist/{artifact}.spdx.json");
    let sums_path = format!("dist/{artifact}.SHA256SUMS");
    let workflow_parts = [
        "workflow_dispatch",
        "push:",
        "tags:",
        tag.as_str(),
        "permissions:",
        "contents: read",
        "timeout-minutes: 60",
        "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        "persist-credentials: false",
        "dtolnay/rust-toolchain@e3de266d830a87de7ef0d2a8fd0427848d6e58f1",
        "toolchain: 1.101.0",
        "rustup target add ${{ matrix.target }}",
        "ubuntu-24.04",
        "x86_64-unknown-linux-gnu",
        "cargo install cargo-sbom --version 0.10.0 --locked --force",
        "cargo sbom --version",
        r"^cargo-sbom 0\.10\.0",
        "./scripts/release.sh ${{ matrix.target }}",
        "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9",
        artifact_name.as_str(),
        tarball_path.as_str(),
        sbom_path.as_str(),
        sums_path.as_str(),
    ];
    assert_contains_all("release workflow", RELEASE_WORKFLOW, &workflow_parts);
    assert!(!RELEASE_WORKFLOW.contains("secrets."));
    assert!(!RELEASE_WORKFLOW.contains("softprops/action-gh-release"));
    assert!(!RELEASE_WORKFLOW.contains("gh release"));
    assert!(!RELEASE_WORKFLOW.contains("contents: write"));
    assert!(!RELEASE_WORKFLOW.contains("@v"));
    assert!(!RELEASE_WORKFLOW.contains("@stable"));

    assert_contains_all(
        "deny config targets",
        DENY_CONFIG,
        &["\"x86_64-unknown-linux-gnu\""],
    );
}

#[test]
fn release_script_checksums_match_staged_files() {
    let staged = concat!(
        "cp \"target/${target}/release/causon\" \"${stage_dir}/causon\"\n",
        "chmod 755 \"${stage_dir}/causon\"\n",
        "cp README.md LICENSE \"${stage_dir}/\"\n",
        "cp man/causon.1 \"${stage_dir}/man/causon.1\"\n",
        "cp completions/causon.bash completions/_causon completions/causon.fish \"${stage_dir}/completions/\"\n",
        "cp schema/causon-v1.schema.json \"${stage_dir}/schema/causon-v1.schema.json\"\n",
        "cp src/README.md \"${stage_dir}/src/README.md\"\n",
        "cp src/cli/README.md \"${stage_dir}/src/cli/README.md\"\n",
        "cp src/error/README.md \"${stage_dir}/src/error/README.md\"\n",
        "cp src/estimate/README.md \"${stage_dir}/src/estimate/README.md\"\n",
        "cp src/input/README.md \"${stage_dir}/src/input/README.md\"\n",
        "cp src/report/README.md \"${stage_dir}/src/report/README.md\"\n",
        "cp src/stats/README.md \"${stage_dir}/src/stats/README.md\"\n",
        "cp src/surrogate/README.md \"${stage_dir}/src/surrogate/README.md\"\n",
        "cp src/window/README.md \"${stage_dir}/src/window/README.md\"\n",
        "cp benches/README.md \"${stage_dir}/benches/README.md\"\n",
        "cp completions/README.md \"${stage_dir}/completions/README.md\"\n",
        "cp man/README.md \"${stage_dir}/man/README.md\"\n",
        "cp schema/README.md \"${stage_dir}/schema/README.md\"\n",
        "cp scripts/README.md \"${stage_dir}/scripts/README.md\"\n",
        "\n(\n",
    );
    assert!(
        RELEASE_SCRIPT.contains(staged),
        "staged release files changed"
    );
    let checksummed = concat!(
        "    cd \"${stage_dir}\"\n",
        "    \"${checksum_cmd[@]}\" \\\n",
        "        causon \\\n",
        "        README.md \\\n",
        "        LICENSE \\\n",
        "        man/causon.1 \\\n",
        "        completions/causon.bash \\\n",
        "        completions/_causon \\\n",
        "        completions/causon.fish \\\n",
        "        schema/causon-v1.schema.json \\\n",
        "        src/README.md \\\n",
        "        src/cli/README.md \\\n",
        "        src/error/README.md \\\n",
        "        src/estimate/README.md \\\n",
        "        src/input/README.md \\\n",
        "        src/report/README.md \\\n",
        "        src/stats/README.md \\\n",
        "        src/surrogate/README.md \\\n",
        "        src/window/README.md \\\n",
        "        benches/README.md \\\n",
        "        completions/README.md \\\n",
        "        man/README.md \\\n",
        "        schema/README.md \\\n",
        "        scripts/README.md > SHA256SUMS\n",
        "    \"${checksum_cmd[@]}\" -c SHA256SUMS >/dev/null\n",
        ")\n",
    );
    assert!(
        RELEASE_SCRIPT.contains(checksummed),
        "inner SHA256SUMS list does not match staged release files"
    );
}

#[test]
fn ci_workflow_pins_actions_and_runs_msrv() {
    let parts = [
        "permissions:",
        "contents: read",
        "timeout-minutes: 30",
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
        "msrv:",
        "toolchain: 1.92.0",
        "cargo check --locked --all-targets",
    ];
    assert_contains_all("ci workflow", CI_WORKFLOW, &parts);
    assert!(!CI_WORKFLOW.contains("@v"));
    assert!(!CI_WORKFLOW.contains("@stable"));
}
