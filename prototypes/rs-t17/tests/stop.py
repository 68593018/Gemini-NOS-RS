"""Isolated negative paths. Kill the blocking child even on assertion failure."""
from process import launch, ready, emit, signal, sp, re, os

os.environ["LAB_STOP_MS"] = "100"
for mode in ("current", "multi-2"):
    for failure in ("panic", "early", "stall", "block"):
        with launch("full", mode, failure) as (child, log, t):
            if failure in ("stall", "block"):
                ready(child, log, t, "fib writes=")
                child.send_signal(signal.SIGTERM)
            if failure == "block":
                ready(child, log, t, "timeout lab-interface")
                try:
                    child.wait(timeout=.5)
                    raise AssertionError(log.read_text())
                except sp.TimeoutExpired:
                    child.kill()
                    assert child.wait(timeout=2) == -signal.SIGKILL
                text = log.read_text()
                assert "blocking worker" in text and "shutdown remaining" not in text
                emit(mode=mode, failure=failure, external_kill=True, cleanup=False, log=text)
                continue
            assert child.wait(timeout=5) != 0
            text = log.read_text()
            assert "shutdown remaining=0 " in text, text
            assert re.findall(r"^joined lab-(\w+)", text, re.M) == ["forwarding", "route", "interface"], text
            if failure == "stall":
                assert "timeout lab-interface" in text and "Cancelled" in text, text
            else:
                assert f"injected {failure}" in text and "early task exit" in text, text
            emit(mode=mode, failure=failure, log=text)
