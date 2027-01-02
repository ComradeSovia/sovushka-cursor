# Build from source

Use the [source archive](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.11.1/Sovushka-source.zip) or a checkout of the matching tag. Start in the repository root with stable Rust, Python 3, GNU Make, CMake and a native C/C++ toolchain. The model and runtime assets are included.

| Target | Build |
| --- | --- |
| macOS | Install Xcode Command Line Tools. Run `rustup target add x86_64-apple-darwin aarch64-apple-darwin` and `make macos`. |
| Windows | Use an x64 Visual Studio developer shell with the Windows SDK and NSIS 3. Run `make windows-installer`. [Windows details](../apps/windows/BUILD.md) |
| Linux | Install the [build dependencies](../apps/linux/STEAMOS.md#build-from-the-source-tree). Run `make test-linux` and `make steamos` for the archive. See [distribution packaging](../apps/linux/LINUX.md#build-packages-locally) for `make linux-packages` and `make verify-linux`. |
| Browser | Run `rustup target add wasm32-unknown-unknown` and `make browser`. Load the generated `web/` folder as an unpacked extension. |

Packages go into `dist/` unless you set `SOVUSHKA_DIST`. Run `make check` with the WebAssembly target installed, then `make test`. Use `make source` to pack the files explicitly listed in `.gitignore`. For optional model authoring, set `SOVUSHKA_BASE_MODEL` to your local GLB.

## Verify a desktop release

Put all six desktop installers, `Sovushka-update.txt` and `Sovushka-update.sig` from the same release in one directory. Use the source from that tag. These checks do not launch anything.

```sh
python3 -B tools/release/manifest.py dist --check
cargo run --locked -p sovushka-update --example verify_release -- dist
```

## Sign a release

Only the maintainer needs the signing key. Build the macOS helper with `swiftc -O tools/release/sign.swift -o sovushka-sign`. Use the existing login keychain identity matching `packages/update/release.pub`. Never replace that key during a release. Forks need their own key and update location before distributing builds.

With the six final installers in a fresh directory, run the following from the repository root.

```sh
python3 -B tools/release/manifest.py dist
./sovushka-sign sign dist
python3 -B tools/release/manifest.py dist --check
cargo run --locked -p sovushka-update --example verify_release -- dist
```

Publish both update files with the exact installers you verified. Generate the checksums last. Check the public downloads without installing them with `cargo test --locked -p sovushka-update published_artifacts_verify_without_executing_them -- --ignored --nocapture`.
