# Changelog

## [0.1.13] - 2026-12-28

### Changed

- Update user guide, known limitations, and license inventory for release (Part D2-D3)

## [0.1.12] - 2026-12-28

### Added

- Add OpenQC 0.2.44 fixtures (Opt+Freq, Benzene SP, D3(BJ), CPCM Solvent, NMR) and expand headless/E2E tests (Part D1)

## [0.1.11] - 2026-12-28

### Added

- Add schema_version 2 QCSchema loader, NMR tensors/TMS/CSV/PNG export, Molden orbital/isosurface loading, and symmetry labels (Part C)

## [0.1.10] - 2026-12-28

### Added

- Add capability-driven OpenQC Job Setup UI, element basis filtering, and Settings library status (Part B)

## [0.1.9] - 2026-12-28

### Added

- Add multi-size icons, Windows .ico embedding, viewport/About/README logo, and Linux hicolor icon packaging (Part A)

## [0.1.8] - 2026-12-26

### Changed

- Update README, user guide, and known limitations (Part D)

## [0.1.7] - 2026-12-26

### Added

- Add OpenQC fixtures, headless window tests, E2E probes, and CI checks (Part C)

## [0.1.6] - 2026-12-26

### Added

- Add OpenQC job-setup probes/guards and OPENQC_DFTD3_LIB settings UI (B5-B6)

## [0.1.5] - 2026-12-26

### Added

- Feed result windows from results.json and add telemetry & cost-estimate panel (B3-B4)

## [0.1.4] - 2026-12-26

### Added

- Add event.progress reducer/UI and typed schema_version=1 results.json loader (B1-B2)

## [0.1.3] - 2026-12-26

### Added

- Add OpenQC integration audit report (PART A)

## [0.1.2] - 2026-12-26

### Added

- Add version, markdown, and doc verification scripts and normalize docs

## [0.1.1] - 2026-12-24

### Changed

- Pause macOS in CI and release workflows (`windows-latest` and `ubuntu-latest` only; remove macOS artifacts, DMG, and `Info.plist` packaging steps while retaining files) until `v1.0.0`; add `docs/PLATFORMS.md` and update platform tables in `README.md`.

## 0.1.0 - initial public release

- Initial public pre-release of OpenQB (`openqb` desktop molecular builder, viewer, and job manager).
- 3D `wgpu` molecular renderer (Ball & Stick, CPK, Tube, Wireframe, ONIOM Mixed), volumetric `.cub` / `.fchk` orbital & ESP evaluator, spectra & vibration viewers, geometry & Z-matrix/PBC editors, and external engine integration (`openqc`, `g16`, `g09`, `orca`) with local, Slurm, and Kubernetes execution.
- File-backed virtualized log viewer, OS clipboard copy/cut/paste, `egui_plot` `(X, Y, units)` hover tooltips, bond-order round-trip, and `OPENQB EXECUTION TELEMETRY & BENCHMARK REPORT`.
