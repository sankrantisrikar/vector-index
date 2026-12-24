"""Start the demo server for a test or a recording, and stop it afterwards."""
from __future__ import annotations

import subprocess
from contextlib import contextmanager
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
READY = "body[data-state=ready]"


@contextmanager
def running_demo():
    subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=ROOT, check=True)
    server = subprocess.Popen([ROOT / "target/release/vindex", "serve"], cwd=ROOT, stdout=subprocess.PIPE, text=True)
    try:
        # The program prints this line only after it listens.
        yield server.stdout.readline().split()[1]
    finally:
        server.terminate()
        server.wait()
