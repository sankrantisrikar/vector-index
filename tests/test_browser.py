"""Use the page like a visitor: from the local server, and as a static folder like GitHub Pages."""
import subprocess
import threading
import time
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

import pytest
from playwright.sync_api import expect, sync_playwright

from scripts.running import READY, ROOT, running_demo

STEPS = 8
SIZES = [(1366, 768), (390, 844)]
SLOW = 60_000


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


@pytest.fixture(scope="module")
def browser():
    with sync_playwright() as p:
        browser = p.chromium.launch()
        yield browser
        browser.close()


@pytest.fixture(scope="module")
def local():
    with running_demo() as link:
        yield link


@pytest.fixture(scope="module")
def static():
    """Serve the repository, so that the page is below a folder name as on GitHub Pages."""
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHandler, directory=str(ROOT)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_port}/docs/demo/"
    server.shutdown()


@pytest.fixture
def open_page(browser):
    opened = []

    def open_it(link, size=SIZES[0], delay=0.0, motion="reduce", wait=READY):
        context = browser.new_context(viewport={"width": size[0], "height": size[1]}, reduced_motion=motion)
        page, problems = context.new_page(), []
        opened.append((context, problems))
        page.set_default_timeout(SLOW)
        page.on("pageerror", lambda error: problems.append(str(error)))
        page.on("response", lambda answer: problems.append(answer.url) if answer.status >= 400 else None)
        if delay:
            page.route("**/*", lambda route: (time.sleep(delay), route.continue_()))
        page.goto(link)
        page.wait_for_selector(wait)
        return page

    yield open_it
    for context, problems in opened:
        context.close()
        assert problems == []


def go_to(page, step):
    for number in range(1, step + 1):
        page.get_by_text(f"Step {number} of {STEPS}", exact=True).wait_for()
        page.wait_for_selector(READY)
        if number < step:
            page.click("#next")


@pytest.mark.parametrize("size", SIZES)
@pytest.mark.parametrize("source", ["local", "static"])
def test_the_guided_steps_reach_the_end(open_page, request, source, size):
    page = open_page(request.getfixturevalue(source), size)
    assert page.evaluate("scrollY") == 0
    expect(page.get_by_text("Only the benchmark charts are recorded")).to_be_in_viewport()
    go_to(page, 4)
    expect(page.locator("#found")).to_have_text("0 of 10")
    page.click("#next")
    expect(page.locator("#found")).to_have_text("10 of 10")
    page.click("#next")
    expect(page.locator("#strategies tr")).to_have_count(5)
    page.click("#next")
    expect(page.locator("#step-text")).to_contain_text("in uniform noise", timeout=SLOW)
    page.wait_for_selector(READY)
    page.click("#next")
    expect(page.locator("#charts svg.chart")).to_have_count(2)
    expect(page.locator("#bench")).to_be_in_viewport()
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.click("#next")
    expect(page.get_by_text(f"Step 1 of {STEPS}", exact=True)).to_be_visible()


def test_the_browser_and_a_native_build_agree(open_page, static):
    """Also fails if index.wasm was not rebuilt after a change that affects results."""
    native = subprocess.run([ROOT / "target/release/vindex", "fingerprint"], capture_output=True, text=True, check=True)
    page = open_page(static)
    in_browser = page.evaluate("engine.setup(1), engine.grow(20000), engine.fingerprint()")
    assert in_browser == int(native.stdout)


def test_sliders_and_clicks_search_again(open_page, static):
    page = open_page(static)
    go_to(page, 4)
    page.locator("#ef").fill("60")
    expect(page.locator("#found")).to_have_text("10 of 10")
    page.locator("#percent").fill("30")
    expect(page.locator("#strategies tr")).to_have_count(5)
    page.locator("#strategy").select_option("Exact scan")
    expect(page.locator("#found")).to_have_text("10 of 10")
    before = page.locator("#strategies").inner_text()
    page.locator("#percent").fill("100")
    box = page.locator("#map").bounding_box()
    page.locator("#map").click(position={"x": box["width"] * 0.7, "y": box["height"] * 0.8})
    expect(page.locator("#strategies tr")).to_have_count(2)
    assert page.locator("#strategies").inner_text() != before
    page.locator("#time").fill("3")
    expect(page.locator("#found")).to_have_text("searching")


def test_the_keyboard_is_enough(open_page, static):
    page = open_page(static)
    page.locator("#next").focus()
    page.keyboard.press("Enter")
    expect(page.get_by_text(f"Step 2 of {STEPS}", exact=True)).to_be_visible()
    page.locator("#ef").focus()
    page.keyboard.press("ArrowRight")
    expect(page.locator("#ef-value")).to_have_text("21")


def test_motion_plays_and_ends(open_page, static):
    page = open_page(static, motion="no-preference")
    go_to(page, 3)
    expect(page.locator("#found")).to_have_text("10 of 10")


def test_a_slow_connection_only_delays_the_page(open_page, static):
    page = open_page(static, delay=0.7)
    go_to(page, 4)
    expect(page.locator("#charts svg.chart")).to_have_count(2)


def test_a_missing_index_is_explained(browser, static):
    page = browser.new_page()
    page.route("**/index.wasm", lambda route: route.abort())
    page.goto(static)
    expect(page.get_by_role("alert")).to_contain_text("could not start")
    page.close()


def test_missing_results_do_not_stop_the_search(browser, static):
    page = browser.new_page()
    page.route("**/results/*.json", lambda route: route.abort())
    page.goto(static)
    page.wait_for_selector(READY)
    expect(page.locator("#bench-source")).to_contain_text("could not be loaded")
    page.close()
