#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-target/verification/t19}
old=${2:?provide RS-T18 release directory with nos-router and nos-cli}
mkdir -p "$out"
: >"$out/results"
runcheck(){
 label=$1; shift
 echo "$*" > "$out/$label.log"
 "$@" >> "$out/$label.log" 2>&1
 echo "PASS $label" >> "$out/results"
}
runcheck verify ./scripts/verify.sh
runcheck selections python3 scripts/t18-build.py "$out/trees"
runcheck capabilities cargo test --locked -p nos-platform --test capabilities -- --nocapture
runcheck public-release cargo test --locked --release -p nos-platform --lib --test public_tables -- --nocapture
runcheck benchmarks cargo build --locked --release -p nos-platform --example t19-generic --example t19-public
for name in linux interface route forwarding management; do
 runcheck "$name" scripts/$name-test.sh functional
done
for name in forwarding management; do
 runcheck check-$name python3 scripts/check-$name.py "$out/$name.log"
done
runcheck router scripts/verify-router.sh functional
runcheck topology sudo -n python3 -Bu scripts/m2_accept.py
for mode in current 1 2 4 auto; do
 runcheck runtime-$mode sudo -n python3 -Bu scripts/runtime_lab.py smoke "$mode"
done
runcheck startup sudo -n python3 -Bu scripts/t18-compare.py "$old" target/release startup "$out/startup-t18.bin"
runcheck archive sudo -n python3 -Bu scripts/t19-startup.py
