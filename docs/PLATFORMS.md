# Supported Platforms

macOS support is **paused until `v1.0.0`** because hosted GitHub macOS runners are unavailable. All existing `cfg(target_os = "macos")` code and [packaging/macos/Info.plist](../packaging/macos/Info.plist) remain in the repository.

## Platform Matrix

| Platform | Status | Release Binaries | CI Coverage |
|---|---|---|---|
| Windows `x86_64` | Supported | Yes (`openqb-<tag>-windows-x86_64.zip`) | Full `clippy`, workspace tests, and release build (`windows-latest`) |
| Linux `x86_64` | Supported | Yes (`openqb-<tag>-linux-x86_64.tar.gz`, `openqb-<tag>-linux-x86_64.deb`) | Full `clippy`, workspace tests, release build, and `cargo-deny` (`ubuntu-latest`) |
| macOS (`arm64` / `x86_64`) | Paused until `v1.0.0` (source build best-effort) | No | None (paused) |

## Re-enabling macOS (Archived Workflow Snippets)

<details>
<summary>Archived macOS YAML snippets from <code>.github/workflows/ci.yml</code> and <code>.github/workflows/release.yml</code></summary>

From `.github/workflows/ci.yml`:

```yaml
      matrix:
        os: [ubuntu-latest, windows-latest, macos-latest]
```

From `.github/workflows/release.yml` (`test` job):

```yaml
      matrix:
        os: [ubuntu-latest, windows-latest, macos-latest]
```

From `.github/workflows/release.yml` (`build-binaries` matrix):

```yaml
          - os: macos-latest
            target: aarch64-apple-darwin
            asset_label: macos-aarch64
            bin_name: openqb
          - os: macos-latest
            target: x86_64-apple-darwin
            asset_label: macos-x86_64
            bin_name: openqb
```

From `.github/workflows/release.yml` (`Package Unix tar.gz` & `Package macOS App & DMG` packaging steps):

```yaml
      - name: Package Unix tar.gz
        if: runner.os != 'Windows'
        run: |
          stage="dist/openqb-${{ matrix.asset_label }}"
          mkdir -p "$stage"
          cp "target/${{ matrix.target }}/release/${{ matrix.bin_name }}" "$stage/"
          cp README.md LICENSE NOTICE THIRD_PARTY_LICENSES "$stage/"
          if [ "${{ runner.os }}" = "Linux" ]; then
            cp packaging/linux/openqb.desktop "$stage/"
          else
            cp packaging/macos/Info.plist "$stage/"
          fi
          tar -czf "dist/openqb-${{ github.ref_name }}-${{ matrix.asset_label }}.tar.gz" -C dist "openqb-${{ matrix.asset_label }}"
```

```yaml
      - name: Package macOS App & DMG
        if: runner.os == 'macOS'
        run: |
          app_stage="dist/dmg_stage/OpenQB.app"
          mkdir -p "$app_stage/Contents/MacOS" "$app_stage/Contents/Resources"
          cp "target/${{ matrix.target }}/release/openqb" "$app_stage/Contents/MacOS/openqb"
          chmod +x "$app_stage/Contents/MacOS/openqb"
          cp packaging/macos/Info.plist "$app_stage/Contents/Info.plist"
          ln -s /Applications dist/dmg_stage/Applications
          hdiutil create -volname "OpenQB" -srcfolder dist/dmg_stage -ov -format UDZO "dist/openqb-${{ github.ref_name }}-${{ matrix.asset_label }}.dmg"
```

```yaml
      - uses: actions/upload-artifact@v4
        with:
          name: release-${{ matrix.asset_label }}
          path: |
            dist/*.zip
            dist/*.tar.gz
            dist/*.deb
            dist/*.dmg
```

From `.github/workflows/release.yml` (`publish-release` checksums and release note):

```yaml
          files=(*.zip *.tar.gz *.deb *.dmg)
```

```markdown
> **Unsigned Binaries:** These release binaries are unsigned (Windows SmartScreen and macOS Gatekeeper may warn on first launch).
```

</details>
