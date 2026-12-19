"""Drive Native Web in Firefox against disposable YAML and SQLite libraries."""
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from urllib.error import URLError
from urllib.request import urlopen
from zipfile import ZipFile

from selenium import webdriver
from selenium.webdriver.common.by import By
from selenium.webdriver.support import expected_conditions as EC
from selenium.webdriver.support.ui import Select, WebDriverWait

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target/debug/narou_rs"
XMP_COVER = ROOT / "tests/fixtures/fumiloom/xmp.jpg"


def seed(library, mode):
    state = library / ".narou"
    state.mkdir(parents=True)
    if mode == "sqlite":
        (state / "storage-backend").write_text("sqlite")
    (state / "last-run-version").write_text("0.7.1\n")
    (state / "local_setting.yaml").write_text(
        "device: epub\nwebui.feature-tour.seen-version: '0.7.1'\n"
        "convert.add-dc-subject-to-epub: true\n", encoding="utf-8")
    record = dict(id=1, title="Mock Novel", author="Test Author", file_title="[Test Author] Mock Novel",
                  toc_url="https://mock.test/novel/n1234ab/", sitename="mock.test", novel_type=1,
                  end=False, last_update="2026-01-02T00:00:00Z", general_all_no=1, length=57, tags=["probe"])
    (state / "database.yaml").write_text("1: " + json.dumps(record) + "\n")
    book = library / "小説データ" / record["sitename"] / record["file_title"]
    (book / "本文").mkdir(parents=True)
    shutil.copyfile(XMP_COVER, book / "cover.jpg")
    section = dict(index="1", href="/novel/n1234ab/1/", chapter="星の章", subchapter="",
                   subtitle="第一話", file_subtitle="第一話", subdate="2026-01-01 00:00:00",
                   download_time="2026-01-01 00:00:00 +0900")
    toc = {key: record[key] for key in ("title", "author", "toc_url", "novel_type")}
    (book / "toc.yaml").write_text(json.dumps(dict(toc, subtitles=[section]), ensure_ascii=False), encoding="utf-8")
    section["element"] = dict(data_type="text", introduction="旅の始まり。", postscript="旅の終わり。", body="｜港《みなと》に船が着いた。")
    (book / "本文/1 第一話.yaml").write_text(json.dumps(section, ensure_ascii=False), encoding="utf-8")
    return book


def exercise(driver, base, library, book, tool, mode):
    wait = WebDriverWait(driver, 40)

    def element(css):
        return wait.until(EC.element_to_be_clickable((By.CSS_SELECTOR, css)))

    # Tab links appear before storage detection finishes and the click handler is bound.
    global_tab = '#settings-tabs a[data-tab="global"][aria-selected]'

    driver.get(base + "/assets/js/main.js")
    driver.delete_all_cookies()
    token = (library / ".narou/ui_token").read_text().strip()
    driver.add_cookie(dict(name="narou_ui_token", value=token, path="/", httpOnly=True, sameSite="Strict"))
    driver.get(base + "/")
    row = 'tr[data-id="1"] .col-title'
    element(row)
    main = driver.current_window_handle
    element('[data-dropdown="options-menu"]').click()
    element('#action-option-settings').click()
    wait.until(lambda d: len(d.window_handles) > 1 or "/settings" in d.current_url)
    if len(driver.window_handles) > 1:
        driver.switch_to.window(driver.window_handles[-1])
    element(global_tab).click()
    backend = wait.until(EC.presence_of_element_located((By.CSS_SELECTOR, ".storage-mode-current strong")))
    assert backend.get_property("textContent").lower().startswith(mode)
    selector = 'select[data-name="convert.epub-engine"]'
    Select(element(selector)).select_by_value("fumiloom")
    element("#btn-save-settings").click()
    wait.until(lambda d: "設定を保存しました" in d.find_element(By.TAG_NAME, "body").text)
    driver.refresh()
    element(global_tab).click()
    assert element(selector).get_property("value") == "fumiloom"
    if driver.current_window_handle != main:
        driver.close()
        driver.switch_to.window(main)
    driver.get(base + "/")
    element(row).click()
    element("#btn-convert").click()
    # The EPUB output message precedes dc:subject insertion and republication.
    wait.until(lambda d: "変換処理完了: 1/1件" in d.find_element(By.ID, "console").text)
    epub = wait.until(lambda _: next(book.glob("*.epub"), None))
    original = epub.read_bytes()
    with ZipFile(epub) as z:
        opf = z.read("EPUB/book.opf").decode()
        assert "<dc:title>Mock Novel</dc:title>" in opf and "<dc:subject>probe</dc:subject>" in opf
        assert "第一話" in z.read("EPUB/nav.xhtml").decode()
        assert opf.count("cover-image") == 1
        pages = "".join(z.read(n).decode() for n in z.namelist() if n.endswith(".xhtml"))
        assert "<rt>みなと</rt>" in pages and "<hr" in pages
        assert 'class="preface"' in pages and "旅の始まり。" in pages
        assert 'class="afterword"' in pages and "旅の終わり。" in pages
        assert "［＃" not in pages
        cover = XMP_COVER.read_bytes()
        assert b"http://ns.adobe.com/xap/1.0/\x00" in cover
        images = [n for n in z.namelist() if n.lower().endswith((".jpg", ".jpeg"))]
        assert len(images) == 1 and z.read(images[0]) == cover, "XMP JPEG missing or modified"
    tool.unlink()
    driver.refresh()
    element(row).click()
    element("#btn-convert").click()
    wait.until(lambda d: "FumiLoom CLI" in d.find_element(By.ID, "console").text)
    wait.until(lambda d: "変換処理完了: 0/1件" in d.find_element(By.ID, "console").text)
    assert epub.read_bytes() == original
    return epub


def run_mode(driver, root, mode, checker):
    library = root / "library"
    book = seed(library, mode)
    home = root / "home"
    settings = home / ".narousetting"
    settings.mkdir(parents=True)
    (settings / "global_setting.yaml").write_text("server-ws-port: 0\n")
    tool = root / "fumiloom"
    tool.symlink_to(Path(shutil.which("fumiloom")).resolve())
    env = dict(HOME=str(home), USERPROFILE=str(home), PATH=str(root) + ":/usr/bin:/bin",
               LANG="C.UTF-8", NAROU_RS_LEGACY_YAML="0" if mode == "sqlite" else "1")
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    base = f"http://127.0.0.1:{port}"
    server = subprocess.Popen([BINARY, "web", "--no-browser", "--port", str(port)], cwd=library,
                              env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        deadline = time.monotonic() + 40
        while True:
            assert server.poll() is None and time.monotonic() < deadline, "Web startup failed"
            try:
                with urlopen(base + "/", timeout=1):
                    break
            except URLError:
                time.sleep(0.1)
        epub = exercise(driver, base, library, book, tool, mode)
        subprocess.run(["java", "-jar", checker, str(epub)], check=True, timeout=120)
        print(f"PASS Firefox + {mode}: settings, conversion, XMP JPEG, EPUBCheck, missing CLI", flush=True)
    finally:
        server.terminate()
        try:
            server.wait(timeout=5)
        except subprocess.TimeoutExpired:
            server.kill()
            server.wait()


if __name__ == "__main__":
    options = webdriver.FirefoxOptions()
    options.add_argument("-headless")
    if binary := os.environ.get("FIREFOX_BINARY"):
        options.binary_location = binary
    with tempfile.TemporaryDirectory() as directory:
        service = webdriver.FirefoxService(service_args=["--profile-root", directory])
        with webdriver.Firefox(options=options, service=service) as browser:
            browser.set_window_size(1440, 1000)
            for backend in ("yaml", "sqlite"):
                run_mode(browser, Path(directory) / backend, backend, sys.argv[1])
