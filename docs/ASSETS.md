# OpenQB Assets & Icon Inventory

## Origin & License

The OpenQB application artwork (`icons/openqb.png` and derived `.ico` / `.png` sizes) was created by and belongs to the OpenQB project contributors. It is distributed under the repository's [MIT License](../LICENSE) unless explicitly stated otherwise.

No proprietary artwork, icons, or fragment graphics from Gaussian or GaussView are included.

> Note: Sibling `openqc-*` and `validation-runner.*` icon files that may exist locally under `icons/` belong to the sibling OpenQC repository and are excluded via `.gitignore`.

## Icon Files

Regenerate derived icons from `icons/openqb.png` using `scripts/make_icons.py` (Python + Pillow):

| File | Format | Dimensions | Role |
| --- | --- | --- | --- |
| `icons/openqb.png` | RGBA PNG (8-bit) | `2048x2048` | Authoritative high-resolution source icon |
| `icons/openqb.ico` | Multi-size ICO | `16`, `24`, `32`, `48`, `64`, `128`, `256` | Embedded into `openqb.exe` via `crates/openqb/build.rs` and `rc.exe` |
| `icons/openqb-32.png` | RGBA PNG | `32x32` | Linux hicolor icon theme (`32x32/apps/openqb.png`) |
| `icons/openqb-64.png` | RGBA PNG | `64x64` | Linux hicolor icon theme (`64x64/apps/openqb.png`) |
| `icons/openqb-128.png` | RGBA PNG | `128x128` | Linux hicolor icon theme (`128x128/apps/openqb.png`) |
| `icons/openqb-256.png` | RGBA PNG | `256x256` | Embedded into `app-shell` via `include_bytes!` for viewport/taskbar & About dialog; Linux `256x256/apps` |
| `icons/openqb-512.png` | RGBA PNG | `512x512` | Linux hicolor icon theme (`512x512/apps/openqb.png`) |
| `docs/assets/openqb.png` | RGBA PNG | `128x128` | Repository `README.md` header logo |

## Future macOS `.icns` Packaging Note (Paused Until `v1.0.0`)

When macOS `.app` / `.dmg` packaging is re-enabled at `v1.0.0`, generate `OpenQB.icns` from `icons/openqb.png` on macOS using `iconutil`:

```bash
mkdir -p OpenQB.iconset
for s in 16 32 128 256 512; do
  sips -z $s $s icons/openqb.png --out "OpenQB.iconset/icon_${s}x${s}.png"
  d=$((s * 2))
  sips -z $d $d icons/openqb.png --out "OpenQB.iconset/icon_${s}x${s}@2x.png"
done
iconutil -c icns OpenQB.iconset -o packaging/macos/OpenQB.icns
```

Also reference `CFBundleIconFile` = `OpenQB` in `packaging/macos/Info.plist` when bundling `Contents/Resources/OpenQB.icns`.
