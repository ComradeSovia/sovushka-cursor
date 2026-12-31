WIN_TARGET ?= x86_64-pc-windows-msvc
PYTHON ?= $(if $(filter Windows_NT,$(OS)),python,python3)
TARGET_DIR := $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)

.PHONY: help browser macos windows test check source
help:
	@echo "Use stable Rust, Python 3 and GNU Make. Packages are written to dist/."
	@echo "make macos     Build on macOS with Xcode Command Line Tools"
	@echo "make windows   Build in an x64 Visual Studio developer shell with the Windows SDK"
	@echo "make browser   Build the extension and offline HTML previews"
	@echo "make check     Check formatting and run Clippy"
	@echo "make test      Run the Rust workspace tests"
	@echo "make source    Pack the files listed in .gitignore"
	@echo "For browser and check, run rustup target add wasm32-unknown-unknown"

browser:
	$(PYTHON) -B tools/browser/build.py

macos:
	sh tools/macos/package.sh

windows:
	cargo build --locked --release -p sovushka-windows --target "$(WIN_TARGET)"
	$(PYTHON) -B tools/windows/package.py "$(TARGET_DIR)/$(WIN_TARGET)/release/sovushka-windows.exe"

test:
	cargo test --locked --workspace

check:
	cargo fmt --all --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo clippy --locked -p sovushka-browser --target wasm32-unknown-unknown -- -D warnings

source:
	$(PYTHON) -B tools/source.py

-include tools/local.mk
