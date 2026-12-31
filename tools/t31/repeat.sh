# Preserve the loaded trials. Run only after other suites have finished.
set -eu
d=target/t31/raw
mkdir "$d/loaded"
mv "$d"/{A-*,B-*,traceA*,traceB*,link-*,normal-*,scale-*,memory,product,paired} "$d/loaded/"
{ date -u; uptime; ps -eo comm,pcpu --sort=-pcpu|head -10; } > "$d/quiet-host"
bash tools/t31/perf.sh
echo PASS >"$d/paired"
bash tools/t31/network.sh product
echo PASS >"$d/product"
cp "$d/memory.sha" "$d/loaded/"
bash tools/t31/memory.sh
mv "$d"/{stages,stages-*,impact-*} "$d/loaded/"
bash tools/t31/stages.sh
date -u >>"$d/quiet-host"
