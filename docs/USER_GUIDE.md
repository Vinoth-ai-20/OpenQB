# OpenQB User Guide

This guide covers configuring OpenQC, launching calculations with live progress tracking, reading result windows from `<job>.results.json`, and estimating hardware cost with user-supplied pricing tables.

## 1. Configuring OpenQC and `OPENQC_DFTD3_LIB`

1. Open **Preferences -> External Engines** (`Ctrl+D`).
2. Verify or browse to your `openqc` (`openqc.exe` on Windows) binary under **OpenQC-RS (openqc)**, or click **Auto-Detect All**.
3. If using empirical D3 dispersion (`GD3` / `GD3BJ`), set **OPENQC_DFTD3_LIB** to your shared library (`libs-dftd3-1.dll` on Windows, `libs-dftd3.so.1` on Linux) if it is not already on the system search path.
4. Click **Refresh dispersion-info** to inspect the live `openqc dispersion-info` status lines and OpenQC version check (`>= 0.2.4` required for `event.progress`).

## 2. Launching OpenQC Jobs

1. Open **Calculation Setup** (`Ctrl+G`) and select **OpenQC-RS (.gjf)** as the active engine.
2. OpenQB automatically queries the configured `openqc` binary to:
   - Check the OpenQC version (warning cleanly if older than `0.2.4` or missing `event.progress`).
   - Populate the **Basis Set** dropdown from `openqc basis-info` with per-basis element and shell summaries on hover.
   - Gate the **Empirical Dispersion (`s-dftd3`)** checkbox so dispersion is enabled only when `openqc dispersion-info` reports `FOUND`, displaying setup guidance in a tooltip otherwise.
   - Enforce OpenQC's **PBC & Solv** guards (`CPCM`, `IEFPCM`, `COSMO`, and the 14 supported `SMD` solvents; blocking `Onsager`, `SCRF` with `NMR`/`MP2`/`CCSD`/`CIS`/`TD-DFT`, and `SMD` with nuclear-gradient jobs).
3. Configure **Mem** (`%mem=`) and **Threads** (`%nprocshared=`) directly on the Setup card or in **Link 0 & Title**.
4. Click **Run (`F5`)** to start the calculation:
   - The bottom status bar and **Job Manager -> Execution Queue** show stage name, `stage x of y`, `index/total`, elapsed time, ETA, a determinate progress bar when `fraction` is available (or an animated bar with stage message otherwise), and explicit **Cancelling** / **Cancelled** states.
   - **Idle** is shown only when no job is queued, running, or cancelling.

## 3. Reading Result Windows and Logs

OpenQB treats `<job>.results.json` (`schema_version = 1`) as the primary data source for OpenQC results and retains `.log` / `.out` parsing strictly as a fallback for external engines (`g16`, `g09`, `orca`):

- **IR / Raman / Vibrations (`Results & Spectra`):** View normal modes, line-broadened IR/Raman/VPT2 anharmonic spectra, thermochemistry (`ZPE`, `H`, `G`, `S`), SVG export, and click any mode row to highlight/animate displacement vectors in 3D.
- **Optimization / SCF:** Inspect both **Total Energy** and **Max / RMS Force** curves alongside the multi-frame geometry slider and playback controls.
- **Scan / IRC Paths:** View PES Scan or IRC **Coordinate vs Energy** curves and select any point in the table or slider to view that exact geometry in 3D.
- **NMR Shieldings & Population Charges:** Inspect isotropic/anisotropy NMR shifts (`1H`, `13C`, `15N`, `17O`), Mulliken, ESP (`CHELPG`/`MK`), and `NBO`-style NPA charges, and apply 3D partial charge coloring with one click.
- **MO Editor (`Orbitals`):** Inspect orbital energy ladders and HOMO-LUMO gaps directly from `results.json` (or `.fchk` when volumetric 3D MO cube rendering is desired).
- **Interactive Hover & Log Viewer:** Hovering over any plot reports exact `(X, Y)` values with units; **Log & Output Viewer** streams live output while running and uses the virtualized `FileLogIndex` reader for completed or opened logs with full clipboard copy/paste (`eframe` clipboard).

## 4. Telemetry and Cost Estimation

1. Open **Results & Spectra -> Telemetry & Cost** (or **Job Manager -> Telemetry & Cost**).
2. Inspect structured CPU, Memory, Disk, GPU, Energy, and Cost Basis fields loaded from `<job>.telemetry.json`. Any modeled power or billing metrics are explicitly marked `estimated`.
3. Click **Cost (prices.toml)...** and choose your own TOML price table file (OpenQB never bundles pricing tables). OpenQB invokes `openqc cost-estimate <telemetry.json> --prices <your_prices.toml>` and displays the itemized breakdown marked `estimated`.
