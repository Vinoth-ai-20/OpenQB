# OpenQB - OpenQC Integration Audit

This audit documents how OpenQB currently launches and communicates with OpenQC, reproduces empty/partial result windows across real OpenQC `0.2.43` runs, and enumerates the missing items against `D:\Projects\OpenQC\docs\INTEGRATION_OPENQB.md`, `PROGRESS_PROTOCOL.md`, and `RESULTS_SCHEMA.md`.

## A1. Current OpenQB -> OpenQC Launch, RPC, and Results Pipeline

### Launch and Engine Adapter (`crates/external-engine-adapter/src/lib.rs`, `crates/app-shell/src/calc_setup_ui.rs`)

- `OpenQcEngine` renders a Gaussian-compatible `.gjf` deck (`%chk`, `%nproclinda`, `%kjob` stripped) and prepares CLI commands `openqc run <input> --backend <backend> --log <log> --fchk <fchk> --ochk <ochk>`.
- Executable discovery resolves `OPENQC_BIN`, sibling paths to `current_exe()`, `~/.cargo/bin`, `../OpenQC/target/release`, and `PATH`, upgrading `openqc-gui` paths to sibling `openqc` (`openqc.exe` on Windows).
- `submit_calc_setup` in `calc_setup_ui.rs` routes single-frame `LocalWorkstation` jobs for `OpenQcEngine` to `JobManager::submit_openqc_rpc` rather than `openqc run`.

### JSON-RPC Session and Event Handling (`crates/job-manager/src/lib.rs`)

- `submit_openqc_rpc` spawns `openqc --rpc` with piped stdin/stdout/stderr and sends a JSON-RPC 2.0 `job.submit` request (`job_id: "{stem}_{id}"`, `gjf_text`, `work_dir`, `backend`, `emit_fchk: true`).
- `parse_openqc_rpc_line` only handles `event.job_started`, `event.scf_cycle`, `event.opt_step`, `event.job_finished`, and JSON-RPC error objects.
- `event.progress`, `event.counters`, and `event.stage` notifications emitted by OpenQC are discarded (`_ => None`).
- `JobStatus::Cancelling` is set when `job.cancel` is sent, with a 10 s forced termination fallback, but no structured progress/stage state exists (`app-shell/src/lib.rs:2081` only shows `"Job Running"` vs `"OpenQC Ready"`/`"Viewer Mode"`).

### Result Artifact Resolution and Window Data Sources (`crates/app-shell/src/lib.rs`, `spectra_ui.rs`, `mo_editor_ui.rs`, `graph_3d_ui.rs`, `results_views_ui.rs`)

- `take_completed_jobs()` loads `job.output_path` (`<job>.log`) via `open_path(&out_path)` and `job.fchk_path` via `load_fchk_result()`.
- `<job>.results.json` and `<job>.telemetry.json` written by OpenQC alongside `<job>.log` are completely ignored; `open_path()` has no `.results.json` or `.telemetry.json` handler.
- Window data bindings:
  - **IR / Raman / Vibrations (`spectra_ui.rs`)**: reads only `state.active_log.normal_modes`.
  - **SCF / Opt / Scan / IRC (`spectra_ui.rs`)**: `draw_scf_opt` reads only `state.active_log.pes_scan_points` or `state.active_log.scf_energies_ha`; it ignores `optimization_steps` (`max_force`, `rms_force`, per-step energies) and has no IRC view or point geometry selector.
  - **UV-Vis & NMR (`spectra_ui.rs`)**: reads only `state.active_log.excited_states` and `state.active_log.nmr_shieldings`.
  - **MO Editor (`mo_editor_ui.rs`) & Surfaces (`surfaces_ui.rs`)**: read only `state.active_fchk`.
  - **3D Results Graph (`graph_3d_ui.rs`)**: reads only `state.active_log` and `spectra_ui.mixture`.
  - **Log & Output Viewer (`results_views_ui.rs`)**: reads `job.live_lines` when running, then switches to `state.file_viewer_text` (`fs::read_to_string` capped at 8 MB) instead of the unlimited virtualized `FileLogIndex` (`crates/app-shell/src/log_index.rs`) used only inside `jobs_ui.rs`.

## A2. Reproduction on Real OpenQC `0.2.43` Runs and Root Causes

All five scenarios were executed with `D:\Projects\OpenQC\target\release\openqc.exe` (`openqc 0.2.43`, `--backend cpu`):

| Scenario | Input Route Summary | Generated Artifacts | Observed Empty/Broken UI in OpenQB | Root Causes |
| --- | --- | --- | --- | --- |
| Water RHF Freq | `#P RHF/6-31G(d) Freq` | `water_rhf_freq.log`, `.fchk`, `.ochk`, `.results.json`, `.telemetry.json` (`rc=0`) | Opening `.results.json` fails; Orbitals empty without `.fchk`; Telemetry/Cost panel absent; live stage/ETA progress dropped | `open_path` & `take_completed_jobs` never read `.results.json` or `.telemetry.json`; `parse_openqc_rpc_line` drops `event.progress`/`event.stage`/`event.counters`; MO Editor requires `.fchk` even when `.results.json` contains orbital energies/MOs |
| Short Opt | `#P RHF/STO-3G Opt` (`5` steps) | `water_opt.log`, `.fchk`, `.ochk`, `.results.json`, `.telemetry.json` (`rc=0`) | Opt curve shows a single point or constant final energy across steps; Force plot missing; Trajectory slider has only 2 frames (start/end) | OpenQC `.log` emits only 2 coordinate blocks (`Input` & `Final`) and 1 `SCF Done:` line (`scf_energies_ha.len() == 1`); `log.rs` copies the final SCF energy onto every `OptimizationStep`; `draw_scf_opt` never plots `optimization_steps` energies or forces; intermediate `coords_bohr` live only in `results.json` (`payload.steps`) |
| Relaxed Scan | `#P RHF/STO-3G Scan` + `B 1 2 S 3 0.05` (`4` points) | `water_scan.log`, `.fchk`, `.ochk`, `.results.json`, `.telemetry.json` (`rc=0`) | Scan plot completely empty; Scan geometry trajectory missing; `#P ... Scan=Relaxed ModRedundant` fails with unsupported route keyword | OpenQC `.log` uses `"***** Potential Energy Surface Scan (Relaxed) *****"` while `log.rs:593` only matches `"Summary of the potential surface scan:"`; `.log` lacks intermediate Scan coordinates; OpenQB ignores `results.json` `payload.scan.points`; OpenQC rejects route token `ModRedundant` |
| Forward IRC | `#P RHF/STO-3G IRC=(Forward,MaxPoints=4,StepSize=50)` on planar D3h `NH3` TS (`5` points) | `nh3_irc.log`, `.fchk`, `.ochk`, `.results.json`, `.telemetry.json` (`rc=0`) | IRC plot completely empty; no IRC coordinate/geometry selector; equilibrium `H2O` input fails IRC precondition | `log.rs` has zero IRC parsing; `.log` emits `"***** Intrinsic Reaction Coordinate (IRC) Path *****"` with only 2 orientation blocks; `spectra_ui.rs` has no IRC plot or geometry handler; OpenQB ignores `results.json` `payload.irc.points`; OpenQC requires a saddle-point geometry with a negative Hessian mode for IRC |
| B3LYP Freq (D3 off) | `#P B3LYP/6-31G(d) Freq` (`3` modes, no D3 keyword) | `water_b3lyp_freq_d3off.log`, `.fchk`, `.ochk`, `.results.json`, `.telemetry.json` (`rc=0`) | Dispersion controls in Calculation Setup hard-disable `GD3BJ`; `.results.json` & `.telemetry.json` ignored | `calc_setup_ui.rs:947-969` hardcodes disabling `DispersionModel::Gd3Bj` with `"D3(BJ) is not available in OpenQC in this release"` instead of probing `openqc dispersion-info`; `D3(BJ)` actually works when `s-dftd3` is loaded via `OPENQC_DFTD3_LIB`; telemetry (`ESTIMATED` CPU power, energy, `cost_basis`) is not read from `<job>.telemetry.json` |

## A3. Gap Analysis Against the OpenQC Integration Guide

1. **Progress Protocol (`B1`)**: OpenQB ignores `event.progress` (`stage`, `stage_index`, `stage_count`, `index`, `total`, `fraction`, `eta_secs`, `message`), lacks a determinate/indeterminate progress bar + `"Idle"` / `"Cancelling"` / `"Cancelled"` state indicator.
2. **Primary `results.json` (`schema_version = 1`) Loader (`B2`)**: OpenQB has no typed `results.json` parser, schema version validation, or primary loading path (with `.log` retained solely as fallback for external engines).
3. **Result Windows & UX (`B3`)**: Opt step/force curves & geometry slider, Scan/IRC reaction path plots & point geometries, Orbitals/Charges/NMR/Raman/IR/Vibrations from `results.json`, `FileLogIndex` virtualized viewer in Log & Output Viewer, and plot hover/clipboard consistency need to be wired end to end.
4. **Telemetry & Cost Estimation (`B4`)**: Structured `<job>.telemetry.json` loading (`cpu`, `memory`, `disk`, `gpu`, `energy`, `cost_basis` with explicit `estimated` labeling) and user-supplied `prices.toml` invocation of `openqc cost-estimate` are missing.
5. **Job Setup Capabilities & Guards (`B5`)**: Dynamic basis probing (`openqc basis-info` / `capabilities --json`), `openqc dispersion-info` gating for dispersion, SCRF solvation guards matching `ensure_scrf_supported`, and OpenQC version check (`< 0.2.4` / missing `event.progress`) are missing.
6. **Settings UI (`B6`)**: `OPENQC_DFTD3_LIB` path configuration and live `openqc dispersion-info` status output are missing.
7. **Fixtures, Tests & CI (`C1-C3`, `D`)**: Real OpenQC `results.json`/`telemetry.json` fixtures in `examples/`, headless per-window/reducer tests, `OPENQC_BIN` integration tests, CI check script steps, and updated user/platform docs are needed.
