set -eu
d=${1:?output}
mkdir -p target/r2
cp target/release/nos-router target/r2/nos-router
sha256sum target/r2/nos-router >"$d/soak.sha"
for mode in current 2;do
    sudo -n env PYTHONPATH="$PWD/scripts:$PWD/tools/t28:$PWD/tools/t29" python3 -Bu -c 'import network as t,sys
t.m.select=lambda _:None
t.m.nos_lab.ROUTER=t.Path("target/r2/nos-router").resolve()
t.stress(sys.argv[1],600)' "$mode" >"$d/soak-$mode" 2>&1 &
done
wait
python3 -B tools/t29/stability.py "$d" >"$d/stability.md"
