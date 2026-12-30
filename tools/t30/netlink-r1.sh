#!/usr/bin/env bash
# Only the disposable source copy contains the deterministic interleaving.
set -euo pipefail
cd "$(dirname "$0")/../.."
source "$HOME/.cargo/env"
base=ef296c95cae8872760d925a7d91e82e36ac37d0a
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive "$base" Cargo.toml Cargo.lock crates products tools | tar -xC "$tmp"
cp tools/t30/netlink-r1.rs "$tmp/tools/linux-check.rs"
python3 - "$tmp/crates/platform/src/linux/route.rs" <<'PY'
from pathlib import Path
import sys
path=Path(sys.argv[1])
s=path.read_text()
point='self.existing(r).await?;\n        self.change(Msg::NewRoute(m), NLM_F_REPLACE)'
assert s.count(point)==1
path.write_text(s.replace(point,'''self.existing(r).await?;
        if std::env::args().nth(2).as_deref() == Some("race") {
            let status = std::process::Command::new("bash")
                .args(["tools/t30/netlink-cases.sh", "interleave"]).status().unwrap();
            assert!(status.success());
        }
        self.change(Msg::NewRoute(m), NLM_F_REPLACE)'''))
PY
cargo build --quiet --locked --manifest-path "$tmp/Cargo.toml" -p nos-platform --features linux-access --example linux-check
echo "base=$base"
uname -srmo
ip -V
sudo -n unshare --net -- bash tools/t30/netlink-cases.sh "$(readlink /proc/self/ns/net)" "$tmp/target/debug/examples/linux-check"
