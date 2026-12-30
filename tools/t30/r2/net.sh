#!/usr/bin/env bash
set -eu
sudo -n env PYTHONPATH="$PWD/scripts:$PWD/tools/t28:$PWD/tools/t29" python3 -Bu "$@"
