//! Headless per-window tests loading OpenQC `examples/` fixtures, verifying non-empty
//! series across windows, `(X, Y)` hover formatting, and progress state reducer transitions.

use std::path::PathBuf;

use app_shell::WorkbenchState;
use app_shell::calc_setup_ui::draw_calc_setup;
use app_shell::jobs_ui::draw_current_jobs_and_prefs;
use app_shell::mo_editor_ui::draw_mo_editor;
use app_shell::prefs_ui::{PrefsCategory, draw_preferences_panel};
use app_shell::results_views_ui::draw_view_file_panel;
use app_shell::spectra_ui::{
    SpectraSubTab, active_charge_rows, active_irc_rows, active_nmr_shieldings, active_normal_modes,
    active_opt_plot_data, active_scan_rows, active_thermochemistry, draw_results_and_spectra,
    format_plot_hover_text,
};
use app_shell::telemetry_ui::{draw_telemetry_panel, format_telemetry_rows};
use job_manager::{JobProgressInfo, JobRecord, JobStatus, ProgressPhase, reduce_progress_display};
use spectra_viewer::{
    LineShape, export_nmr_csv, export_spectrum_png, ir_spectrum_from_modes, nmr_spectrum,
};
use vibration_viewer::scale_modes;

fn examples_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

#[test]
fn headless_windows_load_openqc_fixtures_and_render_non_empty_series() {
    let dir = examples_dir();

    // 1. Water Freq fixture -> Vibrations, IR spectrum, Thermochemistry, Telemetry, Charges
    let mut st = WorkbenchState::default();
    st.open_path(&dir.join("water_openqc_freq.gjf"));
    st.open_path(&dir.join("water_openqc_freq.results.json"));
    let modes = active_normal_modes(&st);
    assert_eq!(modes.len(), 3);
    let scaled = scale_modes(&modes, 1.0);
    let ir = ir_spectrum_from_modes("Harmonic IR", &scaled, 20.0, LineShape::Lorentzian);
    assert!(!ir.curve.is_empty());
    assert!(active_thermochemistry(&st).is_some());
    let tel = st
        .active_telemetry
        .as_ref()
        .expect("telemetry loaded alongside freq fixture");
    let rows = format_telemetry_rows(tel);
    assert!(rows.iter().any(|(c, _, _)| *c == "CPU"));
    assert!(rows.iter().any(|(c, _, _)| *c == "Cost Basis"));
    if tel.cpu_power_is_estimated() {
        assert!(rows.iter().any(|(_, _, v)| v.contains("estimated")));
    }

    // 2. Water Opt fixture -> Energy curve, Max/RMS Force curves, multi-frame trajectory slider
    st.open_path(&dir.join("water_openqc_opt.results.json"));
    let opt = active_opt_plot_data(&st);
    assert!(opt.opt_energy_pts.len() >= 3);
    assert_eq!(opt.max_force_pts.len(), opt.opt_energy_pts.len());
    assert_eq!(opt.rms_force_pts.len(), opt.opt_energy_pts.len());
    assert_eq!(opt.converged, Some(true));
    assert!(st.active_group().unwrap().frames.len() >= 3);

    // 2b. Release 0.2.44 Opt+Freq, Benzene SP, B3LYP-D3(BJ), and CPCM Solvent fixtures
    st.open_path(&dir.join("water_openqc_opt_freq.gjf"));
    st.open_path(&dir.join("water_openqc_opt_freq.results.json"));
    assert_eq!(active_normal_modes(&st).len(), 3);
    assert!(active_thermochemistry(&st).is_some());
    assert!(!active_opt_plot_data(&st).opt_energy_pts.is_empty());

    st.open_path(&dir.join("benzene_openqc_sp.gjf"));
    st.open_path(&dir.join("benzene_openqc_sp.results.json"));
    assert!(
        st.mo_ui
            .diagram
            .as_ref()
            .is_some_and(|d| d.alpha_orbitals.len() == 36)
    );
    assert!(!active_charge_rows(&st).is_empty());

    st.open_path(&dir.join("water_openqc_b3lyp_d3bj.gjf"));
    st.open_path(&dir.join("water_openqc_b3lyp_d3bj.results.json"));
    assert!(
        st.active_results
            .as_ref()
            .is_some_and(|r| r.total_energy_ha < -75.0)
    );

    st.open_path(&dir.join("water_openqc_solvent_sp.gjf"));
    st.open_path(&dir.join("water_openqc_solvent_sp.results.json"));
    assert!(
        st.active_results
            .as_ref()
            .is_some_and(|r| r.total_energy_ha < -74.96)
    );

    // 3. Water Scan fixture -> Coord vs Energy, Scan geometries, Charges, Orbitals
    st.open_path(&dir.join("water_openqc_scan.gjf"));
    st.open_path(&dir.join("water_openqc_scan.results.json"));
    let scan_rows = active_scan_rows(&st);
    assert_eq!(scan_rows.len(), 4);
    assert_eq!(st.active_group().unwrap().frames.len(), 4);
    assert!(!active_charge_rows(&st).is_empty());
    assert!(
        st.mo_ui
            .diagram
            .as_ref()
            .is_some_and(|d| d.alpha_orbitals.len() == 7)
    );

    // 4. NH3 IRC fixture -> Reaction Coord vs Energy, IRC point geometries, Charges, Orbitals
    st.open_path(&dir.join("nh3_openqc_irc.gjf"));
    st.open_path(&dir.join("nh3_openqc_irc.results.json"));
    let irc_rows = active_irc_rows(&st);
    assert_eq!(irc_rows.len(), 4);
    assert_eq!(st.active_group().unwrap().frames.len(), 4);
    assert!(
        st.mo_ui
            .diagram
            .as_ref()
            .is_some_and(|d| d.alpha_orbitals.len() == 8)
    );

    // 4b. Release 0.2.44 Water NMR fixture -> Shielding tensors, Lorentzian + stick NMR series, CSV + PNG
    st.open_path(&dir.join("water_openqc_nmr.gjf"));
    st.open_path(&dir.join("water_openqc_nmr.results.json"));
    let shieldings = active_nmr_shieldings(&st);
    assert_eq!(shieldings.len(), 3);
    assert!(shieldings[0].tensor_ppm.is_some());
    assert!(shieldings[0].eigenvalues_ppm.is_some());
    let nmr_series = nmr_spectrum("1H NMR", &shieldings, "H", 31.8, 0.5, LineShape::Lorentzian);
    assert_eq!(nmr_series.sticks.len(), 2);
    assert!(!nmr_series.curve.is_empty());
    let csv = export_nmr_csv(&shieldings, "H", 31.8, &[]);
    assert!(csv.contains("Txx") && csv.contains("H"));
    let png = export_spectrum_png(&[&nmr_series], true, 640, 360);
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));

    // 5. Headless egui pass across Results subtabs (incl. NMR), MO Editor, Calc Setup, Prefs, Telemetry, Log Viewer, and Job Manager
    let ctx = egui::Context::default();
    st.prefs_ui.category = PrefsCategory::ExternalEngines;
    let mut full_output = ctx.run_ui(egui::RawInput::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            for sub in [
                SpectraSubTab::IrRaman,
                SpectraSubTab::ScfOpt,
                SpectraSubTab::ScanIrc,
                SpectraSubTab::Nmr,
                SpectraSubTab::Charges,
                SpectraSubTab::Telemetry,
            ] {
                st.spectra_ui.subtab = sub;
                draw_results_and_spectra(ui, &mut st);
            }
            draw_mo_editor(ui, &mut st);
            draw_calc_setup(ui, &mut st);
            draw_preferences_panel(ui, &mut st);
            draw_telemetry_panel(ui, &mut st);
            draw_view_file_panel(ui, &mut st);
            draw_current_jobs_and_prefs(ui, &mut st);
        });
    });
    full_output.textures_delta.clear();

    // 6. Plot hover text formats X and Y values cleanly
    let hover = format_plot_hover_text(
        Some("Harmonic IR"),
        "Wavenumber",
        "cm⁻¹",
        "Intensity",
        "",
        1650.25,
        84.125,
    );
    assert!(hover.contains("Wavenumber: 1650.2500 cm⁻¹"));
    assert!(hover.contains("Intensity: 84.125000"));
}

#[test]
fn progress_reducer_handles_idle_determinate_indeterminate_cancelling_and_cancelled() {
    let idle = reduce_progress_display(&[]);
    assert!(idle.is_idle);
    assert_eq!(idle.phase, ProgressPhase::Idle);

    let mut rec = JobRecord::new_synthetic(
        7,
        "scan",
        JobStatus::Running,
        Some(JobProgressInfo {
            stage: "Scan Step".into(),
            stage_index: 2,
            stage_count: 3,
            index: 5,
            total: Some(20),
            fraction: Some(0.6),
            eta_secs: Some(8.0),
            message: "Optimizing geometry".into(),
        }),
        4.2,
    );

    let det = reduce_progress_display(std::slice::from_ref(&rec));
    assert!(!det.is_idle);
    assert_eq!(det.stage_badge(), "Scan Step (stage 2 of 3)");
    assert_eq!(det.count_badge(), "5/20");
    assert_eq!(det.fraction, Some(0.6));
    assert!(det.elapsed_eta_text().contains("ETA"));

    rec.progress.as_mut().unwrap().fraction = None;
    let indet = reduce_progress_display(std::slice::from_ref(&rec));
    assert!(!indet.is_idle);
    assert_eq!(indet.fraction, None);
    assert_eq!(indet.message, "Optimizing geometry");

    rec.status = JobStatus::Cancelling;
    let cancelling = reduce_progress_display(std::slice::from_ref(&rec));
    assert!(!cancelling.is_idle);
    assert_eq!(cancelling.phase, ProgressPhase::Cancelling);

    rec.status = JobStatus::Cancelled;
    let cancelled = reduce_progress_display(std::slice::from_ref(&rec));
    assert!(cancelled.is_idle);
    assert_eq!(cancelled.phase, ProgressPhase::Cancelled);
}
