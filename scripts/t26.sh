#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || source "$HOME/.cargo/env"
out=${2:-target/verification/t26}
mkdir -p "$out"
base=6825b0015cd94ca8fb52a2b1b67381f83ebfde8a
testcmd=(cargo test --locked --release -p nos-platform --lib)
case "${1:-all}" in
 check)
    git merge-base --is-ancestor "$base" HEAD
    git diff --exit-code "$base" -- Cargo.lock Cargo.toml crates/{contract,model,network,router,syscomp} products crates/platform/{Cargo.toml,src/data,src/config/mod.rs}
    python3 scripts/check-workspace.py
    "${testcmd[@]}" config::tables -- --nocapture >"$out/tests.log" 2>&1
    cargo test --locked --release -p nos-platform --test history >"$out/public.log" 2>&1
    cargo run --locked --release -p nos-platform --example t26 >"$out/example.log"
    python3 tools/t25/boundary.py >"$out/api.log"
    ;;
 soak)
    "${testcmd[@]}" --no-run
    getconf CLK_TCK >"$out/clk-tck"
    pids=()
    for mode in current multi; do
      MODE=$mode SECONDS_PER_MODE=600 timeout 720 "${testcmd[@]}" ::endurance26::mixed -- --ignored --nocapture >"$out/$mode.log" 2>&1 &
      pids+=("$!")
    done
    for pid in "${pids[@]}"; do wait "$pid"; done
    ;;
 perf)
    { uname -a; nproc; rustc -Vv; getconf CLK_TCK; git rev-parse HEAD; } >"$out/host.log"
    "${testcmd[@]}" --no-run
    for r in 0 1 2 3; do
      "${testcmd[@]}" ::timings26 -- --ignored --nocapture --test-threads=1
      for n in 1000 10000 100000 1000000; do
        ROWS=$n "${testcmd[@]}" ::disk26 -- --ignored --nocapture --test-threads=1
      done
    done 2>&1 | tee "$out/perf.log" | grep -oE '(BENCH|DISK),.*' >"$out/raw.csv"
    python3 tools/t26/stats.py "$out"
    ;;
 pair)
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    for rev in t25 t26; do
      sha=HEAD
      if [[ $rev == t25 ]]; then sha=$base; fi
      mkdir "$tmp/$rev"
      git archive "$sha" Cargo.lock Cargo.toml crates products tools | tar -xC "$tmp/$rev"
      cp tools/t25/pair.rs "$tmp/$rev/crates/platform/examples/paired.rs"
      cp tools/t26/batch.rs "$tmp/$rev/crates/platform/examples/batch26.rs"
      (cd "$tmp/$rev"; cargo build --locked --release -p nos-platform --example batch26; cargo rustc --locked --release -p nos-platform --example paired -- --check-cfg 'cfg(t22)' )
    done
    for r in 0 1 2 3; do
      order="t25 t26"
      if ((r%2));then order="t26 t25";fi
      for rev in $order;do
        "$tmp/$rev/target/release/examples/batch26" | sed "s/^/$r,$rev,/"
        "$tmp/$rev/target/release/examples/paired" | sed "s/^/$r,$rev,/"
      done
    done >"$out/pair.csv"
    test "$(wc -l <"$out/pair.csv")" = 192
    python3 tools/t26/stats.py "$out"
    ;;
 regression)
    scripts/t25.sh regression "$out/legacy"
    for t in 24 25; do scripts/t$t.sh check "$out/t$t"; done
    for mode in perf pair latency;do scripts/t25.sh "$mode" "$out/t25";done
    ;;
 legacy-soak)
    pids=()
    for t in 23 24 25;do scripts/t$t.sh soak "$out/t$t" & pids+=("$!"); done
    for p in "${pids[@]}";do wait "$p";done
    ;;
 ci)
    python3 tools/t26/ci.py "$out" "${3:?run id}" "${4:?commit SHA}"
    cp docs/reports/evidence/RS-T26/ff.txt "$out/"
    ;;
 verify) python3 tools/t26/verify.py "$out";;
 all)
    for action in check perf pair soak legacy-soak regression; do "$0" "$action" "$out"; done
    if [[ -n ${3:-} ]]; then "$0" ci "$out" "$3" "${4:-$(git rev-parse HEAD)}"; fi
    "$0" verify "$out"
    ;;
 *) exit 2;;
esac
