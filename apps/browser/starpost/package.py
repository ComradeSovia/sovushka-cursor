"""Pack one self-contained local scene with no dependencies on a server."""

from pathlib import Path
import base64
import html
import json
import re

base = Path("apps/browser/starpost")
art = Path("art/runtime")
app = Path("apps/browser")
out = Path("dist")
out.mkdir(exist_ok=True)
copy = json.loads((base/"en.json").read_text())
sheets = Path("work/post/story.js").read_text()
encoded = base64.b64encode((art/"assets/192.png").read_bytes()).decode()
data = f'globalThis.OwlAtlas="data:image/png;base64,{encoded}";\n'+sheets
data += "globalThis.StarText="+json.dumps(copy,ensure_ascii=True)+";"
scripts = []
for folder, names in [
    (art, ["mesh"]),
    (app / "studio", ["kinematics", "pursuit", "animation"]),
    (app / "renderer", ["sparks", "renderer"]),
    (base, ["player", "village", "scene"]),
]:
    for name in names:
        src = (folder/(name+".js")).read_text()
        assert "</script>" not in src
        scripts.append("<script>"+src+"</script>")

entries = {k: html.escape(v) for k,v in copy.items()}
entries.update(css=(base/"scene.css").read_text(), valley=(base/"valley.svg").read_text(),
               scripts="\n".join(scripts),data=data)
body = re.sub(r"@([a-zA-Z]+)@", lambda m: entries[m[1]], (base/"index.html").read_text())
assert "script src=" not in body
path = out/"Sovushka-StarPost.html"
notices = "\n".join(Path(file).read_text(encoding="utf-8") for file in ("LICENSE", "art/LICENSE.md"))
body = body.replace("</head>", "<!--\n" + notices + "-->\n</head>", 1)
path.write_text(body)
print("Packed", path, len(body))
