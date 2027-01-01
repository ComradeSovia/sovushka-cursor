.PHONY: test-browser browser-film rebuild
test-browser: browser
	node tools/browser/parity.js
	sh tools/check-web.sh
	FROM_ZIP=1 $(PYTHON) -B tools/extension-check.py
	node tools/browser/extension.mjs
	node tools/browser/extension.mjs --atlas

browser-film: browser
	sh tools/reel.sh --encoder
	node tools/browser/film.mjs

rebuild:
	$(PYTHON) -B tools/reproduce.py
