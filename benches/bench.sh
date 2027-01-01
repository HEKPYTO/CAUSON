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
repetitions=5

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
  local run
  for ((run = 1; run <= repetitions; run++)); do
    /usr/bin/time -f '%e %M' -o "$timing" taskset -c "$run_cpu" target/release/causon "${args[@]}" > "$output"
    local run_elapsed run_rss
    read -r run_elapsed run_rss < "$timing"
    elapsed_values+=("$run_elapsed")
    rss_values+=("$run_rss")
  done
  local median_index=$((repetitions / 2 + 1))
  local elapsed
  elapsed="$(printf '%s\n' "${elapsed_values[@]}" | sort -n | sed -n "${median_index}p")"
  local rss
  rss="$(printf '%s\n' "${rss_values[@]}" | sort -n | sed -n "${median_index}p")"
  local throughput
  throughput="$(awk -v s="$samples" -v e="$elapsed" 'BEGIN { printf "%.2f", s / e }')"
  local sep=$'\x1f'
  case_order+=("$name")
  case_data["$name"]="$samples${sep}$estimator${sep}$surrogates${sep}$window${sep}$hop${sep}$elapsed${sep}$throughput${sep}$rss${sep}$command"
}

run_case discrete_50000 "$work/discrete_50000.csv" 50000 discrete 199 "" ""
run_case discrete_1000000 "$work/discrete_1000000.csv" 1000000 discrete 199 "" ""
run_case discrete_rolling_1000000 "$work/discrete_1000000.csv" 1000000 discrete 199 50000 50000
run_case ordinal_50000 "$work/continuous_50000.csv" 50000 ordinal 19 "" ""
run_case kernel_5000 "$work/continuous_5000.csv" 5000 kernel 19 "" ""
run_case ksg_5000 "$work/continuous_5000.csv" 5000 ksg 19 "" ""

printf 'hardware\tcpu_model=%s\tthreads=%s\tram_bytes=%s\n' "$cpu_model" "$threads" "$ram_bytes"
printf 'case\tsamples\testimator\tsurrogates\twindow\thop\telapsed_seconds\tthroughput_samples_per_second\tpeak_rss_kib\tcommand\n'
for name in "${case_order[@]}"; do
  IFS=$'\x1f' read -r samples estimator surrogates window hop elapsed throughput rss command <<< "${case_data[$name]}"
  if [ -z "$window" ]; then
    window="none"
  fi
  if [ -z "$hop" ]; then
    hop="none"
  fi
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$name" \
    "$samples" \
    "$estimator" \
    "$surrogates" \
    "$window" \
    "$hop" \
    "$elapsed" \
    "$throughput" \
    "$rss" \
    "$command"
done

check_budget() {
  local name samples estimator surrogates window hop elapsed throughput rss command
  for name in discrete_1000000 discrete_rolling_1000000; do
    IFS=$'\x1f' read -r samples estimator surrogates window hop elapsed throughput rss command <<< "${case_data[$name]:-}"
    if [ -z "$rss" ]; then
      echo "error: missing RSS for budget case $name" >&2
      return 1
    fi
    if [ "$rss" -gt "$budget_kib" ]; then
      echo "error: $name peak RSS $rss KiB exceeds budget $budget_kib KiB" >&2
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
    printf '  "regression_percent": 5,\n'
    printf '  "repetitions": %s,\n' "$repetitions"
    printf '  "aggregation": "median",\n'
    printf '  "budget_kib": %s,\n' "$budget_kib"
    printf '  "budget_cases": ["discrete_1000000", "discrete_rolling_1000000"],\n'
    printf '  "cases": [\n'
    local name samples estimator surrogates window hop elapsed throughput rss command row_json window_json hop_json separator=""
    for name in "${case_order[@]}"; do
      IFS=$'\x1f' read -r samples estimator surrogates window hop elapsed throughput rss command <<< "${case_data[$name]}"
      if [ -z "$window" ]; then
        window_json="null"
        hop_json="null"
      else
        window_json="$window"
        hop_json="$hop"
      fi
      row_json="{\"name\":\"$name\",\"samples\":$samples,\"estimator\":\"$estimator\",\"surrogates\":$surrogates,\"lags\":[1,1],\"window\":$window_json,\"hop\":$hop_json,\"command\":\"$(json_escape "$command")\",\"elapsed_seconds\":$elapsed,\"throughput_samples_per_second\":$throughput,\"peak_rss_kib\":$rss}"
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

baseline_cpu="$(awk '/^[[:space:]]*"cpu_model":/ { sub(/^[[:space:]]*"cpu_model":[[:space:]]*"/, ""); sub(/",[[:space:]]*$/, ""); print; exit }' benches/baseline.json)"
baseline_threads="$(awk '/^[[:space:]]*"threads":/ { gsub(/[^0-9]/, ""); print; exit }' benches/baseline.json)"
baseline_ram="$(awk '/^[[:space:]]*"ram_bytes":/ { gsub(/[^0-9]/, ""); print; exit }' benches/baseline.json)"
if [ -z "$baseline_cpu" ] || [ -z "$baseline_threads" ] || [ -z "$baseline_ram" ]; then
  echo "error: benches/baseline.json has incomplete hardware metadata" >&2
  exit 1
fi

parse_baseline_cases() {
  awk '
    /"name":/ {
      line = $0
      name = field_string(line, "name")
      samples = field_number(line, "samples")
      estimator = field_string(line, "estimator")
      surrogates = field_number(line, "surrogates")
      elapsed = field_number(line, "elapsed_seconds")
      throughput = field_number(line, "throughput_samples_per_second")
      rss = field_number(line, "peak_rss_kib")
      printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\n", name, samples, estimator, surrogates, elapsed, throughput, rss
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
  ' benches/baseline.json
}

declare -A base_samples base_estimator base_surrogates base_elapsed base_throughput base_rss
while IFS=$'\t' read -r baseline_name baseline_samples baseline_estimator baseline_surrogates baseline_elapsed baseline_throughput baseline_rss; do
  base_samples["$baseline_name"]="$baseline_samples"
  base_estimator["$baseline_name"]="$baseline_estimator"
  base_surrogates["$baseline_name"]="$baseline_surrogates"
  base_elapsed["$baseline_name"]="$baseline_elapsed"
  base_throughput["$baseline_name"]="$baseline_throughput"
  base_rss["$baseline_name"]="$baseline_rss"
done < <(parse_baseline_cases)

hardware_match=0
if [ "$cpu_model" = "$baseline_cpu" ] && [ "$ram_bytes" = "$baseline_ram" ] && [ "$threads" = "$baseline_threads" ]; then
  hardware_match=1
else
  echo "warning: hardware differs from baseline; throughput and RSS regression checks skipped" >&2
  echo "warning: baseline cpu_model=$baseline_cpu threads=$baseline_threads ram_bytes=$baseline_ram" >&2
  echo "warning: current cpu_model=$cpu_model threads=$threads ram_bytes=$ram_bytes" >&2
fi

regression_failure=0
for name in "${case_order[@]}"; do
  IFS=$'\x1f' read -r samples estimator surrogates window hop elapsed throughput rss command <<< "${case_data[$name]}"
  if [ -z "${base_throughput[$name]:-}" ] || [ -z "${base_rss[$name]:-}" ]; then
    echo "error: baseline is missing case $name" >&2
    exit 1
  fi
  if [ "${base_samples[$name]:-}" != "$samples" ] || [ "${base_estimator[$name]:-}" != "$estimator" ] || [ "${base_surrogates[$name]:-}" != "$surrogates" ]; then
    echo "error: baseline parameters for $name do not match the current matrix" >&2
    exit 1
  fi
  baseline_tp="${base_throughput[$name]}"
  current_tp="$throughput"
  baseline_rss_value="${base_rss[$name]}"
  current_rss_value="$rss"
  throughput_delta="$(awk -v b="$baseline_tp" -v c="$current_tp" 'BEGIN { if (b == 0) { print "0.00" } else { printf "%.2f", (c - b) * 100.0 / b } }')"
  rss_delta="$(awk -v b="$baseline_rss_value" -v c="$current_rss_value" 'BEGIN { if (b == 0) { print "0.00" } else { printf "%.2f", (c - b) * 100.0 / b } }')"
  status="ok"
  if [ "$hardware_match" -ne 1 ]; then
    status="hardware_mismatch"
  else
    if awk -v b="$baseline_tp" -v c="$current_tp" 'BEGIN { exit !(b > 0 && c < b * 0.95) }'; then
      status="throughput_regression"
      regression_failure=1
    fi
    if awk -v b="$baseline_rss_value" -v c="$current_rss_value" 'BEGIN { exit !(b > 0 && c > b * 1.05) }'; then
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
  echo "error: benchmark regression exceeds 5% on matching hardware" >&2
  exit 1
fi
