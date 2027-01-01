WIN_TARGET ?= x86_64-pc-windows-msvc
PYTHON ?= $(if $(filter Windows_NT,$(OS)),python,python3)
TARGET_DIR := $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)

.PHONY: help browser macos windows linux steamos linux-packages verify-linux test-linux test check source windows-installer
help:
	@echo "Use stable Rust, Python 3 and GNU Make. Packages are written to dist/."
	@echo "make macos     Build a universal app and PKG on macOS with Xcode Command Line Tools"
	@echo "               rustup target add aarch64-apple-darwin x86_64-apple-darwin"
	@echo "make windows   Build for Windows 10 and 11 in an x64 Visual Studio developer shell"
	@echo "make windows-installer   Build the Windows ZIP and per-user Setup with NSIS 3"
	@echo "make steamos   Build for SteamOS and Linux x64 (see apps/linux/STEAMOS.md)"
	@echo "make linux-packages  Build local DEB, RPM and Arch packages (see apps/linux/LINUX.md)"
	@echo "make verify-linux  Compare the local Linux packages and validate the desktop launcher"
	@echo "make test-linux  Run the Linux renderer, mouse and settings tests"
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

windows-installer: windows
	$(PYTHON) -B tools/windows/installer.py

linux steamos:
	sh tools/linux/package.sh

linux-packages:
	sh tools/linux/package.sh --packages

verify-linux:
	$(PYTHON) -B tools/linux/verify.py

test-linux:
	cargo test --locked --release -p sovushka-linux
	sh tools/linux/package.sh --test

test:
	cargo test --locked --workspace

check:
	cargo fmt --all --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo clippy --locked -p sovushka-browser --target wasm32-unknown-unknown -- -D warnings

source:
	$(PYTHON) -B tools/source.py

-include tools/local.mk
