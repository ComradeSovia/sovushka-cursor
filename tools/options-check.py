"""Build a disposable settings fixture using the actual packaged controls."""

import base64
import re
from pathlib import Path

root = Path("web")
fixture = root.joinpath("options.html").read_text()
assert '<script src="options.js"></script>' in fixture
fixture = fixture.replace('href="options.css"', 'href="../web/options.css"')
fixture = fixture.replace('src="assets/', 'src="../web/assets/').replace(
    'href="icons/', 'href="../web/icons/'
)
script = Path("tools/options-check.js").read_text()
engine = base64.b64encode((root / "engine.wasm").read_bytes()).decode()
Path("work/engine-fixture.js").write_text('globalThis.OwlBinary="' + engine + '";\n')
fixture = fixture.replace(
    '<script src="options.js"></script>',
    "<script>" + script + "\n" + root.joinpath("options.js").read_text() + "</script>",
)
fixture = re.sub(r'<script src="([a-z]+\.js)">', r'<script src="../web/\1">', fixture)
fixture = fixture.replace('<script src="../web/model.js">',
    '<script src="../work/engine-fixture.js"></script><script src="../web/model.js">')
Path("work/options-check.html").write_text(fixture)
