"""Try the packaged MV3 extension in an isolated local headless browser profile."""

from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from hashlib import sha256
import os
import subprocess
import threading
import tempfile
import zipfile

browser = os.environ.get(
    "BROWSER_BIN", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
)
fixture = b"""<!doctype html><meta charset="utf-8"><title>Local test</title>
<style>body{background:#e3f2fb;font:20px system-ui}#target{width:810px;height:540px}</style>
<div id="target"></div><output>waiting</output>
<script>
  const el=document.querySelector('#target'), result=document.querySelector('output');
  function check(){
    const host=document.querySelector('html > div[aria-hidden=true]');
    if(!host||getComputedStyle(host).pointerEvents!=='none') return;
    // Keep virtual time from finishing before the real GPU texture upload.
    if(!document.getElementById('upload-window')){
      const wait=document.createElement('img');wait.id='upload-window';wait.hidden=true;
      wait.src='/upload-window.svg';document.body.append(wait);
    }
    result.textContent='PASS';
    el.dispatchEvent(new PointerEvent('pointermove',{clientX:322,clientY:340,isPrimary:true,pointerType:'mouse',bubbles:true}));
  }
  window.addEventListener('load',check);
  setTimeout(check,250);setTimeout(check,700);setTimeout(check,1700);
</script>"""


class Page(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/upload-window.svg":
            # Headless virtual timers can finish while createImageBitmap is
            # still pending. Keep this one test response in flight briefly.
            threading.Event().wait(1.25)
            marker = b'<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>'
            self.send_response(200)
            self.send_header("Content-Type","image/svg+xml")
            self.send_header("Content-Length", str(len(marker)))
            self.end_headers()
            self.wfile.write(marker)
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(fixture)))
        self.end_headers()
        self.wfile.write(fixture)

    def log_message(self, *args):
        pass


Path("work").mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(dir="work") as folder:
    root = Path(folder).resolve()
    project = root / "extension"
    if Path("dist/Sovushka-browser.zip").is_file() and os.environ.get("FROM_ZIP"):
        with zipfile.ZipFile("dist/Sovushka-browser.zip") as archive:
            archive.extractall(project)
    else:
        project = Path("web").resolve()
    with ThreadingHTTPServer(("127.0.0.1", 0), Page) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            cmd = [
                browser,
                "--headless",
                "--disable-background-networking",
                "--disable-sync",
                "--no-first-run",
                "--no-default-browser-check",
                "--window-size=850,640",
                "--user-data-dir=" + str(root / "profile"),
                "--virtual-time-budget=2600",
                "--disable-extensions-except=" + str(project),
                "--load-extension=" + str(project),
                "--dump-dom",
                "http://127.0.0.1:" + str(server.server_port) + "/",
            ]
            run = subprocess.run(cmd, capture_output=True, timeout=40, check=True)
            Path("work/extension-check.log").write_bytes(run.stderr)
            Path("work/extension-check.html").write_bytes(run.stdout)
            if b"<output>PASS</output>" not in run.stdout:
                raise RuntimeError(
                    "No extension injection. Use an unpacked-extension capable Chromium build."
                )
            print(
                "PASS: MV3 content script attached to an HTTP test document with passive hit testing."
            )
            # Chromium derives the ID of an unpacked, keyless extension from
            # its absolute path. Load our own pages with an alternate locale
            # so a translated OS cannot mask a stale package dictionary.
            digest = sha256(os.fsencode(project)).hexdigest()[:32]
            extension_id = "".join(chr(ord("a") + int(n, 16)) for n in digest)
            subprocess.run(
                ["node", "tools/browser/locale.mjs", str(project), extension_id],
                timeout=60, check=True,
            )
            for page, phrases in {
                "popup": ["Open settings", "Pause", "Playground"],
                "options": [
                    "Settings", "Character height", "Ball diameter", "Click to move",
                    "Use the ball instead of the arrow", "Make room for typing", "Actual size",
                ],
            }.items():
                html = Path(f"work/extension-{page}.html").read_text(encoding="utf-8")
                assert '<html lang="en">' in html, page
                assert not any("\u3400" <= c <= "\u9fff" for c in html), page
                for phrase in phrases:
                    assert phrase in html, (page, phrase)
                print(f"PASS: English extension {page} with an alternate browser locale.")
            cmd[cmd.index("--dump-dom")] = "--screenshot=" + str(
                Path("work/live-pointer.png").resolve()
            )
            cmd.insert(1, "--force-device-scale-factor=1")
            screenshot = subprocess.run(cmd, capture_output=True, timeout=40, check=True)
            Path("work/extension-live.log").write_bytes(screenshot.stderr)
            assert Path("work/live-pointer.png").stat().st_size > 7000, (
                "No visible character in test capture"
            )
        finally:
            server.shutdown()
            thread.join()
