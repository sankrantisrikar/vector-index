"""Put one deliberate bug at a time into a copy of the index and check that the tests fail.

  python -m scripts.mutation

A clean run comes first: if the tests fail without a bug, a "catch" means nothing. A bug that
does not compile counts as an error, not as caught.
"""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from scripts.running import ROOT

MUTANTS = [
    ("search stops at the best node it already has", "nearest.rs", "near > *worst", "near >= *worst"),
    ("equal distances have no order", "nearest.rs", ".then(self.id.cmp(&other.id))", ""),
    ("a walk returns nodes that do not match", "search.rs", "if accept.accepts(self, next) {\n                            "
     "scratch.found", "if accept.accepts(self, next) || true {\n                            scratch.found"),
    ("filtering afterwards never tries again", "search.rs", "answer.len() == query.k || ef", "answer.len() <= query.k || ef"),
    ("a stuck walk is not followed by a scan", "search.rs", "if answer.len() < query.k {", "if answer.len() > query.k {"),
    ("the answer ignores exact copies", "lib.rs", "self.copies.get(&node)", "self.copies.get(&u32::MAX)"),
    ("exact copies get their own nodes", "insert.rs", "near.distance == 0.0", "near.distance < 0.0"),
    ("a new node gets no links back", "insert.rs", "self.link_back(link, id, layer);", "let _ = link;"),
    ("the entry point never moves up", "insert.rs", "level > self.graph.level(entry)", "level > 99 + self.graph.level(entry)"),
    ("links are chosen only by distance", "select.rs", ">= candidate.distance", ">= 0.0"),
    ("too few nodes on the upper layers", "random.rs", "random.below(m as u64)", "random.below(4 * m as u64)"),
    ("NaN is accepted", "lib.rs", "x.is_nan() || ", ""),
    ("the checksum is not compared", "persist.rs", "crc32(content).to_le_bytes() != checksum", "false"),
    ("links to missing nodes are loaded", "persist.rs", "(*link as usize) < self.len()", "true"),
    ("the level of a link target is not checked", "persist.rs", "self.level(*link) >= layer", "true"),
    ("loading forgets the exact copies", "persist.rs", "index.copies.entry(*node).or_default().push(*id);", "let _ = (node, id);"),
]


def tests_pass(folder: Path) -> tuple[bool, str]:
    env = {**os.environ, "CARGO_TARGET_DIR": str(folder / "target"), "RUSTFLAGS": "-Awarnings"}
    command = ["cargo", "test", "--no-fail-fast", "-p", "vector-index"]
    result = subprocess.run(command, cwd=folder, env=env, capture_output=True, text=True, timeout=300)
    output = result.stdout + result.stderr
    if "could not compile" in output:
        raise SystemExit(f"a mutant does not compile:\n{output[-3000:]}")
    return result.returncode == 0, ", ".join(sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", output, re.M))))


def main() -> int:
    with tempfile.TemporaryDirectory() as name:
        folder = Path(name) / "copy"
        shutil.copytree(ROOT, folder, ignore=shutil.ignore_patterns("target", "data", ".venv*", ".git", "docs"))
        clean, failed = tests_pass(folder)
        if not clean:
            raise SystemExit(f"the tests fail without a bug: {failed}")
        print("clean run: the tests pass")
        rows = []
        for bug, file, old, new in MUTANTS:
            path = folder / "src" / file
            source = path.read_text()
            if source.count(old) != 1:
                raise SystemExit(f"{bug}: the text to replace is there {source.count(old)} times, not once")
            path.write_text(source.replace(old, new))
            passed, failed = tests_pass(folder)
            path.write_text(source)
            rows.append({"bug": bug, "file": f"src/{file}", "caught": not passed, "failing_tests": failed})
            print("SURVIVED" if passed else "caught  ", bug, "|", failed)
    caught = sum(row["caught"] for row in rows)
    result = {"clean_run_passed": True, "bugs": len(rows), "caught": caught, "rows": rows}
    (ROOT / "results" / "mutation.json").write_text(json.dumps(result, indent=2) + "\n")
    print(f"{caught} of {len(rows)} caught")
    return 0 if caught == len(rows) else 1


if __name__ == "__main__":
    sys.exit(main())
