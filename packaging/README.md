# Packaging Notes

- **Windows (`x86_64-pc-windows-msvc`):** Build with `cargo build --release --bin openqb` to emit `target/release/openqb.exe` (embeds `icons/openqb.ico` via `crates/openqb/build.rs` and `rc.exe`).
- **Linux (`x86_64-unknown-linux-gnu`):** Build `target/release/openqb` and install alongside `packaging/linux/openqb.desktop` (`Icon=openqb`) and `icons/openqb-{32,64,128,256,512}.png` under `share/icons/hicolor/<size>x<size>/apps/openqb.png`.
- **macOS (`aarch64-apple-darwin` / `x86_64-apple-darwin` - Paused until `v1.0.0`):** Automated CI/release DMG builds are paused until `v1.0.0` (see [docs/PLATFORMS.md](../docs/PLATFORMS.md)); [packaging/macos/Info.plist](macos/Info.plist) and `.icns` generation instructions in [docs/ASSETS.md](../docs/ASSETS.md) are retained in the repository for future `OpenQB.app` packaging.
