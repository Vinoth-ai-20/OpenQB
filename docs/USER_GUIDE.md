# OpenQB User Guide

This guide covers configuring OpenQC, launching capability-driven calculations with live progress tracking, reading result windows from `<job>.results.json` (`schema_version` 1 and 2), inspecting NMR tensors and Molden/Cube orbitals, and estimating hardware cost with user-supplied pricing tables.

## 1. Configuring OpenQC, Capabilities & Optional Libraries

1. Open **Preferences -> External Engines** (`Ctrl+D`).
   - **Window Layout (Visual Description):** Left navigation column lists Preferences categories; the right card shows one row per executable (`OpenQC-RS (openqc)`, `OPENQC_DFTD3_LIB`, Gaussian, `formchk`, `cubegen`, ORCA) with a green `Ready` or amber `Unset`/`Missing` status pill and a `Browse...` button. Below the path rows, the **OpenQC Runtime, Capabilities & Optional Libraries** section displays the detected OpenQC version, supported results schema versions (`v1` or `v1, v2`), capability source (`--capabilities` or `capabilities --json`), a 4-column **Optional Libraries Status** table for `s-dftd3`, `libxc`, and `s-dftd4` with actionable install hints, and raw `openqc dispersion-info` diagnostic lines.
2. Verify or browse to your `openqc` (`openqc.exe` on Windows) binary under **OpenQC-RS (openqc)**, or click **Auto-Detect All**. Changing the OpenQC or `OPENQC_DFTD3_LIB` path automatically re-probes capabilities.
3. If using empirical dispersion (`GD3` / `GD3BJ`), set **OPENQC_DFTD3_LIB** to your shared library (`libs-dftd3-1.dll` on Windows, `libs-dftd3.so.1` on Linux) if it is not already on the system path, and click **Refresh Capabilities**.

## 2. Launching Capability-Driven OpenQC Jobs

1. Open **Calculation Setup** (`Ctrl+G`) and select **OpenQC-RS (.gjf)** as the active engine.
   - **Window Layout (Visual Description):** Top toolbar holds engine pills (`Gaussian`, `ORCA`, `OpenQC-RS`), readiness indicator, `Auto-Detect`, and the right-aligned `Run` (`F5`) pill. Below any warning banners (`older OpenQC: limited options` if `--capabilities`/`capabilities --json` is absent, or version `< 0.2.4` notices), the left pane shows Job Stem, target selector (`Local` / `K8s` / `Slurm`), Work Dir, Resources (`Mem` and `Threads`), and sub-tabs (`Job Type`, `Method`, `Link 0 & Title`, `General & Guess`, `NBO & Pop`, `PBC & Solv`, `Schemes`), while the right pane streams the live `.gjf` input preview.
2. OpenQB populates controls dynamically from `openqc --capabilities` (or `capabilities --json`):
   - **Methods & Functionals (`Method` tab):** Experimental items carry an `[EXP]` badge; unsupported items are disabled with their reason in the hover tooltip. Free-text DFT / `libxc:<name>` functional entry validates live (`OK (built-in)`, `libxc OK`, `EXPERIMENTAL`, or `Unsupported`).
   - **Element-Aware Basis Set Filtering (`Method` tab):** Basis sets that do not cover every element in the active molecule (for example `6-31G(d)` on a complex containing `Pd`, `Z=46`) are automatically disabled in both the dropdown and quick pills with the exact missing-element reason on hover.
   - **Dispersion & Density Fitting (`Method` tab):** `D3(0)`, `D3(BJ)`, and `D4` pills appear dynamically from capabilities (`D4` when listed) and disable when `s-dftd3` / `s-dftd4` is absent; Density Fitting (`Off`, `DensityFit`, `RI-J`, `RI-JK`) appears when advertised.
   - **Symmetry (`General & Guess` tab):** `NoSymm (Disable Symmetry)` reflects symmetry support from capabilities.
   - **Solvation (`PBC & Solv` tab):** Built from capabilities (`CPCM`, `IEFPCM`, `COSMO`, and experimental `SMD`) with live SCRF guard validation.
   - **NMR (`Job Type` tab):** Exposes **Use GIAO (London Orbitals)** when listed by capabilities and disables DFT NMR when unsupported.
3. Click **Run (`F5`)** to start the job:
   - The bottom status bar and **Job Manager -> Execution Queue** show stage name, `stage x of y`, `index/total`, elapsed time, ETA, a determinate bar when `fraction` is set or an animated bar with `message` otherwise, and explicit **Cancelling** / **Cancelled** states (**Idle** only when no job is running or cancelling).

## 3. Reading Result Windows, NMR, Orbitals, Symmetry & Logs

OpenQB loads `<job>.results.json` (`schema_version = 1` or QCSchema-aligned `schema_version = 2`) primarily and uses `.log` / `.out` parsing strictly as a fallback for external engines:

- **IR / Raman / Vibrations (`Results & Spectra`):** Displays `Point Group` badge when available, vibrational symmetry `Sym` column, scaled frequencies, line-broadened IR/Raman/VPT2 anharmonic spectra, thermochemistry (`ZPE`, `H`, `G`, `S`), SVG export, and click-to-animate 3D displacement vectors.
- **Optimization / SCF & Scan / IRC Paths:** Plots Total Energy alongside Max/RMS Force vs step, plus Scan/IRC Coordinate vs Energy with a geometry slider and clickable point table that updates the 3D molecule frame immediately.
- **NMR Window (`NMR` tab):**
  - **Window Layout (Visual Description):** Top controls show Point Group, `Method: GIAO` badge, active nucleus pills (`1H`, `13C`, `15N`, `17O`, `19F`, `31P`), user-editable `Ref ppm` input, a one-click **Use OpenQC TMS** button whenever OpenQC provides a reference value, FWHM slider, **Sticks** toggle, `Lorentz`/`Gauss` shape selector, and **Export CSV...**, **Export PNG...**, and **Export SVG...** buttons. Left column lists every atom with chemical shift (`delta = ref - sigma`), isotropic shielding, anisotropy, and clicking any row reveals its eigenvalues (`[e1, e2, e3]`), diamagnetic/paramagnetic breakdown, and full `3x3` shielding tensor (`tensor_ppm`). Right column renders the interactive stick + broadened spectrum with `(Shift, Intensity)` hover values.
- **Orbitals, Molden/Cube Files & Symmetry (`MO Editor` & `Surfaces`):**
  - Opening `.results.json` automatically discovers sibling `.molden` and `.cub`/`.cube` files (or explicit artifact paths inside the JSON) and attaches molecular **Point Group** (`PG: ...` in status bar and MO header) plus per-orbital **Irrep** labels in the MO table.
  - Opening `.fchk` or `.molden` enables direct 3D GTO evaluation inside **MO Editor -> Render 3D MO #N**, pushing dual-lobe Marching Cubes isosurfaces into the **Surfaces & Contours** panel (`Solid`, `Transparent`, `Wireframe`, mapped ESP, and 2D contour slices).
- **About Dialog & Application Icon:** Open **Help -> About OpenQB...** to inspect the embedded 256x256 application logo, build version, and MIT / attribution notices.
- **Log & Output Viewer:** Streams live job lines while running and switches to the virtualized `FileLogIndex` reader for completed or opened logs with `eframe` clipboard copy/paste.

## 4. Telemetry and Cost Estimation

1. Open **Results & Spectra -> Telemetry & Cost** (or **Job Manager -> Telemetry & Cost**).
2. Inspect structured CPU, Memory, Disk, GPU, Energy, and Cost Basis fields loaded from `<job>.telemetry.json`. Modeled power or billing metrics are labeled `estimated`.
3. Click **Cost (prices.toml)...** and pick your own TOML pricing file (OpenQB never bundles pricing tables). OpenQB invokes `openqc cost-estimate <telemetry.json> --prices <your_prices.toml>` and labels all computed costs `estimated`.
