"""Run studio controls on identical inline scripts in a disposable document."""

from pathlib import Path

src = Path("dist/Sovushka.html").read_text()
preview = Path("web/preview.js").read_text()
assert src.count(preview) == 1
test = Path("tools/studio-check.js").read_text()
Path("work/studio-test.html").write_text(src.replace(preview, test + "\n" + preview))
field = Path("tools/field-check.js").read_text()
Path("work/field-test.html").write_text(src.replace(preview, field + "\n" + preview))
