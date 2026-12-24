# Packaging Notes

- **Windows (`x86_64-pc-windows-msvc`):** Build with `cargo build --release --bin openqb` to emit `target/release/openqb.exe` (bundle with Inno Setup / WiX or distribute portable zip).
- **Linux (`x86_64-unknown-linux-gnu`):** Build `target/release/openqb` and install alongside `packaging/linux/openqb.desktop`.
- **macOS (`aarch64-apple-darwin` / `x86_64-apple-darwin` — Paused until `v1.0.0`):** Automated CI/release DMG builds are paused until `v1.0.0` (see [docs/PLATFORMS.md](../docs/PLATFORMS.md)); [packaging/macos/Info.plist](macos/Info.plist) is retained in the repository for future `OpenQB.app` packaging.
