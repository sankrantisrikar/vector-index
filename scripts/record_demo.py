"""Record the guided demo from a real local run into docs/media. It takes about 80 seconds.

  python -m scripts.record_demo

It refuses to run with uncommitted code, so that the recording shows a commit that exists.
"""
from __future__ import annotations

import subprocess
import tempfile
from pathlib import Path

import imageio_ffmpeg
from playwright.sync_api import sync_playwright

from scripts.running import READY, ROOT, running_demo

MEDIA = ROOT / "docs" / "media"
SIZE = {"width": 1280, "height": 960}
STEPS = 8
READ_SECONDS = {1: 7, 2: 9, 3: 9, 4: 9, 5: 8, 6: 11, 7: 9, 8: 9}
CODE = ["src", "cli", "wasm", "docs/demo", "results", "Cargo.lock"]


def encode(video: Path) -> None:
    ffmpeg = imageio_ffmpeg.get_ffmpeg_exe()
    quiet = [ffmpeg, "-y", "-loglevel", "error", "-i"]
    subprocess.run([*quiet, str(video), "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "24",
                    "-movflags", "+faststart", str(MEDIA / "demo.mp4")], check=True)
    # From the MP4, which has less noise between frames than the raw video, so the GIF is smaller.
    subprocess.run([*quiet, str(MEDIA / "demo.mp4"), "-vf",
                    "fps=3,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=256:stats_mode=full[p];"
                    "[b][p]paletteuse=dither=none:diff_mode=rectangle", str(MEDIA / "demo.gif")], check=True)


def main() -> None:
    changed = subprocess.run(["git", "status", "--porcelain", "--", *CODE], cwd=ROOT, check=True, capture_output=True)
    if changed.stdout:
        raise SystemExit("Commit your code first, so that the recording shows a commit that exists.")
    MEDIA.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder, running_demo() as link, sync_playwright() as p:
        browser = p.chromium.launch()
        context = browser.new_context(viewport=SIZE, record_video_dir=folder, record_video_size=SIZE)
        page = context.new_page()
        page.goto(link)
        for step in range(1, STEPS + 1):
            page.get_by_text(f"Step {step} of {STEPS}", exact=True).wait_for()
            page.wait_for_selector(READY)
            if step == 7:
                page.locator("#step-text", has_text="With the same settings").wait_for(timeout=60000)
            page.wait_for_timeout(READ_SECONDS[step] * 1000)
            if step in (4, 8):
                page.screenshot(path=MEDIA / {4: "missed.png", 8: "benchmarks.png"}[step])
            if step < STEPS:
                page.locator("#next").hover()
                page.wait_for_timeout(300)
                page.locator("#next").click()
        context.close()
        browser.close()
        encode(next(Path(folder).glob("*.webm")))
    print(f"Wrote {MEDIA}")


if __name__ == "__main__":
    main()
