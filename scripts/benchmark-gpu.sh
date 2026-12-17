#!/usr/bin/env bash
set -euo pipefail

# Reproducible external GPU baseline for the real Burn training path.
#
# This measures device-level memory/utilization with nvidia-smi. It does not
# claim Burn allocator "allocated" or "reserved" bytes; those counters are not
# exposed by the current Burn 0.22 path. The training JSONL remains the source
# for loss, step time and bytes/s.

usage() {
  cat <<'EOF'
Usage: scripts/benchmark-gpu.sh CONFIG OUTPUT_DIR [STEPS] [SAMPLE_MS]

Example:
  scripts/benchmark-gpu.sh configs/train500-mix.toml /workspace/bench/fp32 20 250

OUTPUT_DIR must be a new experiment directory. Existing checkpoints are never
removed by this script.
EOF
}

if [[ $# -lt 2 || $# -gt 4 ]]; then
  usage >&2
  exit 2
fi

config=$1
output_dir=$2
steps=${3:-20}
sample_ms=${4:-250}

if [[ ! -f "$config" ]]; then
  echo "Config not found: $config" >&2
  exit 2
fi
if ! [[ "$steps" =~ ^[1-9][0-9]*$ ]]; then
  echo "STEPS must be a positive integer" >&2
  exit 2
fi
if ! [[ "$sample_ms" =~ ^[1-9][0-9]*$ ]]; then
  echo "SAMPLE_MS must be a positive integer" >&2
  exit 2
fi
command -v nvidia-smi >/dev/null || {
  echo "nvidia-smi is required" >&2
  exit 2
}

if [[ -e "$output_dir" ]] && [[ -n "$(find "$output_dir" -mindepth 1 -maxdepth 1 -print -quit 2>/dev/null)" ]]; then
  echo "Output directory must be empty to protect existing artifacts: $output_dir" >&2
  exit 2
fi
mkdir -p "$output_dir"
run_dir=$(cd "$output_dir" && pwd)
sample_log="$run_dir/nvidia-smi.csv"
train_log="$run_dir/train.stdout.log"
metadata="$run_dir/benchmark.env"

{
  echo "config=$config"
  echo "output_dir=$run_dir"
  echo "steps=$steps"
  echo "sample_ms=$sample_ms"
  echo "started_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "git_commit=$(git rev-parse HEAD 2>/dev/null || echo unknown)"
  echo "cuda_visible_devices=${CUDA_VISIBLE_DEVICES-}"
  echo "nvidia_smi=$(nvidia-smi --query-gpu=driver_version --format=csv,noheader 2>/dev/null | head -n 1 || true)"
} > "$metadata"

echo 'timestamp, index, memory.used [MiB], memory.total [MiB], utilization.gpu [%], power.draw [W]' > "$sample_log"

sample_gpu() {
  while kill -0 "$train_pid" 2>/dev/null; do
    nvidia-smi \
      --query-gpu=timestamp,index,memory.used,memory.total,utilization.gpu,power.draw \
      --format=csv,noheader,nounits >> "$sample_log" || true
    sleep "$(awk "BEGIN { print $sample_ms / 1000 }")"
  done
}

export SHIRO_CHECKPOINTS="$run_dir/checkpoints"
export SHIRO_LOGS="$run_dir/logs"

set +e
cargo run --release --features cuda -- train \
  --config "$config" \
  --steps "$steps" \
  --backend cuda > "$train_log" 2>&1 &
train_pid=$!
sample_gpu &
sampler_pid=$!
wait "$train_pid"
train_status=$?
wait "$sampler_pid" || true
set -e

echo "benchmark_status=$train_status" >> "$metadata"
echo "finished_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "$metadata"

cat <<EOF
Benchmark finished with status $train_status
Metadata: $metadata
GPU samples: $sample_log
Training log: $train_log
JSONL metrics: $SHIRO_LOGS
EOF

exit "$train_status"
