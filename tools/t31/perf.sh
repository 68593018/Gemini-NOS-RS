set -eu
d=target/t31
for n in 10 100 500 1000; do
 for tag in A B; do
  sudo -n unshare -n bash tools/t31/sample.sh "$n" strace -e sendto,write "$d/$tag/interface-check" >"$d/raw/trace$tag$n.csv" 2>"$d/raw/trace$tag$n.log"
 done
 for i in {0..5};do
  order='A B'
  if ((i%2));then order='B A';fi
  for tag in $order;do
   sudo -n unshare -n bash tools/t31/sample.sh "$n" "$d/$tag/interface-check" >"$d/raw/$tag-$n-$i.csv" 2>"$d/raw/$tag-$n-$i.log"
  done
 done
done
