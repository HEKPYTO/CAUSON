#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

mode="${1:---check}"
if [ "${2+x}" = "x" ]; then
  echo "usage: benches/bench.sh [--write|--check]" >&2
  exit 2
fi
case "$mode" in
  --write|--check) ;;
  *)
    echo "usage: benches/bench.sh [--write|--check]" >&2
    exit 2
    ;;
esac

if [ ! -x target/release/causon ]; then
  echo "error: target/release/causon is missing; run cargo build --release --locked" >&2
  exit 1
fi
if [ ! -x /usr/bin/time ]; then
  echo "error: /usr/bin/time is missing; install GNU time" >&2
  exit 1
fi
if ! command -v date >/dev/null 2>&1; then
  echo "error: date is missing; install GNU coreutils" >&2
  exit 1
fi
clock_probe="$(date +%s%N)"
case "$clock_probe" in
  ""|*[!0-9]*)
    echo "error: date +%s%N does not provide nanosecond timestamps" >&2
    exit 1
    ;;
esac
if ! command -v taskset >/dev/null 2>&1; then
  echo "error: taskset is missing; install util-linux" >&2
  exit 1
fi

work="target/bench"
rm -rf "$work"
mkdir -p "$work"
trap 'rm -rf "$work"' EXIT

cpu_model="$(awk -F': ' '/^model name/ { print $2; exit }' /proc/cpuinfo)"
threads="$(nproc)"
ram_bytes="$(awk '/^MemTotal:/ { printf "%d", $2 * 1024 }' /proc/meminfo)"
allowed_cpus="$(awk '/^Cpus_allowed_list:/ { print $2 }' /proc/self/status)"
run_cpu="${allowed_cpus%%,*}"
run_cpu="${run_cpu%%-*}"
if [ -z "$run_cpu" ]; then
  run_cpu=0
fi
budget_kib=131072
budget_cases=(discrete_1000000 discrete_rolling_1000000 discrete_many_windows_200000)
regression_percent=5
repetitions=7

generate_discrete() {
  local samples="$1"
  local path="$2"
  awk -v n="$samples" 'BEGIN {
    state = 7
    prev_x = 0
    prev_y = 0
    print "X,Y"
    for (i = 0; i < n; i++) {
      state = (state * 48271) % 2147483647
      x = state % 4
      state = (state * 48271) % 2147483647
      b = state % 100
      if (b < 85) {
        y = (prev_x + 1) % 4
      } else {
        y = prev_y
      }
      prev_x = x
      prev_y = y
      print x "," y
    }
  }' > "$path"
}

generate_continuous() {
  local samples="$1"
  local path="$2"
  awk -v n="$samples" 'BEGIN {
    state = 7
    prev_x = 0
    print "X,Y"
    for (i = 0; i < n; i++) {
      state = (state * 48271) % 2147483647
      x = (state % 20001 - 10000) / 10000.0
      state = (state * 48271) % 2147483647
      b = state % 100
      if (b < 85) {
        y = prev_x
      } else {
        y = (state % 20001 - 10000) / 10000.0
      }
      prev_x = x
      printf "%.4f,%.4f\n", x, y
    }
  }' > "$path"
}

json_escape() {
  local value="$1"
  value="${value//\\/\\\\}"
  value="${value//\"/\\\"}"
  printf '%s' "$value"
}

generate_discrete 50000 "$work/discrete_50000.csv"
generate_discrete 200000 "$work/discrete_many_windows_200000.csv"
generate_discrete 1000000 "$work/discrete_1000000.csv"
generate_continuous 50000 "$work/continuous_50000.csv"
generate_continuous 5000 "$work/continuous_5000.csv"

case_order=()
declare -A case_data

run_case() {
  local name="$1"
  local input="$2"
  local samples="$3"
  local estimator="$4"
  local surrogates="$5"
  local window="$6"
  local hop="$7"
  local output="$work/$name.jsonl"
  local timing="$work/$name.time"
  local -a args=(
    analyze "$input"
    --source X
    --target Y
    --estimator "$estimator"
    --lags 1,1
    --surrogates "$surrogates"
    --seed 0
    --format jsonl
  )
  if [ -n "$window" ]; then
    args+=(--window "$window" --hop "$hop")
  fi
  local command="target/release/causon ${args[*]}"
  local elapsed_values=()
  local rss_values=()
  local run start_ns end_ns run_elapsed_ns run_rss
  for ((run = 1; run <= repetitions; run++)); do
    start_ns="$(date +%s%N)"
    /usr/bin/time -f '%M' -o "$timing" taskset -c "$run_cpu" target/release/causon "${args[@]}" > "$output"
    end_ns="$(date +%s%N)"
    if [ "$end_ns" -le "$start_ns" ]; then
      echo "error: non-positive elapsed time for $name" >&2
      exit 1
    fi
    run_elapsed_ns=$((end_ns - start_ns))
    run_rss="$(<"$timing")"
    case "$run_rss" in
      ""|*[!0-9]*)
        echo "error: invalid RSS reading for $name" >&2
        exit 1
        ;;
    esac
    elapsed_values+=("$run_elapsed_ns")
    rss_values+=("$run_rss")
  done
  local median_index=$(((repetitions + 1) / 2))
  local sorted_elapsed sorted_rss min_elapsed_ns median_rss max_rss
  sorted_elapsed="$(printf '%s\n' "${elapsed_values[@]}" | sort -n)"
  sorted_rss="$(printf '%s\n' "${rss_values[@]}" | sort -n)"
  min_elapsed_ns="$(printf '%s\n' "$sorted_elapsed" | sed -n '1p')"
  median_rss="$(printf '%s\n' "$sorted_rss" | sed -n "${median_index}p")"
  max_rss="$(printf '%s\n' "$sorted_rss" | sed -n "${repetitions}p")"
  local elapsed throughput
  elapsed="$(awk -v ns="$min_elapsed_ns" 'BEGIN { printf "%.6f", ns / 1000000000 }')"
  throughput="$(awk -v s="$samples" -v ns="$min_elapsed_ns" 'BEGIN { printf "%.2f", s * 1000000000 / ns }')"
  local sep=$'\x1f'
  case_order+=("$name")
  case_data["$name"]="$samples${sep}$estimator${sep}$surrogates${sep}$window${sep}$hop${sep}$elapsed${sep}$throughput${sep}$median_rss${sep}$max_rss${sep}$command"
}

run_case discrete_50000 "$work/discrete_50000.csv" 50000 discrete 199 "" ""
run_case discrete_1000000 "$work/discrete_1000000.csv" 1000000 discrete 199 "" ""
run_case discrete_rolling_1000000 "$work/discrete_1000000.csv" 1000000 discrete 199 50000 50000
run_case discrete_many_windows_200000 "$work/discrete_many_windows_200000.csv" 200000 discrete 1 100 1
run_case ordinal_50000 "$work/continuous_50000.csv" 50000 ordinal 19 "" ""
run_case kernel_5000 "$work/continuous_5000.csv" 5000 kernel 19 "" ""
run_case ksg_5000 "$work/continuous_5000.csv" 5000 ksg 19 "" ""

printf 'hardware\tcpu_model=%s\tthreads=%s\tram_bytes=%s\n' "$cpu_model" "$threads" "$ram_bytes"
printf 'case\tsamples\testimator\tsurrogates\twindow\thop\telapsed_seconds\tthroughput_samples_per_second\tmedian_rss_kib\tmax_rss_kib\tcommand\n'
for name in "${case_order[@]}"; do
  IFS=$'\x1f' read -r samples estimator surrogates window hop elapsed throughput median_rss max_rss command <<< "${case_data[$name]}"
  if [ -z "$window" ]; then
    window="none"
  fi
  if [ -z "$hop" ]; then
    hop="none"
  fi
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$name" \
    "$samples" \
    "$estimator" \
    "$surrogates" \
    "$window" \
    "$hop" \
    "$elapsed" \
    "$throughput" \
    "$median_rss" \
    "$max_rss" \
    "$command"
done

check_budget() {
  local name samples estimator surrogates window hop elapsed throughput median_rss max_rss command
  for name in "${budget_cases[@]}"; do
    IFS=$'\x1f' read -r samples estimator surrogates window hop elapsed throughput median_rss max_rss command <<< "${case_data[$name]:-}"
    if [ -z "$max_rss" ]; then
      echo "error: missing max RSS for budget case $name" >&2
      return 1
    fi
    if [ "$max_rss" -gt "$budget_kib" ]; then
      echo "error: $name peak RSS $max_rss KiB exceeds budget $budget_kib KiB" >&2
      return 1
    fi
  done
}

if ! check_budget; then
  exit 1
fi

write_baseline() {
  mkdir -p benches
  local target="benches/baseline.json.tmp"
  {
    printf '{\n'
    printf '  "schema_version": 1,\n'
    printf '  "hardware": {\n'
    printf '    "cpu_model": "%s",\n' "$(json_escape "$cpu_model")"
    printf '    "threads": %s,\n' "$threads"
    printf '    "ram_bytes": %s\n' "$ram_bytes"
    printf '  },\n'
    printf '  "generator": "park-miller-48271-mod-2147483647-state-7",\n'
    printf '  "pinned_cpu": %s,\n' "$run_cpu"
    printf '  "regression_percent": %s,\n' "$regression_percent"
    printf '  "repetitions": %s,\n' "$repetitions"
    printf '  "aggregation": "minimum_elapsed",\n'
    printf '  "rss_aggregation": "median",\n'
    printf '  "budget_rss_aggregation": "maximum",\n'
    printf '  "budget_kib": %s,\n' "$budget_kib"
    printf '  "budget_cases": ['
    local budget_name budget_separator=""
    for budget_name in "${budget_cases[@]}"; do
      printf '%s"%s"' "$budget_separator" "$budget_name"
      budget_separator=", "
    done
    printf '],\n'
    printf '  "cases": [\n'
    local name samples estimator surrogates window hop elapsed throughput median_rss max_rss command row_json window_json hop_json separator=""
    for name in "${case_order[@]}"; do
      IFS=$'\x1f' read -r samples estimator surrogates window hop elapsed throughput median_rss max_rss command <<< "${case_data[$name]}"
      if [ -z "$window" ]; then
        window_json="null"
        hop_json="null"
      else
        window_json="$window"
        hop_json="$hop"
      fi
      row_json="{\"name\":\"$name\",\"samples\":$samples,\"estimator\":\"$estimator\",\"surrogates\":$surrogates,\"lags\":[1,1],\"window\":$window_json,\"hop\":$hop_json,\"command\":\"$(json_escape "$command")\",\"elapsed_seconds\":$elapsed,\"throughput_samples_per_second\":$throughput,\"peak_rss_kib\":$median_rss,\"max_rss_kib\":$max_rss}"
      printf '%s    %s' "$separator" "$row_json"
      separator=$',\n'
    done
    printf '\n  ]\n'
    printf '}\n'
  } > "$target"
  mv "$target" benches/baseline.json
}

if [ "$mode" = "--write" ]; then
  write_baseline
  echo "wrote benches/baseline.json"
  exit 0
fi

if [ ! -f benches/baseline.json ]; then
  echo "error: benches/baseline.json is missing; run benches/bench.sh --write" >&2
  exit 1
fi

read_baseline_number() {
  local key="$1"
  awk -v key="$key" '
    $0 ~ "^[[:space:]]*\"" key "\":[[:space:]]*[-0-9.eE+]+" {
      line = $0
      sub("^[[:space:]]*\"" key "\":[[:space:]]*", "", line)
      sub(/[,}].*$/, "", line)
      print line
      exit
    }
  ' benches/baseline.json
}

read_baseline_string() {
  local key="$1"
  awk -v key="$key" '
    $0 ~ "^[[:space:]]*\"" key "\":[[:space:]]*\"" {
      line = $0
      sub("^[[:space:]]*\"" key "\":[[:space:]]*\"", "", line)
      sub(/".*$/, "", line)
      print line
      exit
    }
  ' benches/baseline.json
}

require_positive_integer() {
  local label="$1"
  local value="$2"
  case "$value" in
    ""|*[!0-9]*)
      echo "error: baseline $label must be a positive integer" >&2
      exit 1
      ;;
  esac
  if [ "$value" -le 0 ]; then
    echo "error: baseline $label must be a positive integer" >&2
    exit 1
  fi
}

require_non_negative_integer() {
  local label="$1"
  local value="$2"
  case "$value" in
    ""|*[!0-9]*)
      echo "error: baseline $label must be a non-negative integer" >&2
      exit 1
      ;;
  esac
}

require_positive_number() {
  local label="$1"
  local value="$2"
  if ! awk -v v="$value" 'BEGIN { exit !(v ~ /^[0-9]+([.][0-9]+)?$/ && v > 0) }'; then
    echo "error: baseline $label must be a positive number" >&2
    exit 1
  fi
}

schema_version="$(read_baseline_number schema_version)"
require_positive_integer "schema_version" "$schema_version"
if [ "$schema_version" -ne 1 ]; then
  echo "error: unsupported baseline schema_version $schema_version" >&2
  exit 1
fi

baseline_generator="$(read_baseline_string generator)"
if [ "$baseline_generator" != "park-miller-48271-mod-2147483647-state-7" ]; then
  echo "error: baseline generator does not match the current generator" >&2
  exit 1
fi

baseline_pinned_cpu="$(read_baseline_number pinned_cpu)"
require_non_negative_integer "pinned_cpu" "$baseline_pinned_cpu"

baseline_regression_percent="$(read_baseline_number regression_percent)"
require_positive_number "regression_percent" "$baseline_regression_percent"
if ! awk -v actual="$baseline_regression_percent" -v expected="$regression_percent" 'BEGIN { exit !(actual == expected) }'; then
  echo "error: baseline regression_percent does not match $regression_percent" >&2
  exit 1
fi

baseline_repetitions="$(read_baseline_number repetitions)"
require_positive_integer "repetitions" "$baseline_repetitions"
if [ "$baseline_repetitions" != "$repetitions" ]; then
  echo "error: baseline repetitions $baseline_repetitions does not match $repetitions" >&2
  exit 1
fi

baseline_aggregation="$(read_baseline_string aggregation)"
if [ "$baseline_aggregation" != "minimum_elapsed" ]; then
  echo "error: baseline aggregation does not match minimum_elapsed" >&2
  exit 1
fi

baseline_rss_aggregation="$(read_baseline_string rss_aggregation)"
if [ "$baseline_rss_aggregation" != "median" ]; then
  echo "error: baseline rss_aggregation does not match median" >&2
  exit 1
fi

baseline_budget_rss_aggregation="$(read_baseline_string budget_rss_aggregation)"
if [ "$baseline_budget_rss_aggregation" != "maximum" ]; then
  echo "error: baseline budget_rss_aggregation does not match maximum" >&2
  exit 1
fi

baseline_budget_kib="$(read_baseline_number budget_kib)"
require_positive_integer "budget_kib" "$baseline_budget_kib"
if [ "$baseline_budget_kib" != "$budget_kib" ]; then
  echo "error: baseline budget_kib $baseline_budget_kib does not match $budget_kib" >&2
  exit 1
fi

budget_line="$(awk '/^[[:space:]]*"budget_cases":[[:space:]]*\[/ { print; exit }' benches/baseline.json)"
case "$budget_line" in
  *\[*\]*) ;;
  *)
    echo "error: baseline budget_cases is missing or malformed" >&2
    exit 1
    ;;
esac
baseline_budget_inside="${budget_line#*[}"
baseline_budget_inside="${baseline_budget_inside%%]*}"
baseline_budget_cases="${baseline_budget_inside//\"/}"
baseline_budget_cases="${baseline_budget_cases// /}"
current_budget_cases=""
for budget_name in "${budget_cases[@]}"; do
  if [ -n "$current_budget_cases" ]; then
    current_budget_cases+=","
  fi
  current_budget_cases+="$budget_name"
done
if [ "$baseline_budget_cases" != "$current_budget_cases" ]; then
  echo "error: baseline budget_cases does not match ${current_budget_cases}" >&2
  exit 1
fi

baseline_cpu="$(read_baseline_string cpu_model)"
if [ -z "$baseline_cpu" ]; then
  echo "error: baseline cpu_model is missing" >&2
  exit 1
fi
baseline_threads="$(read_baseline_number threads)"
require_positive_integer "threads" "$baseline_threads"
baseline_ram="$(read_baseline_number ram_bytes)"
require_positive_integer "ram_bytes" "$baseline_ram"

parse_baseline_cases() {
  awk '
    function case_error(message) {
      print "error: baseline case " message > "/dev/stderr"
      exit 1
    }
    function has_field(line, key) {
      return index(line, "\"" key "\":") > 0
    }
    function field_string(line, key, pattern, value) {
      value = ""
      pattern = "\"" key "\":\"[^\"]*\""
      if (match(line, pattern)) {
        value = substr(line, RSTART + length(key) + 4, RLENGTH - length(key) - 5)
      }
      return value
    }
    function field_number(line, key, pattern, value) {
      value = ""
      pattern = "\"" key "\":[0-9.eE+-]+"
      if (match(line, pattern)) {
        value = substr(line, RSTART + length(key) + 3, RLENGTH - length(key) - 3)
      }
      return value
    }
    function field_raw(line, key, pattern, value) {
      value = ""
      pattern = "\"" key "\":[^,}]*"
      if (match(line, pattern)) {
        value = substr(line, RSTART + length(key) + 3, RLENGTH - length(key) - 3)
        gsub(/[[:space:]]/, "", value)
      }
      return value
    }
    function positive_number(line, key, value) {
      value = field_number(line, key)
      if (value == "" || value !~ /^[0-9]+([.][0-9]+)?$/ || value + 0 <= 0) {
        case_error("has missing or non-positive " key)
      }
      return value
    }
    /"name":/ {
      line = $0
      required = "name samples estimator surrogates lags window hop command elapsed_seconds throughput_samples_per_second peak_rss_kib max_rss_kib"
      count = split(required, keys, " ")
      for (i = 1; i <= count; i++) {
        if (!has_field(line, keys[i])) {
          case_error("is missing " keys[i])
        }
      }
      name = field_string(line, "name")
      estimator = field_string(line, "estimator")
      if (name == "") {
        case_error("has an empty name")
      }
      if (estimator == "") {
        case_error(name " has an empty estimator")
      }
      if (index(line, "\"lags\":[1,1]") == 0) {
        case_error(name " has non-canonical lags")
      }
      samples = positive_number(line, "samples")
      surrogates = positive_number(line, "surrogates")
      elapsed = positive_number(line, "elapsed_seconds")
      throughput = positive_number(line, "throughput_samples_per_second")
      rss = positive_number(line, "peak_rss_kib")
      max_rss = positive_number(line, "max_rss_kib")
      if (max_rss + 0 < rss + 0) {
        case_error(name " has max_rss_kib below peak_rss_kib")
      }
      window = field_raw(line, "window")
      hop = field_raw(line, "hop")
      if (window == "null") {
        window = ""
        if (hop != "null") {
          case_error(name " has hop without window")
        }
      } else if (window !~ /^[0-9]+$/ || window + 0 <= 0) {
        case_error(name " has an invalid window")
      }
      if (hop == "null") {
        hop = ""
      } else if (hop !~ /^[0-9]+$/ || hop + 0 <= 0) {
        case_error(name " has an invalid hop")
      }
      command = field_string(line, "command")
      if (command == "") {
        case_error(name " has an empty command")
      }
      printf "%s\037%s\037%s\037%s\037%s\037%s\037%s\037%s\037%s\037%s\037%s\n", name, samples, estimator, surrogates, window, hop, elapsed, throughput, rss, max_rss, command
    }
  ' benches/baseline.json
}

parse_baseline_cases > "$work/baseline_cases.tsv"

declare -A base_samples base_estimator base_surrogates base_window base_hop base_elapsed base_throughput base_rss base_max_rss base_command
baseline_case_count=0
while IFS=$'\x1f' read -r baseline_name baseline_samples baseline_estimator baseline_surrogates baseline_window baseline_hop baseline_elapsed baseline_throughput baseline_rss baseline_max_rss baseline_command; do
  case "$baseline_name" in
    "") continue ;;
  esac
  if [ -n "${base_throughput[$baseline_name]:-}" ]; then
    echo "error: baseline has duplicate case $baseline_name" >&2
    exit 1
  fi
  baseline_case_count=$((baseline_case_count + 1))
  base_samples["$baseline_name"]="$baseline_samples"
  base_estimator["$baseline_name"]="$baseline_estimator"
  base_surrogates["$baseline_name"]="$baseline_surrogates"
  base_window["$baseline_name"]="$baseline_window"
  base_hop["$baseline_name"]="$baseline_hop"
  base_elapsed["$baseline_name"]="$baseline_elapsed"
  base_throughput["$baseline_name"]="$baseline_throughput"
  base_rss["$baseline_name"]="$baseline_rss"
  base_max_rss["$baseline_name"]="$baseline_max_rss"
  base_command["$baseline_name"]="$baseline_command"
done < "$work/baseline_cases.tsv"

if [ "$baseline_case_count" -eq 0 ]; then
  echo "error: baseline contains no cases" >&2
  exit 1
fi
if [ "$baseline_case_count" -ne "${#case_order[@]}" ]; then
  echo "error: baseline case count $baseline_case_count does not match ${#case_order[@]}" >&2
  exit 1
fi
for name in "${budget_cases[@]}"; do
  if [ -z "${base_max_rss[$name]:-}" ]; then
    echo "error: baseline is missing budget case $name" >&2
    exit 1
  fi
done

hardware_match=0
if [ "$cpu_model" = "$baseline_cpu" ] && [ "$ram_bytes" = "$baseline_ram" ] && [ "$threads" = "$baseline_threads" ] && [ "$run_cpu" = "$baseline_pinned_cpu" ]; then
  hardware_match=1
else
  echo "warning: hardware differs from baseline; throughput and RSS regression checks skipped" >&2
  echo "warning: baseline cpu_model=$baseline_cpu threads=$baseline_threads ram_bytes=$baseline_ram pinned_cpu=$baseline_pinned_cpu" >&2
  echo "warning: current cpu_model=$cpu_model threads=$threads ram_bytes=$ram_bytes pinned_cpu=$run_cpu" >&2
fi

regression_failure=0
for name in "${case_order[@]}"; do
  IFS=$'\x1f' read -r samples estimator surrogates window hop elapsed throughput median_rss max_rss command <<< "${case_data[$name]}"
  if [ -z "${base_throughput[$name]:-}" ] || [ -z "${base_rss[$name]:-}" ]; then
    echo "error: baseline is missing case $name" >&2
    exit 1
  fi
  if [ "${base_samples[$name]:-}" != "$samples" ] || [ "${base_estimator[$name]:-}" != "$estimator" ] || [ "${base_surrogates[$name]:-}" != "$surrogates" ] || [ "${base_window[$name]:-}" != "$window" ] || [ "${base_hop[$name]:-}" != "$hop" ] || [ "${base_command[$name]:-}" != "$command" ]; then
    echo "error: baseline parameters for $name do not match the current matrix" >&2
    exit 1
  fi
  baseline_tp="${base_throughput[$name]}"
  current_tp="$throughput"
  baseline_rss_value="${base_rss[$name]}"
  current_rss_value="$median_rss"
  throughput_delta="$(awk -v b="$baseline_tp" -v c="$current_tp" 'BEGIN { if (b == 0) { print "0.00" } else { printf "%.2f", (c - b) * 100.0 / b } }')"
  rss_delta="$(awk -v b="$baseline_rss_value" -v c="$current_rss_value" 'BEGIN { if (b == 0) { print "0.00" } else { printf "%.2f", (c - b) * 100.0 / b } }')"
  status="ok"
  if [ "$hardware_match" -ne 1 ]; then
    status="hardware_mismatch"
  else
    if awk -v b="$baseline_tp" -v c="$current_tp" -v p="$regression_percent" 'BEGIN { exit !(b > 0 && c < b * (1 - p / 100.0)) }'; then
      status="throughput_regression"
      regression_failure=1
    fi
    if awk -v b="$baseline_rss_value" -v c="$current_rss_value" -v p="$regression_percent" 'BEGIN { exit !(b > 0 && c > b * (1 + p / 100.0)) }'; then
      if [ "$status" = "ok" ]; then
        status="rss_regression"
      else
        status="$status,rss_regression"
      fi
      regression_failure=1
    fi
  fi
  printf 'comparison\tcase=%s\tstatus=%s\tthroughput_delta_percent=%s\trss_delta_percent=%s\tbaseline_throughput=%s\tcurrent_throughput=%s\tbaseline_rss_kib=%s\tcurrent_rss_kib=%s\n' \
    "$name" \
    "$status" \
    "$throughput_delta" \
    "$rss_delta" \
    "$baseline_tp" \
    "$current_tp" \
    "$baseline_rss_value" \
    "$current_rss_value"
done

if [ "$hardware_match" -eq 1 ] && [ "$regression_failure" -ne 0 ]; then
  echo "error: benchmark regression exceeds $regression_percent% on matching hardware" >&2
  exit 1
fi
