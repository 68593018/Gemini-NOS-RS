set -eu
d=${OUT:-target/t31/raw}
mkdir -p "$d"
lab(){ bash tools/t30/r2/net.sh "$@"; }
case $1 in
soak)
 for mode in current 2;do
  lab -c 'import network as t,sys
t.m.select=lambda _:None
t.m.nos_lab.ROUTER=t.Path("target/t31/B/nos-router").resolve()
t.stress(sys.argv[1],600)' "$mode" >"$d/soak-$mode" 2>&1 &
 done
 wait
 python3 -B tools/t29/stability.py "$d" >"$d/stability.md";;
product)
 for i in {0..5};do
  for tag in A B;do
   for n in 1000 10000;do
    lab tools/t31/product.py links "$tag" "$n" "$i" >"$d/link-$tag-$n-$i" 2>&1
   done
   lab tools/t31/product.py normal "$tag" 10000 "$i" >"$d/normal-$tag-$i" 2>&1
  done
 done;;
esac
