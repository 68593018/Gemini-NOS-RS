#!/bin/bash
# T32's point handler was renamed in T33. Patch only the disposable archive.
set -eu
source ~/.cargo/env
sed -e 's@target/t32@target/t35@g' -e 's@\[("AT","da47470"),("BT","HEAD")\]@[("BT","73e5bf5")]@' \
    -e 's/show(q, Some(Prefix::new(\*ip, \*len)?), false, ns)/point(q, Prefix::new(*ip, *len)?, ns)/g' \
    -e 's/"trace-build"/"build"/' tools/t32/trace.py >target/t35/trace32.py
python3 target/t35/trace32.py
sed -e 's@target/t32@target/t35@g' -e 's/for side in ("AB".*:/for side in "B":/' tools/t32/perf.py >target/t35/perf32.py
