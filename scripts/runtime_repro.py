"""Run after python3 scripts/perf_build.py runtime (frozen T15)."""
import re
from perf_lab import sandbox, select_variant, emit, R

select_variant("C")
with sandbox() as lab:
    failures = 0
    for i in range(100):
        lab.start(R)
        try:
            lab.stop(R)
        except AssertionError:
            assert not lab.children and not lab.file(R,"sock").exists()
            assert re.search(r"remaining_tasks=[1-9]", lab.log(R))
            failures += 1
        emit(trial=i, log=lab.log(R))
    assert failures
    emit(nonzero=failures)
