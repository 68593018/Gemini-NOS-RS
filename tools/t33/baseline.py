"""Before editing, run the T28 product fixture against the merged revision."""
import lab as m
from pathlib import Path
m.select=lambda _:None
m.nos_lab.ROUTER=Path("target/t33/A/nos-router").resolve()
m.nos_lab.CLIENT=Path("target/t33/A/nos-cli").resolve()
for n in (1000,10000):
    m.run("A",n,0)
