set -eu
d=target/t31/raw
for i in {0..5};do
 for tag in A B;do
  for n in 10 100 500 1000;do
   sudo -n unshare -n bash tools/t31/sample.sh "$n" "target/t31/$tag-trace/interface-check" >"$d/stages-$tag-$n-$i" 2>&1
  done
  for n in 1 1000 10000;do
   bash tools/t30/r2/net.sh tools/t31/product.py links "$tag-trace" "$n" "$i" >"$d/impact-$tag-$n-$i" 2>&1
  done
 done
done
echo PASS > "$d/stages"
