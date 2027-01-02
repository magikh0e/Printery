"""Drive Printery and Headfit through a click path and record it.

Two webm clips into promo/, which tools/promo-build.sh then cuts into the reel.
Recording and composing are separate on purpose: the capture is the slow,
flaky half, and re-cutting titles should not mean re-driving two apps.

Needs both local servers up, which is what .claude/launch.json starts:
    printvault-app  on 9123   the app itself, opened with ?demo
    printvault-site on 9124   serves site/headfit.html

?demo matters. It fills the library with an invented one, so nothing anybody's
real folder contains ends up in a video, and the banner saying so stays on
screen rather than being cropped out.

    py tools/promo-record.py            both
    py tools/promo-record.py headfit    just that one, when a click path changed
"""
from pathlib import Path
from playwright.sync_api import sync_playwright
import shutil
import sys
import time

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "promo"
APP = "http://localhost:9123/index.html?demo"
HEADFIT = "http://localhost:9124/headfit.html"
# Portrait, because the reel is portrait. Filming at 1280x800 and scaling it
# into a 1080x1920 canvas left the clip filling barely a third of the height
# with dead space above and below. Both apps hold up at 1000x1400: Printery
# keeps its sidebar and a three wide grid, Headfit keeps a large viewport.
SIZE = {"width": 1000, "height": 1400}


def beat(page, seconds):
    """A pause long enough to read what just happened."""
    page.wait_for_timeout(int(seconds * 1000))


def record(pw, url, name, steps):
    # channel="chrome" uses the Chrome already installed on this machine.
    # Playwright pins its own chromium build and the one it wants is usually not
    # the one on disk, which turns "make a video" into a 150 MB download for no
    # gain: the thing being filmed is a web app in Chrome either way.
    browser = pw.chromium.launch(channel="chrome")
    ctx = browser.new_context(viewport=SIZE, record_video_dir=str(OUT / "raw"),
                              record_video_size=SIZE, device_scale_factor=1)
    page = ctx.new_page()
    page.goto(url, wait_until="load")
    try:
        steps(page)
    finally:
        video = page.video
        ctx.close()
        browser.close()
        src = Path(video.path())
        dest = OUT / f"{name}.webm"
        dest.unlink(missing_ok=True)
        shutil.move(str(src), str(dest))
        print(f"  {dest.name}  {dest.stat().st_size // 1024} KB")


def printvault(page):
    """Library, one model, then the things the reel exists to show off:
    a multi-colour print logged against every spool it used, a spool that
    remembers what printed well on it, the queue checking every colour,
    and picking several models at once in the light theme."""
    beat(page, 1.6)                      # the library draws itself
    for _ in range(4):                   # a short look down the grid
        page.mouse.wheel(0, 160)
        beat(page, 0.2)
    beat(page, 0.4)
    page.mouse.wheel(0, -1200)
    beat(page, 0.4)

    def tab(name, hold):
        t = page.locator("nav button", has_text=name).first
        if t.count():
            t.click()
            beat(page, hold)
        else:
            print(f"  (no {name} tab, skipped)", file=sys.stderr)

    # A model tile is div.pv-card with an onclick of PV.Library.click(event, id).
    # Sorted by name, the first is the Articulated Dragon, which the demo slices
    # in three colours; that is what makes the next step worth filming.
    card = page.locator("div.pv-card").first
    if card.count():
        card.click()
        beat(page, 2.4)                  # one model, its files and its settings
        log = page.locator("#modal .pv-mf button", has_text="Log print").first
        if log.count():
            log.click()
            beat(page, 3.0)              # a row per colour, each on its own spool
        page.keyboard.press("Escape")
        beat(page, 0.3)
        if page.locator("#modal .pv-mh").count():   # Escape can step back to the model first
            page.keyboard.press("Escape")
        beat(page, 0.4)
    else:
        print("  (no model card found, skipped the detail view)", file=sys.stderr)

    tab("Filament", 0.7)
    worked = page.get_by_role("button", name="What worked with Polymaker PLA Galaxy Black").first
    if worked.count():
        worked.click()
        beat(page, 3.0)                  # the settings that printed well on it
        page.keyboard.press("Escape")
        beat(page, 0.4)
    else:
        print("  (no What worked button, skipped)", file=sys.stderr)

    tab("Queue", 2.6)                    # grams needed against grams left, per spool

    tab("Library", 0.5)
    theme = page.get_by_role("button", name="Toggle theme").first
    if theme.count():
        theme.click()
        beat(page, 0.6)
    cards = page.locator("div.pv-card")
    for i in (1, 2, 4):                  # Ctrl-click picks, it does not open
        if cards.count() > i:
            cards.nth(i).click(modifiers=["Control"])
            beat(page, 0.35)
    beat(page, 2.0)


def headfit(page):
    beat(page, 3.0)                      # three.js, and the head gets built

    def press(label, hold):
        b = page.get_by_role("button", name=label, exact=True).first
        if b.count():
            b.click()
            beat(page, hold)
        else:
            print(f"  (no button called {label}, skipped)", file=sys.stderr)

    press("Large", 1.6)                  # the head changes shape on screen

    # Since 0.9 the generated shell follows the head, so on its own it is clear
    # all round and the paint is one flat colour. Sliding it back a little, the
    # way a helmet sits wrong on a real head, makes it bite at the brow, which
    # is the picture that explains the tool. Arrow keys rather than a click, so
    # it slides on camera instead of jumping: 28 steps of 0.5 mm.
    slider = page.get_by_label("Front / back", exact=True).first
    if slider.count():
        slider.scroll_into_view_if_needed()
        slider.focus()
        for _ in range(28):
            page.keyboard.press("ArrowLeft")
            page.wait_for_timeout(35)
        beat(page, 0.8)
    else:
        print("  (no Front / back slider, skipped)", file=sys.stderr)

    # The side panel is <details> sections. Fit check holds the button that
    # does the actual work.
    # Since 0.9.1 it starts open, and clicking an open summary would fold
    # the button away, so only open it if it is shut.
    fit = page.locator("details.grp", has=page.locator("summary", has_text="Fit check")).first
    if fit.count() and not fit.evaluate("d => d.open"):
        fit.locator("summary").click()
        beat(page, 1.0)

    press("Analyse fit", 3.4)            # clearance painted on, red at the brow
    # Side then back to iso. Top is left out on purpose: straight down, a head
    # with no face in frame is an egg, and it undoes the work the previous eight
    # seconds did to make it read as a head.
    press("Side", 2.2)
    press("Iso", 2.4)


if __name__ == "__main__":
    (OUT / "raw").mkdir(parents=True, exist_ok=True)
    want = sys.argv[1:] or ["printvault", "headfit"]
    jobs = {"printvault": (APP, printvault), "headfit": (HEADFIT, headfit)}
    for name in want:
        if name not in jobs:
            sys.exit(f"no click path called {name}; try {' or '.join(jobs)}")
    t0 = time.time()
    with sync_playwright() as pw:
        for name in want:
            url, steps = jobs[name]
            print(f"recording {name}")
            record(pw, url, name, steps)
    shutil.rmtree(OUT / "raw", ignore_errors=True)
    print(f"done in {time.time() - t0:.0f}s")
