"""Load the actual T16 file preserved in the T18 evidence set."""
from hashlib import sha256
from pathlib import Path
import nos_lab
import subprocess as sp
from perf_lab import R, check_routes, ready, sandbox

nos_lab.ROUTER = Path("target/release/nos-router").resolve()
nos_lab.CLIENT = Path("target/release/nos-cli").resolve()
archive = Path("docs/reports/evidence/RS-T18/startup.bin")
image = archive.read_bytes()
print(archive, len(image), sha256(image).hexdigest())
with sandbox() as lab:
    lab.ip("r2", "link set link21 up")
    file = lab.file(R, "bin")
    sp.run(["target/release/nos-startup-convert",archive,file],check=True)
    assert archive.read_bytes()==image
    converted=file.read_bytes()
    file.chmod(0o600)
    lab.start(R)
    ready(lab, 3)
    check_routes(lab, 3)
    config = lab.cli(R, "show running-config")
    assert "interface link12" in config and "ip route 198.18.0.2/32" in config
    print(config, lab.cli(R, "show startup-config"), lab.log(R), sep="\n")
    lab.stop(R)
    assert file.read_bytes()==converted and archive.read_bytes()==image
    print("PASS T16 archive, running config, RIB/FIB/kernel, unchanged file")
