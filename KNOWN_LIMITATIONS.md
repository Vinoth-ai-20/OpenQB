# Known Limitations & Scope Boundaries

## 1. Deliberate Architectural Boundaries (Out of Scope)

This application is an **open-source (MIT) molecular workbench and external engine frontend**. By design, it **never** implements:

- Quantum chemistry computational engines (Hartree-Fock, DFT, MP2, CCSD, SCF cycles, 2-electron integral engines, or CUDA quantum chemistry kernels).
- Proprietary Gaussian binary checkpoint (`.chk`) reverse-engineered readers. Opening a `.chk` invokes a user-configured external `formchk` binary to produce `.fchk`; standalone `.fchk` and `.cub` files work directly without Gaussian installed.
- Proprietary GaussView icons, artwork, fragment libraries, or decompiled native code.

## 2. Engine Integration & Containment Rules

- **Primary Results Source vs. Log Fallback:** For OpenQC calculations, `<job>.results.json` (`schema_version = 1` or QCSchema-aligned `schema_version = 2`) and `<job>.telemetry.json` are the primary data sources across Optimization, Scan, IRC, Vibrations/IR/Raman, NMR tensors/shifts, Population Charges, Orbitals, Symmetry labels, and Hardware Telemetry views. Unknown future `schema_version` numbers produce a friendly error naming supported versions (`1, 2`). Streaming text `.log`/`.out` parsing is retained solely as a fallback for external engines (`g16`, `g09`, `orca`) and adds no proprietary parser code.
- **Pure-Rust 3D Cube / Orbital / ESP Evaluator (`molecular-orbitals::cube_gen`):** Any `.fchk` or `.molden` file with GTO basis shells and MO coefficients natively generates 3D **Molecular Orbitals**, **Electron Density**, **Spin Density**, and **Analytical Electrostatic Potential (`ESP`)** `.cub` grids on Rayon worker threads without needing external `cubegen` or Gaussian. OpenQC `.cub`/`.cube` and `.molden` artifacts next to `.results.json` auto-load into Surfaces / MO Editor. Standalone `results.json` without `.fchk`, `.ochk`, `.molden`, or `.cub` displays MO energy diagrams, irreps, and gaps, while 3D volumetric isosurfaces require a checkpoint, Molden, or cube file.
- **OpenQC Capability & Solvation Guards:** When targeting OpenQC in Calculation Setup:
  - OpenQB probes `openqc --capabilities` (falling back to `openqc capabilities --json`) at startup and whenever OpenQC paths change; older OpenQC binaries without capabilities JSON display an `"older OpenQC: limited options"` banner using static defaults, and `< 0.2.4` or builds without `event.progress` show a version warning banner.
  - Basis sets are filtered per active molecule element coverage, disabling sets that miss any element in the structure with a tooltip explanation; custom/free-text functionals including `libxc:<id>` are validated live against OpenQC's `libxc` and built-in functional capabilities.
  - Optional libraries (`s-dftd3`, `libxc`, `s-dftd4`) are queried and displayed with install hints in **Preferences -> External Engines**; `D3` / `D4` and `Density Fitting` controls enable only when advertised by capabilities and the required library is present.
  - `SCRF` solvation supports capability-listed models (`CPCM`, `IEFPCM`, `COSMO`, and experimental `SMD`; `Onsager` disabled); `SMD` accepts OpenQC's descriptor solvents on single-point energies only; and `SCRF` is guarded off with `NMR`, `MP2`, `CCSD`/`CCSD(T)`, `CIS`, `TD-DFT`, mechanics, and semi-empirical methods.
  - `DFT NMR` stays disabled unless advertised by OpenQC capabilities (currently `HF` NMR, with `GIAO` gated by capabilities and full `3x3` shielding tensors / OpenQC TMS reference support when present in `results.json`). Experimental OpenQC features carry an explicit `EXPERIMENTAL` / `[EXP]` badge.
- **User-Supplied Cost Tables Only:** Cost estimates (`openqc cost-estimate`) require the user to choose a local `prices.toml` file; OpenQB never bundles default cloud or cluster pricing tables. Modeled CPU power and cost estimates are labeled `estimated`.

## 3. Platform & Export Notes

- **UI Framework Decision:** Following the Phase 2.1 UI prototype gate (`gpui` lacked built-in Windows/cross-platform `wgpu` surface embedding), the desktop shell is implemented on `eframe` + `egui` + `egui_dock` + `egui_wgpu` + `egui_plot` over `wgpu 30`.
- **Hardware Power & Clock Telemetry (`job-manager::telemetry`, `<job>.telemetry.json`):** OpenQC reports `<job>.telemetry.json`; external engine runs report real OS/GPU metrics (`nvidia-smi`, Linux RAPL, OS memory/CPU topology) where exposed by the OS and report `N/A` when unexposed.
- **Cross-Platform Verification:** Tested locally on Windows (`x86_64`) including headless `wgpu` rendering, headless fixture window tests across Opt/Scan/IRC/Freq/Charges/Telemetry, and real `openqc` (`OPENQC_BIN`) E2E integration tests. CI and release builds cover Windows (`x86_64` `.zip`) and Linux (`x86_64` `llvmpipe` / X11 / Wayland `.tar.gz` and `.deb`) via [ci.yml](.github/workflows/ci.yml) and [release.yml](.github/workflows/release.yml). macOS builds and `.dmg` packaging are paused until `v1.0.0` (see [docs/PLATFORMS.md](docs/PLATFORMS.md); `cfg(target_os = "macos")` code and `packaging/macos/Info.plist` remain in the repository).
- **Linux Wayland Multi-Window Positioning:** Wayland restricts programmatic OS window placement; `preferences::detect_wayland_session()` automatically switches Linux Wayland sessions to `unified_single_window` (`egui_dock` unified workspace), also toggleable anytime in **Preferences -> Theme & Zed UI**.
- **Raster, Animated GIF & Video Export (`image-export`):** High-DPI (`2560x1440` / `3840x2160`) offscreen `wgpu` PNG export, publication SVG export (MO diagrams & spectra), pure-Rust multi-frame Animated GIF89a, and PNG sequence export work natively; optional `.mp4` encoding invokes `ffmpeg` when present on `PATH`.
