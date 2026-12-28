![OpenQB Logo](docs/assets/openqb.png)

# OpenQB: Open-Source Molecular Workbench

OpenQB is a molecular builder, viewer and job manager for OpenQC and other engines. It is an independent, **MIT-licensed**, cross-platform desktop application written in **Rust** (`egui` + `egui_dock` + `wgpu`). Artwork details and licenses are listed in [docs/ASSETS.md](docs/ASSETS.md).

> **Strict Scope Boundary:** OpenQB is a molecular workbench and graphical frontend for user-installed external engines (`openqc`, `g16`, `g09`, `orca`, etc. - external programs you already have; not included). It intentionally **never** implements quantum chemistry computational kernels (HF, DFT, MP2, CCSD, SCF, integrals).
>
> **Trademark & Independence Notice:** Gaussian and GaussView are trademarks of Gaussian, Inc. ORCA and other product names are trademarks of their owners. This project is independent and is not affiliated with, endorsed by or sponsored by any of them. It contains no proprietary software and does not require it.

---

## System Requirements

- **CPU:** 64-bit x86_64 or ARM64 processor.
- **GPU (Optional for compute; display adapter or Vulkan software renderer for 3D UI):** `wgpu` supports hardware Vulkan/DX12/Metal GPUs as well as Linux `llvmpipe` software rendering.
- **OS:** Windows 10/11 (`x86_64`) and Linux (`x86_64`; X11 or Wayland). macOS is paused until `v1.0.0`. See [docs/PLATFORMS.md](docs/PLATFORMS.md).

---

## Supported Platforms

| Platform | Status | Release Binaries | CI Coverage |
| --- | --- | --- | --- |
| Windows `x86_64` | Supported | Yes (`openqb-<tag>-windows-x86_64.zip`) | Full `clippy`, workspace tests, check scripts, OpenQC E2E probe, and release build (`windows-latest`) |
| Linux `x86_64` | Supported | Yes (`openqb-<tag>-linux-x86_64.tar.gz`, `openqb-<tag>-linux-x86_64.deb`) | Full `clippy`, workspace tests, check scripts, OpenQC E2E probe, release build, and `cargo-deny` (`ubuntu-latest`) |
| macOS (`arm64` / `x86_64`) | Paused until `v1.0.0` (source build best-effort) | No | None (paused; `cfg(target_os = "macos")` code & `Info.plist` kept) |

See [docs/PLATFORMS.md](docs/PLATFORMS.md) for archived macOS workflow snippets to re-enable macOS builds in `v1.0.0`.

---

## Install & Run

### From Release Archives

Download the pre-release archive (`.zip`, `.tar.gz`, or `.deb`) for your platform, verify `SHA256SUMS.txt`, and run `openqb`:

```bash
# Check binary version
./openqb --version

# Launch OpenQB or open a structure, results.json, or output file directly
./openqb
./openqb examples/water_openqc_freq.results.json
```

### Build from Source

```bash
# Run full workspace tests (set OPENQC_BIN to include live openqc integration tests)
cargo test --workspace --locked

# Build and test OpenQB in release mode
cargo build --release --locked --bin openqb
./target/release/openqb --version
```

---

## Features Implemented (v<!-- version -->0.1.12<!-- /version -->)

- **OpenQC `results.json` (`schema_version = 1`) Primary Integration (`gaussian-output-parser::results_json`):** Loads OpenQC `<job>.results.json` directly as the primary structured result source (keeping `.log`/`.out` parsing strictly as fallback for other engines), with explicit schema version validation and clear diagnostics.
- **Live `event.progress` Supervision & States (`job-manager`):** Handles OpenQC `event.progress`, `event.stage`, `event.counters`, and `event.job_finished` JSON-RPC notifications; renders determinate progress bars when `fraction` is reported, animated bars with live stage messages otherwise, `stage x of y`, `index/total`, elapsed wall time & ETA, explicit `Cancelling` / `Cancelled` transitions, and `Idle` only when no job is queued/running/cancelling.
- **Results, Optimization, Scan & IRC Windows (`app-shell`, `spectra-viewer`, `vibration-viewer`, `molecular-orbitals`):**
  - Harmonic/VPT2 anharmonic IR and Raman spectra (line broadening, frequency scaling, mode animation, SVG export, and thermochemistry summary).
  - Geometry Optimization trajectory with separate Energy and Max/RMS Force plots plus interactive geometry slider & playback animation.
  - Relaxed PES Scan & IRC reaction path tables and Coordinate-vs-Energy plots where selecting any point jumps the 3D viewport to that point's geometry.
  - GIAO / common-gauge NMR shielding tables & spectra, Mulliken/ESP/NBO population charges with 3D coloring, and MO energy diagrams directly from `results.json` or `.fchk`.
  - Hover `(X, Y)` value tooltips on every plot, OS clipboard copy/paste in editors & logs (`eframe` `clipboard` feature), and unlimited file-backed virtualized log viewing (`FileLogIndex`).
- **Hardware Telemetry & User-Supplied Cost Estimation (`app-shell::telemetry_ui`, `external-engine-adapter`):** Displays CPU, memory, disk, GPU, energy, and cost basis from `<job>.telemetry.json` (labeling estimated metrics as `estimated`) and provides a **Cost (prices.toml)...** button invoking `openqc cost-estimate` with a user-selected pricing file (never bundled prices).
- **Dynamic OpenQC Setup Probes, Guards & Settings (`calc_setup_ui`, `prefs_ui`):** Queries `openqc basis-info` for the built-in basis list and per-basis summary, gates empirical dispersion checkboxes via `openqc dispersion-info` (passing `OPENQC_DFTD3_LIB` from Preferences), enforces OpenQC SCRF solvation guards (`CPCM`/`IEFPCM`/`COSMO`/`SMD` only, 14-solvent SMD list, gradient/NMR/excited-state/post-SCF guards), surfaces Memory/Threads controls, and warns when `openqc` is `< 0.2.4` or lacks `event.progress`.
- **3D Molecular Renderer, Volumetric Surfaces & Geometry Editors (`molecular-renderer`, `molecule-builder`, `molecule-editor`, `volumetric-data`, `image-export`):** GPU-instanced raycasted sphere/cylinder impostors, `.cub`/`.fchk` orbital & ESP evaluators, Marching Cubes isosurfaces, SMARTS/symmetry/Z-matrix/Redundant editors, Kubernetes/Slurm batch dispatch, and offscreen PNG/GIF/SVG/MP4 export.

---

## Feature & Validation Status

| Capability | Tested Scope | Status |
| --- | --- | --- |
| `results.json` (`schema_version = 1`), Opt/Scan/IRC/Freq/Charges/Orbitals/Telemetry | `examples/*_openqc_*.results.json` & `.telemetry.json` (`openqc_windows_headless`) | Implemented & tested |
| Live `openqc --rpc` (`event.progress`, `results.json`, `telemetry.json`, `cost-estimate`) | Real `openqc` binary when `OPENQC_BIN` is set (`openqc_phase6_e2e`) | Implemented & tested |
| Progress Reducer (`Idle`, determinate/indeterminate, `Cancelling`, `Cancelled`) | `job-manager` unit tests & `openqc_windows_headless` | Implemented & tested |
| 3D Renderer, Volumetric `.cub`/`.fchk`, External `.log`/`.out` Fallback & Editors | Generated `examples/` fixtures (`cargo test --workspace --locked`) | Implemented & tested |
| OpenQC Setup Probes & Guards (`basis-info`, `dispersion-info`, SCRF, `< 0.2.4` warning) | `external-engine-adapter` unit tests & `openqc_phase6_e2e` | Implemented & tested |

---

## Documentation Index

- [docs/USER_GUIDE.md](docs/USER_GUIDE.md): Running OpenQC jobs, reading result windows, and estimating job cost.
- [docs/PLATFORMS.md](docs/PLATFORMS.md): Supported platforms and paused macOS workflow reference.
- [docs/ENVIRONMENT_VARIABLES.md](docs/ENVIRONMENT_VARIABLES.md): Environment variables and CLI flags.
- [docs/OPENQC_INTEGRATION_AUDIT.md](docs/OPENQC_INTEGRATION_AUDIT.md): Root-cause audit of prior OpenQC window gaps.
- [CHANGELOG.md](CHANGELOG.md): Release history.
- [KNOWN_LIMITATIONS.md](KNOWN_LIMITATIONS.md): Scope boundaries, containment rules, and platform notes.

---

## License

Licensed under [LICENSE](LICENSE). See [NOTICE](NOTICE) and [THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES).
