"""Embed one fallback sheet and the local WebGL assets, with zero network requests."""

import base64
import os
import re
from pathlib import Path

root = Path("web")
html = (root / "index.html").read_text(encoding="utf-8")
portrait = base64.b64encode((root / "assets/perch.png").read_bytes()).decode()
html = html.replace('src="assets/perch.png"', 'src="data:image/png;base64,' + portrait + '"')
fallback = (
    "data:image/png;base64," + base64.b64encode((root / "assets/192.png").read_bytes()).decode()
)
acting = "data:image/png;base64," + base64.b64encode((root / "assets/acting.png").read_bytes()).decode()
wasm = base64.b64encode((root / "engine.wasm").read_bytes()).decode()
html = html.replace(
    '<link rel="stylesheet" href="studio.css">',
    "<style>" + (root / "studio.css").read_text(encoding="utf-8") + "</style>",
)
html = html.replace(
    '<script src="model.js">',
    '<script>globalThis.OwlAtlas="' + fallback + '";globalThis.OwlActing="' + acting
    + '";globalThis.OwlBinary="' + wasm + '";</script>\n<script src="model.js">',
)
notices = "\n".join((root / file).read_text(encoding="utf-8") for file in ("LICENSE", "MODEL-LICENSE.md"))
html = html.replace("</head>", "<!--\n" + notices + "-->\n</head>", 1)


def inline(match):
    return "<script>" + (root / match[1]).read_text(encoding="utf-8") + "</script>"


html = re.sub(r'<script src="([^"]+)"></script>', inline, html)
dist = Path(os.environ.get("SOVUSHKA_DIST") or "dist")
dist.mkdir(exist_ok=True, parents=True)
(dist / "Sovushka.html").write_bytes(html.encode("utf-8"))

# Same offline player, opened directly on the editable cursor test surface.
(dist / "Sovushka-liquid.html").write_bytes(
    html.replace('<html lang="en">', '<html lang="en" data-initial="liquid">', 1).encode("utf-8")
)
