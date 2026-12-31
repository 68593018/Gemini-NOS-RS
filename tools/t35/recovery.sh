#!/bin/bash
set -eu
sed 's@target/r2/nos-router@target/t35/B/nos-router@' tools/t30/r2/recovery.py >target/t35/recovery.py
bash tools/t30/r2/net.sh target/t35/recovery.py
