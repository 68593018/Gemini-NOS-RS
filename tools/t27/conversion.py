"""Offline conversion rejection matrix, including CRC-valid malformed input."""
from pathlib import Path
import subprocess as sp
import json
import tempfile
import zlib
import struct

tool = "target/release/nos-startup-convert"
image = Path("docs/reports/evidence/RS-T18/startup.bin").read_bytes()
old = json.loads(image[12:-4])
version = struct.unpack_from("<Q",image,4)[0]


def wrap(data):
    body=struct.pack("<IQ",1,version)+data
    return body+struct.pack("<I",zlib.crc32(body))


with tempfile.TemporaryDirectory() as d:
    src,dst = Path(d)/"source",Path(d)/"destination"
    for bad in (b"",image[:-1],image+b"x",wrap(b"{"),
                wrap(json.dumps(dict(old,unknown=1)).encode()),
                wrap(json.dumps(dict(old,interfaces={"bad/name":{}})).encode()),
                wrap(json.dumps(dict(old,interfaces={"e":{"mtu":1}})).encode()),
                wrap(json.dumps(dict(old,routes=old["routes"]*2)).encode()),
                wrap(b'{"interfaces":{"e":{},"e":{}},"routes":[]}'),
                wrap(b'{"interfaces":{"e":{"unknown":1}},"routes":[]}')):
        src.write_bytes(bad)
        assert sp.run([tool,src,dst]).returncode != 0
        assert src.read_bytes()==bad and not dst.exists()
    src.write_bytes(image)
    assert sp.run([tool,src,src]).returncode!=0
    sp.run([tool,src,dst],check=True)
    saved=dst.read_bytes()
    assert src.read_bytes()==image and struct.unpack_from("<IQ",saved)==(2,version)
    assert sp.run([tool,src,dst]).returncode!=0 and dst.read_bytes()==saved
    assert src.read_bytes()==image
    print("PASS original preserved, version retained, duplicate and invalid data rejected")
