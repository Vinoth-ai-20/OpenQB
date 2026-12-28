//! Comprehensive Results & Spectra UI fed primarily by OpenQC `<job>.results.json`
//! (with `.log`/`.out` fallback for other engines): IR & Raman spectra, Vibrations,
//! Optimization Energy/Forces & Geometry Trajectory, Scan & IRC Reaction Paths,
//! TD-DFT/CIS UV-Vis, NMR Shieldings, Population Charges, Boltzmann Mixture,
//! Isotopologue Hessian, 3D PES/Waterfall Graph, and Telemetry & Cost Estimation.

use std::hash::{Hash, Hasher};

use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Ui};
use egui_extras::{Column, TableBuilder};
use egui_plot::{Legend, Line, Plot, PlotPoints, Points};
use gaussian_output_parser::{
    AnharmonicBand, ElectronicTransition, NmrShielding, NormalMode, ResultsThermochemistry,
};
use molecular_visualization::ColorScheme;
use molecule_model::ChargeModel;
use spectra_viewer::{
    LineShape, MixtureComponent, SpectrumSeries, boltzmann_weights, ecd_spectrum, export_nmr_csv,
    export_spectra_svg, export_spectrum_png, ir_spectrum_from_modes, mix_spectra, nmr_spectrum,
    raman_spectrum_from_modes, uv_vis_spectrum, vcd_spectrum,
};
use vibration_viewer::{default_atomic_masses, recalculate_isotopologue_modes, scale_modes};

use crate::WorkbenchState;
use crate::graph_3d_ui::draw_3d_results_graph;
use crate::help_system::{HelpTopic, with_tip};
use crate::telemetry_ui::draw_telemetry_panel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpectraSubTab {
    IrRaman,
    ScfOpt,
    ScanIrc,
    UvVis,
    Nmr,
    Charges,
    Mixture,
    Isotopologues,
    Graph3D,
    Telemetry,
}

pub struct SpectraUiState {
    pub subtab: SpectraSubTab,
    pub freq_scale: f64,
    pub fwhm_cm1: f64,
    pub line_shape: LineShape,
    pub show_anharmonic: bool,
    pub show_raman: bool,
    pub show_vcd: bool,
    pub traj_playing: bool,
    pub traj_fps: f32,
    pub traj_accum: f32,
    pub uv_hwhm_ev: f64,
    pub uv_min_nm: f64,
    pub uv_max_nm: f64,
    pub nmr_element: String,
    pub nmr_ref_ppm: f64,
    pub nmr_fwhm_ppm: f64,
    pub show_nmr_sticks: bool,
    pub nmr_selected_atom_idx: Option<usize>,
    pub mixture_temp_k: f64,
    pub mixture: Vec<MixtureComponent>,
    pub custom_masses: Vec<f64>,
    pub isotopologue_modes: Vec<NormalMode>,
    pub ir_cache: Option<(u64, Vec<vibration_viewer::ScaledMode>, Vec<SpectrumSeries>)>,
    pub uv_cache: Option<(u64, SpectrumSeries)>,
    pub nmr_cache: Option<(u64, SpectrumSeries)>,
    pub mix_cache: Option<(u64, Vec<f64>, Option<SpectrumSeries>)>,
}

impl Default for SpectraUiState {
    fn default() -> Self {
        Self {
            subtab: SpectraSubTab::IrRaman,
            freq_scale: 1.0,
            fwhm_cm1: 20.0,
            line_shape: LineShape::Lorentzian,
            show_anharmonic: true,
            show_raman: false,
            show_vcd: false,
            traj_playing: false,
            traj_fps: 6.0,
            traj_accum: 0.0,
            uv_hwhm_ev: 0.30,
            uv_min_nm: 150.0,
            uv_max_nm: 750.0,
            nmr_element: "C".into(),
            nmr_ref_ppm: 184.0,
            nmr_fwhm_ppm: 1.5,
            show_nmr_sticks: true,
            nmr_selected_atom_idx: None,
            mixture_temp_k: 298.15,
            mixture: Vec::new(),
            custom_masses: Vec::new(),
            isotopologue_modes: Vec::new(),
            ir_cache: None,
            uv_cache: None,
            nmr_cache: None,
            mix_cache: None,
        }
    }
}

/// Pure Opt/SCF curve summary for headless verification and plotting.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OptPlotData {
    pub opt_energy_pts: Vec<[f64; 2]>,
    pub max_force_pts: Vec<[f64; 2]>,
    pub rms_force_pts: Vec<[f64; 2]>,
    pub scf_pts: Vec<[f64; 2]>,
    pub converged: Option<bool>,
}

/// Pure Scan point summary row for headless verification and plotting.
#[derive(Debug, Clone, PartialEq)]
pub struct ScanRowData {
    pub frame_idx: usize,
    pub step: usize,
    pub coord: f64,
    pub energy_ha: f64,
    pub max_force: Option<f64>,
    pub rms_force: Option<f64>,
    pub converged: Option<bool>,
}

/// Pure IRC point summary row for headless verification and plotting.
#[derive(Debug, Clone, PartialEq)]
pub struct IrcRowData {
    pub frame_idx: usize,
    pub step_index: isize,
    pub rxn_coord: f64,
    pub energy_ha: f64,
    pub max_force: f64,
    pub rms_force: f64,
}

/// Pure Population Charge row for unified Mulliken / ESP / NBO display.
#[derive(Debug, Clone, PartialEq)]
pub struct ChargeRowData {
    pub atom_index_1based: usize,
    pub symbol: String,
    pub mulliken: Option<f64>,
    pub esp: Option<f64>,
    pub npa: Option<f64>,
}

#[must_use]
pub fn active_normal_modes(state: &WorkbenchState) -> Vec<NormalMode> {
    if let Some(ref res) = state.active_results
        && !res.freq_modes.is_empty()
    {
        return res.freq_modes.clone();
    }
    state
        .active_log
        .as_ref()
        .map(|l| l.normal_modes.clone())
        .unwrap_or_default()
}

#[must_use]
pub fn active_anharmonic_bands(state: &WorkbenchState) -> Vec<AnharmonicBand> {
    if let Some(ref res) = state.active_results
        && !res.anharmonic.is_empty()
    {
        return res
            .anharmonic
            .iter()
            .map(|a| AnharmonicBand {
                mode_label: format!("Mode {}", a.mode_index + 1),
                harmonic_cm1: a.harmonic_cm1,
                anharmonic_cm1: a.anharmonic_cm1,
            })
            .collect();
    }
    state
        .active_log
        .as_ref()
        .map(|l| l.anharmonic_fundamentals.clone())
        .unwrap_or_default()
}

#[must_use]
pub fn active_thermochemistry(state: &WorkbenchState) -> Option<ResultsThermochemistry> {
    state
        .active_results
        .as_ref()
        .and_then(|r| r.thermochemistry.clone())
}

#[must_use]
pub fn active_excited_states(state: &WorkbenchState) -> Vec<ElectronicTransition> {
    if let Some(ref res) = state.active_results
        && !res.excited_states.is_empty()
    {
        return res.excited_states.clone();
    }
    state
        .active_log
        .as_ref()
        .map(|l| l.excited_states.clone())
        .unwrap_or_default()
}

#[must_use]
pub fn active_nmr_shieldings(state: &WorkbenchState) -> Vec<NmrShielding> {
    if let Some(ref res) = state.active_results
        && !res.nmr_shieldings.is_empty()
    {
        return res.nmr_shieldings.clone();
    }
    state
        .active_log
        .as_ref()
        .map(|l| l.nmr_shieldings.clone())
        .unwrap_or_default()
}

#[must_use]
pub fn active_opt_plot_data(state: &WorkbenchState) -> OptPlotData {
    if let Some(ref res) = state.active_results {
        if !res.opt_steps.is_empty() {
            return OptPlotData {
                opt_energy_pts: res
                    .opt_steps
                    .iter()
                    .map(|s| [s.step as f64, s.energy_ha])
                    .collect(),
                max_force_pts: res
                    .opt_steps
                    .iter()
                    .map(|s| [s.step as f64, s.max_force])
                    .collect(),
                rms_force_pts: res
                    .opt_steps
                    .iter()
                    .map(|s| [s.step as f64, s.rms_force])
                    .collect(),
                scf_pts: res
                    .scf_cycles
                    .iter()
                    .map(|c| [c.cycle as f64, c.total_energy_ha])
                    .collect(),
                converged: res.opt_converged,
            };
        }
        return OptPlotData {
            scf_pts: res
                .scf_cycles
                .iter()
                .map(|c| [c.cycle as f64, c.total_energy_ha])
                .collect(),
            ..Default::default()
        };
    }

    let Some(ref log) = state.active_log else {
        return OptPlotData::default();
    };
    let mut data = OptPlotData {
        scf_pts: log
            .scf_energies_ha
            .iter()
            .enumerate()
            .map(|(i, &e)| [(i + 1) as f64, e])
            .collect(),
        converged: Some(log.normal_termination),
        ..Default::default()
    };
    for st in &log.optimization_steps {
        let x = st.step_index as f64;
        if let Some(e) = st.scf_energy_ha {
            data.opt_energy_pts.push([x, e]);
        }
        if let Some(mf) = st.max_force {
            data.max_force_pts.push([x, mf]);
        }
        if let Some(rf) = st.rms_force {
            data.rms_force_pts.push([x, rf]);
        }
    }
    data
}

#[must_use]
pub fn active_scan_rows(state: &WorkbenchState) -> Vec<ScanRowData> {
    if let Some(ref res) = state.active_results
        && let Some(ref scan) = res.scan
    {
        return scan
            .points
            .iter()
            .enumerate()
            .map(|(idx, p)| ScanRowData {
                frame_idx: idx,
                step: p.step,
                coord: p
                    .parameter_values_au
                    .first()
                    .copied()
                    .unwrap_or(p.step as f64),
                energy_ha: p.energy_ha,
                max_force: Some(p.max_force),
                rms_force: Some(p.rms_force),
                converged: Some(p.converged),
            })
            .collect();
    }
    let Some(ref log) = state.active_log else {
        return Vec::new();
    };
    log.pes_scan_points
        .iter()
        .enumerate()
        .map(|(idx, p)| ScanRowData {
            frame_idx: idx,
            step: p.step,
            coord: p.coord_values.first().copied().unwrap_or(p.step as f64),
            energy_ha: p.scf_energy_ha,
            max_force: None,
            rms_force: None,
            converged: None,
        })
        .collect()
}

#[must_use]
pub fn active_irc_rows(state: &WorkbenchState) -> Vec<IrcRowData> {
    let Some(irc) = state.active_results.as_ref().and_then(|r| r.irc.as_ref()) else {
        return Vec::new();
    };
    irc.points
        .iter()
        .enumerate()
        .map(|(idx, p)| IrcRowData {
            frame_idx: idx,
            step_index: p.step_index,
            rxn_coord: p.reaction_coord_amu_sqrt_bohr,
            energy_ha: p.energy_ha,
            max_force: p.max_force,
            rms_force: p.rms_force,
        })
        .collect()
}

#[must_use]
pub fn active_charge_rows(state: &WorkbenchState) -> Vec<ChargeRowData> {
    let mol = state.active_molecule();
    let res = state.active_results.as_ref();
    let n_atoms = mol
        .map(|m| m.atoms.len())
        .or_else(|| res.map(|r| r.mulliken_charges.len()))
        .or_else(|| res.and_then(|r| r.esp_charges.as_ref().map(|e| e.atomic_charges.len())))
        .or_else(|| res.and_then(|r| r.nbo.as_ref().map(|n| n.atom_populations.len())))
        .unwrap_or(0);

    let mut rows = Vec::with_capacity(n_atoms);
    for i in 0..n_atoms {
        let sym = res
            .and_then(|r| r.nbo.as_ref())
            .and_then(|n| n.atom_populations.get(i))
            .map(|p| p.symbol.clone())
            .or_else(|| mol.and_then(|m| m.atoms.get(i).map(|a| a.kind.symbol().to_string())))
            .unwrap_or_else(|| format!("#{}", i + 1));
        let mulliken = res
            .and_then(|r| r.mulliken_charges.get(i).copied())
            .or_else(|| {
                mol.and_then(|m| {
                    m.atoms
                        .get(i)
                        .and_then(|a| a.partial_charges.get(&ChargeModel::Mulliken).copied())
                })
            });
        let esp = res
            .and_then(|r| r.esp_charges.as_ref())
            .and_then(|e| e.atomic_charges.get(i).copied())
            .or_else(|| {
                mol.and_then(|m| {
                    m.atoms
                        .get(i)
                        .and_then(|a| a.partial_charges.get(&ChargeModel::Esp).copied())
                })
            });
        let npa = res
            .and_then(|r| r.nbo.as_ref())
            .and_then(|n| {
                n.atom_populations
                    .iter()
                    .find(|p| p.atom_index == i)
                    .map(|p| p.natural_charge)
            })
            .or_else(|| {
                mol.and_then(|m| {
                    m.atoms
                        .get(i)
                        .and_then(|a| a.partial_charges.get(&ChargeModel::Nbo).copied())
                })
            });
        if mulliken.is_some() || esp.is_some() || npa.is_some() {
            rows.push(ChargeRowData {
                atom_index_1based: i + 1,
                symbol: sym,
                mulliken,
                esp,
                npa,
            });
        }
    }
    rows
}

#[must_use]
pub fn format_plot_hover_text(
    series_name: Option<&str>,
    x_label: &str,
    x_unit: &str,
    y_label: &str,
    y_unit: &str,
    x: f64,
    y: f64,
) -> String {
    let xu = if x_unit.is_empty() {
        String::new()
    } else {
        format!(" {x_unit}")
    };
    let yu = if y_unit.is_empty() {
        String::new()
    } else {
        format!(" {y_unit}")
    };
    if let Some(name) = series_name.filter(|s| !s.is_empty()) {
        format!("{name}\n{x_label}: {x:.4}{xu}\n{y_label}: {y:.6}{yu}")
    } else {
        format!("{x_label}: {x:.4}{xu}\n{y_label}: {y:.6}{yu}")
    }
}

pub fn draw_results_and_spectra(ui: &mut Ui, state: &mut WorkbenchState) {
    ui.horizontal_wrapped(|ui| {
        for (tab, lbl, topic) in [
            (
                SpectraSubTab::IrRaman,
                "IR / Raman / Vibrations",
                HelpTopic::IrRamanAnharmonic,
            ),
            (
                SpectraSubTab::ScfOpt,
                "Optimization / SCF",
                HelpTopic::MoleculeGroupTable,
            ),
            (
                SpectraSubTab::ScanIrc,
                "Scan / IRC Paths",
                HelpTopic::Graph3DResults,
            ),
            (
                SpectraSubTab::UvVis,
                "UV-Vis (TD-DFT)",
                HelpTopic::UvVisAndNmr,
            ),
            (SpectraSubTab::Nmr, "NMR Shieldings", HelpTopic::UvVisAndNmr),
            (
                SpectraSubTab::Charges,
                "Population Charges",
                HelpTopic::MoleculeGroupTable,
            ),
            (
                SpectraSubTab::Mixture,
                "Mixture Editor",
                HelpTopic::MixtureEditor,
            ),
            (
                SpectraSubTab::Isotopologues,
                "Isotopologues (Hessian)",
                HelpTopic::IsotopologueHessian,
            ),
            (
                SpectraSubTab::Graph3D,
                "3D Results Graph",
                HelpTopic::Graph3DResults,
            ),
            (
                SpectraSubTab::Telemetry,
                "Telemetry & Cost",
                HelpTopic::MoleculeGroupTable,
            ),
        ] {
            let r = ui.selectable_value(&mut state.spectra_ui.subtab, tab, lbl);
            with_tip(&r, ui, topic, &mut state.help_ui);
        }
    });
    ui.separator();

    match state.spectra_ui.subtab {
        SpectraSubTab::IrRaman => draw_ir_raman(ui, state),
        SpectraSubTab::ScfOpt => draw_scf_opt(ui, state),
        SpectraSubTab::ScanIrc => draw_scan_irc(ui, state),
        SpectraSubTab::UvVis => draw_uv_vis(ui, state),
        SpectraSubTab::Nmr => draw_nmr(ui, state),
        SpectraSubTab::Charges => draw_charges(ui, state),
        SpectraSubTab::Mixture => draw_mixture(ui, state),
        SpectraSubTab::Isotopologues => draw_isotopologues(ui, state),
        SpectraSubTab::Graph3D => draw_3d_results_graph(ui, state),
        SpectraSubTab::Telemetry => draw_telemetry_panel(ui, state),
    }
}

fn draw_ir_raman(ui: &mut Ui, state: &mut WorkbenchState) {
    let modes = active_normal_modes(state);
    let anharmonic = active_anharmonic_bands(state);
    let thermo = active_thermochemistry(state);
    if modes.is_empty() && anharmonic.is_empty() {
        ui.label("Open an OpenQC `results.json` frequency run or a frequency `.log` file to view normal modes, IR/Raman spectra, and thermochemistry.");
        return;
    }

    let has_raman = modes.iter().any(|m| m.raman_activity.is_some());
    let has_vcd = modes.iter().any(|m| m.vcd_rot_strength.is_some());

    let mut h = std::collections::hash_map::DefaultHasher::new();
    modes.len().hash(&mut h);
    if let Some(m) = modes.first() {
        m.frequency_cm1.to_bits().hash(&mut h);
        if let Some(r) = m.raman_activity {
            r.to_bits().hash(&mut h);
        }
    }
    anharmonic.len().hash(&mut h);
    state.spectra_ui.freq_scale.to_bits().hash(&mut h);
    state.spectra_ui.fwhm_cm1.to_bits().hash(&mut h);
    (state.spectra_ui.line_shape as u8).hash(&mut h);
    state.spectra_ui.show_raman.hash(&mut h);
    state.spectra_ui.show_vcd.hash(&mut h);
    state.spectra_ui.show_anharmonic.hash(&mut h);
    let sig = h.finish();

    if state
        .spectra_ui
        .ir_cache
        .as_ref()
        .is_none_or(|(s, _, _)| *s != sig)
    {
        let scaled = scale_modes(&modes, state.spectra_ui.freq_scale);
        let mut series_to_plot: Vec<SpectrumSeries> = Vec::new();
        if !scaled.is_empty() {
            if state.spectra_ui.show_vcd && has_vcd {
                series_to_plot.push(vcd_spectrum(
                    "VCD",
                    &modes,
                    state.spectra_ui.freq_scale,
                    state.spectra_ui.fwhm_cm1,
                    state.spectra_ui.line_shape,
                ));
            } else if state.spectra_ui.show_raman && has_raman {
                series_to_plot.push(raman_spectrum_from_modes(
                    "Raman",
                    &scaled,
                    state.spectra_ui.fwhm_cm1,
                    state.spectra_ui.line_shape,
                ));
            } else {
                series_to_plot.push(ir_spectrum_from_modes(
                    "Harmonic IR",
                    &scaled,
                    state.spectra_ui.fwhm_cm1,
                    state.spectra_ui.line_shape,
                ));
                if state.spectra_ui.show_anharmonic && !anharmonic.is_empty() {
                    let fallback_mode = NormalMode {
                        index: 1,
                        symmetry: String::new(),
                        frequency_cm1: 0.0,
                        reduced_mass: None,
                        force_constant: None,
                        ir_intensity: Some(40.0),
                        raman_activity: None,
                        vcd_rot_strength: None,
                        displacements: Vec::new(),
                    };
                    let anh_scaled: Vec<vibration_viewer::ScaledMode> = anharmonic
                        .iter()
                        .enumerate()
                        .map(|(k, ab)| {
                            let m = modes.get(k).unwrap_or(&fallback_mode);
                            vibration_viewer::ScaledMode {
                                index_1based: k + 1,
                                symmetry: m.symmetry.clone(),
                                raw_frequency_cm1: ab.harmonic_cm1,
                                scaled_frequency_cm1: ab.anharmonic_cm1,
                                ir_intensity: m.ir_intensity.unwrap_or(40.0),
                                raman_activity: m.raman_activity.unwrap_or(0.0),
                                reduced_mass_amu: m.reduced_mass,
                                displacements: m.displacements.clone(),
                            }
                        })
                        .collect();
                    series_to_plot.push(ir_spectrum_from_modes(
                        "Anharmonic IR (VPT2)",
                        &anh_scaled,
                        state.spectra_ui.fwhm_cm1,
                        state.spectra_ui.line_shape,
                    ));
                }
            }
        }
        state.spectra_ui.ir_cache = Some((sig, scaled, series_to_plot));
    }
    let (_, ref scaled, ref series_to_plot) = *state.spectra_ui.ir_cache.as_ref().unwrap();

    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut state.animate_mode, "Animate Mode");
        ui.add(egui::Slider::new(&mut state.spectra_ui.freq_scale, 0.85..=1.10).text("Scale"));
        ui.add(egui::Slider::new(&mut state.spectra_ui.fwhm_cm1, 4.0..=60.0).text("FWHM cm⁻¹"));
        if has_raman {
            ui.checkbox(&mut state.spectra_ui.show_raman, "Raman");
        }
        if has_vcd {
            ui.checkbox(&mut state.spectra_ui.show_vcd, "VCD");
        }
        if !state.spectra_ui.show_raman && !state.spectra_ui.show_vcd && !anharmonic.is_empty() {
            ui.checkbox(&mut state.spectra_ui.show_anharmonic, "Anharmonic Overlay");
        }
        ui.selectable_value(
            &mut state.spectra_ui.line_shape,
            LineShape::Lorentzian,
            "Lorentz",
        );
        ui.selectable_value(
            &mut state.spectra_ui.line_shape,
            LineShape::Gaussian,
            "Gauss",
        );

        if !series_to_plot.is_empty() && ui.button("Export SVG...").clicked() {
            let refs: Vec<&SpectrumSeries> = series_to_plot.iter().collect();
            export_svg_dialog(&refs, "Vibrational Spectrum", &mut state.status_message);
        }
        if let Some(first) = series_to_plot.first()
            && ui.button("+ Mixture").clicked()
        {
            let energy = state
                .active_results
                .as_ref()
                .map(|r| r.total_energy_ha)
                .or_else(|| {
                    state
                        .active_log
                        .as_ref()
                        .and_then(|l| l.scf_energies_ha.last().copied())
                })
                .unwrap_or(0.0);
            let label = format!(
                "Comp #{} ({})",
                state.spectra_ui.mixture.len() + 1,
                first.name
            );
            state.spectra_ui.mixture.push(MixtureComponent {
                label,
                energy_ha: energy,
                degeneracy: 1,
                manual_weight: None,
                series: first.clone(),
            });
            state.status_message = "Added spectrum to Mixture Editor".into();
        }
    });

    let tokens = &state.theme_tokens;
    if let Some(pg) = state.active_point_group() {
        ui.label(
            RichText::new(format!("Point Group: {pg}"))
                .small()
                .strong()
                .color(tokens.text_accent),
        );
    }
    if let Some(ref tc) = thermo {
        let tokens = &state.theme_tokens;
        Frame::new()
            .fill(tokens.toolbar_bg)
            .stroke(Stroke::new(1.0, tokens.border_variant))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!(
                        "Thermochemistry ({:.2} K, {:.2} atm):",
                        tc.temperature_k, tc.pressure_atm
                    ));
                    ui.monospace(format!("ZPE={:.6} Ha", tc.zero_point_energy_ha));
                    ui.monospace(format!(
                        "H={:.6} Ha",
                        tc.sum_electronic_and_thermal_enthalpy_ha
                    ));
                    ui.monospace(format!(
                        "G={:.6} Ha",
                        tc.sum_electronic_and_thermal_gibbs_ha
                    ));
                    ui.monospace(format!("S={:.2} cal/mol-K", tc.entropy_total_cal_per_mol_k));
                    if let Some(n_imag) = state.active_results.as_ref().and_then(|r| r.n_imaginary)
                    {
                        ui.monospace(format!("Imag={n_imag}"));
                    }
                });
            });
    }

    let has_mode_sym = scaled.iter().any(|m| !m.symmetry.trim().is_empty());
    ui.columns(2, |cols| {
        if !scaled.is_empty() {
            let modes_by_idx = &modes;
            TableBuilder::new(&mut cols[0])
                .striped(true)
                .column(Column::auto().at_least(38.0))
                .column(Column::auto().at_least(54.0))
                .column(Column::auto().at_least(80.0))
                .column(Column::auto().at_least(70.0))
                .column(Column::remainder())
                .header(18.0, |mut h| {
                    h.col(|ui| {
                        ui.strong("Mode");
                    });
                    h.col(|ui| {
                        ui.strong(if has_mode_sym { "Sym" } else { "-" });
                    });
                    h.col(|ui| {
                        ui.strong("Freq (cm⁻¹)");
                    });
                    h.col(|ui| {
                        ui.strong("IR Inten");
                    });
                    h.col(|ui| {
                        ui.strong(if has_raman { "Raman Act" } else { "Red. Mass" });
                    });
                })
                .body(|body| {
                    body.rows(18.0, scaled.len(), |mut row| {
                        let idx = row.index();
                        let m = &scaled[idx];
                        let orig = modes_by_idx.get(idx);
                        let sel = state.selected_mode_index == Some(idx);
                        row.col(|ui| {
                            if ui
                                .selectable_label(sel, format!("{}", m.index_1based))
                                .clicked()
                            {
                                state.selected_mode_index = Some(idx);
                                state.pending_sibling_repaint = true;
                            }
                        });
                        row.col(|ui| {
                            ui.monospace(if m.symmetry.trim().is_empty() {
                                "-"
                            } else {
                                m.symmetry.trim()
                            });
                        });
                        row.col(|ui| {
                            ui.monospace(format!("{:.2}", m.scaled_frequency_cm1));
                        });
                        row.col(|ui| {
                            ui.monospace(format!("{:.2}", m.ir_intensity));
                        });
                        row.col(|ui| {
                            if has_raman {
                                ui.monospace(
                                    orig.and_then(|o| o.raman_activity)
                                        .map_or_else(|| "-".into(), |r| format!("{r:.2}")),
                                );
                            } else {
                                ui.monospace(
                                    orig.and_then(|o| o.reduced_mass)
                                        .map_or_else(|| "-".into(), |r| format!("{r:.3}")),
                                );
                            }
                        });
                    });
                });
        }

        if !series_to_plot.is_empty() {
            Plot::new("ir_raman_plot")
                .legend(Legend::default())
                .x_axis_label("Wavenumber (cm⁻¹)")
                .y_axis_label("Intensity")
                .label_formatter(plot_label_formatter("Wavenumber", "cm⁻¹", "Intensity", ""))
                .show(&mut cols[1], |plot_ui| {
                    for s in series_to_plot {
                        let pts: PlotPoints<'_> = s.curve.iter().copied().collect();
                        plot_ui.line(Line::new(&s.name, pts));
                    }
                });
        }
    });
}

fn draw_scf_opt(ui: &mut Ui, state: &mut WorkbenchState) {
    if let Some((total, cur_idx)) = state
        .active_group()
        .filter(|g| g.frames.len() > 1)
        .map(|g| (g.frames.len(), g.active_frame))
    {
        let mut idx = cur_idx + 1;
        let mut new_frame: Option<usize> = None;
        ui.horizontal_wrapped(|ui| {
            let play_lbl = if state.spectra_ui.traj_playing {
                "Pause Trajectory"
            } else {
                "Play Trajectory"
            };
            if ui.button(play_lbl).clicked() {
                state.spectra_ui.traj_playing = !state.spectra_ui.traj_playing;
            }
            if ui
                .add(egui::Slider::new(&mut idx, 1..=total).text("Geometry Step"))
                .changed()
            {
                new_frame = Some(idx.saturating_sub(1).min(total - 1));
            }
            ui.add(egui::Slider::new(&mut state.spectra_ui.traj_fps, 1.0..=24.0).text("FPS"));
        });
        if let Some(nf) = new_frame
            && let Some(group) = state.active_group_mut()
        {
            group.active_frame = nf;
            state.pending_sibling_repaint = true;
        }
        ui.separator();
    }

    let opt_data = active_opt_plot_data(state);
    if opt_data.opt_energy_pts.is_empty() && opt_data.scf_pts.is_empty() {
        ui.label("Open an OpenQC `results.json` or Gaussian `.log` file to view SCF / optimization energy and force curves.");
        return;
    }

    let conv_lbl = match opt_data.converged {
        Some(true) => "Converged",
        Some(false) => "Incomplete / Not Converged",
        None => "Unknown",
    };
    ui.label(format!(
        "Status: {conv_lbl} | Opt steps: {} | SCF points: {}",
        opt_data.opt_energy_pts.len(),
        opt_data.scf_pts.len()
    ));

    if !opt_data.opt_energy_pts.is_empty() {
        ui.columns(2, |cols| {
            Plot::new("opt_energy_plot")
                .legend(Legend::default())
                .x_axis_label("Opt Step")
                .y_axis_label("Energy (Ha)")
                .label_formatter(plot_label_formatter("Opt Step", "", "Energy", "Ha"))
                .show(&mut cols[0], |plot_ui| {
                    let pts: PlotPoints<'_> = opt_data.opt_energy_pts.iter().copied().collect();
                    plot_ui.line(Line::new("Total Energy", pts));
                    let mpts: PlotPoints<'_> = opt_data.opt_energy_pts.iter().copied().collect();
                    plot_ui.points(Points::new("Opt Points", mpts).radius(3.5));
                });

            Plot::new("opt_force_plot")
                .legend(Legend::default())
                .x_axis_label("Opt Step")
                .y_axis_label("Gradient Norm (Ha/Bohr)")
                .label_formatter(plot_label_formatter("Opt Step", "", "Force", "Ha/Bohr"))
                .show(&mut cols[1], |plot_ui| {
                    if !opt_data.max_force_pts.is_empty() {
                        let pts: PlotPoints<'_> = opt_data.max_force_pts.iter().copied().collect();
                        plot_ui.line(Line::new("Max Force", pts));
                    }
                    if !opt_data.rms_force_pts.is_empty() {
                        let pts: PlotPoints<'_> = opt_data.rms_force_pts.iter().copied().collect();
                        plot_ui.line(Line::new("RMS Force", pts));
                    }
                });
        });
    } else if !opt_data.scf_pts.is_empty() {
        let pts: PlotPoints<'_> = opt_data.scf_pts.iter().copied().collect();
        Plot::new("scf_opt_plot")
            .x_axis_label("SCF Cycle")
            .y_axis_label("Energy (Ha)")
            .label_formatter(plot_label_formatter("SCF Cycle", "", "Energy", "Ha"))
            .show(ui, |plot_ui| {
                plot_ui.line(Line::new("SCF Energy", pts));
            });
    }
}

fn draw_scan_irc(ui: &mut Ui, state: &mut WorkbenchState) {
    let scan_rows = active_scan_rows(state);
    let irc_rows = active_irc_rows(state);
    if scan_rows.is_empty() && irc_rows.is_empty() {
        ui.label("Open an OpenQC `Scan` or `IRC` `results.json` file to plot reaction path energy vs coordinate and inspect point geometries.");
        return;
    }

    let mut select_frame: Option<usize> = None;
    let active_frame = state.active_group().map_or(0, |g| g.active_frame);

    if !scan_rows.is_empty() {
        ui.heading(format!("Relaxed PES Scan ({} points)", scan_rows.len()));
        if let Some(total) = state
            .active_group()
            .map(|g| g.frames.len())
            .filter(|&n| n > 1)
        {
            let mut idx = active_frame + 1;
            if ui
                .add(egui::Slider::new(&mut idx, 1..=total).text("Selected Scan Point"))
                .changed()
            {
                select_frame = Some(idx.saturating_sub(1).min(total - 1));
            }
        }
        ui.columns(2, |cols| {
            TableBuilder::new(&mut cols[0])
                .striped(true)
                .column(Column::auto().at_least(42.0))
                .column(Column::auto().at_least(78.0))
                .column(Column::auto().at_least(110.0))
                .column(Column::remainder())
                .header(18.0, |mut h| {
                    h.col(|ui| {
                        ui.strong("Step");
                    });
                    h.col(|ui| {
                        ui.strong("Coord");
                    });
                    h.col(|ui| {
                        ui.strong("Energy (Ha)");
                    });
                    h.col(|ui| {
                        ui.strong("RMS Force");
                    });
                })
                .body(|body| {
                    body.rows(18.0, scan_rows.len(), |mut row| {
                        let r = &scan_rows[row.index()];
                        let is_sel = r.frame_idx == active_frame;
                        row.col(|ui| {
                            if ui.selectable_label(is_sel, format!("{}", r.step)).clicked() {
                                select_frame = Some(r.frame_idx);
                            }
                        });
                        row.col(|ui| {
                            ui.monospace(format!("{:.4}", r.coord));
                        });
                        row.col(|ui| {
                            ui.monospace(format!("{:.6}", r.energy_ha));
                        });
                        row.col(|ui| {
                            ui.monospace(
                                r.rms_force
                                    .map_or_else(|| "-".into(), |v| format!("{v:.2e}")),
                            );
                        });
                    });
                });

            Plot::new("pes_scan_1d_plot")
                .legend(Legend::default())
                .x_axis_label("Scan Coordinate (au)")
                .y_axis_label("Energy (Ha)")
                .label_formatter(plot_label_formatter("Coord", "au", "Energy", "Ha"))
                .show(&mut cols[1], |plot_ui| {
                    let line_pts: PlotPoints<'_> =
                        scan_rows.iter().map(|r| [r.coord, r.energy_ha]).collect();
                    plot_ui.line(Line::new("PES Scan", line_pts));
                    let pt_pts: PlotPoints<'_> =
                        scan_rows.iter().map(|r| [r.coord, r.energy_ha]).collect();
                    plot_ui.points(Points::new("Scan Points", pt_pts).radius(4.0));
                });
        });
    }

    if !irc_rows.is_empty() {
        if let Some(irc) = state.active_results.as_ref().and_then(|r| r.irc.as_ref()) {
            ui.heading(format!(
                "IRC Reaction Path ({} points | E_TS = {:.6} Ha | fwd={} rev={})",
                irc_rows.len(),
                irc.ts_energy_ha,
                irc.forward_converged,
                irc.reverse_converged
            ));
        }
        if let Some(total) = state
            .active_group()
            .map(|g| g.frames.len())
            .filter(|&n| n > 1)
        {
            let mut idx = active_frame + 1;
            if ui
                .add(egui::Slider::new(&mut idx, 1..=total).text("Selected IRC Geometry"))
                .changed()
            {
                select_frame = Some(idx.saturating_sub(1).min(total - 1));
            }
        }
        ui.columns(2, |cols| {
            TableBuilder::new(&mut cols[0])
                .striped(true)
                .column(Column::auto().at_least(42.0))
                .column(Column::auto().at_least(86.0))
                .column(Column::auto().at_least(110.0))
                .column(Column::remainder())
                .header(18.0, |mut h| {
                    h.col(|ui| {
                        ui.strong("Pt");
                    });
                    h.col(|ui| {
                        ui.strong("Rxn Coord");
                    });
                    h.col(|ui| {
                        ui.strong("Energy (Ha)");
                    });
                    h.col(|ui| {
                        ui.strong("RMS Force");
                    });
                })
                .body(|body| {
                    body.rows(18.0, irc_rows.len(), |mut row| {
                        let r = &irc_rows[row.index()];
                        let is_sel = r.frame_idx == active_frame;
                        row.col(|ui| {
                            if ui
                                .selectable_label(is_sel, format!("{}", r.step_index))
                                .clicked()
                            {
                                select_frame = Some(r.frame_idx);
                            }
                        });
                        row.col(|ui| {
                            ui.monospace(format!("{:.4}", r.rxn_coord));
                        });
                        row.col(|ui| {
                            ui.monospace(format!("{:.6}", r.energy_ha));
                        });
                        row.col(|ui| {
                            ui.monospace(format!("{:.2e}", r.rms_force));
                        });
                    });
                });

            Plot::new("irc_reaction_path_plot")
                .legend(Legend::default())
                .x_axis_label("Reaction Coordinate (amu^1/2·a0)")
                .y_axis_label("Energy (Ha)")
                .label_formatter(plot_label_formatter(
                    "Rxn Coord",
                    "amu^1/2·a0",
                    "Energy",
                    "Ha",
                ))
                .show(&mut cols[1], |plot_ui| {
                    let line_pts: PlotPoints<'_> = irc_rows
                        .iter()
                        .map(|r| [r.rxn_coord, r.energy_ha])
                        .collect();
                    plot_ui.line(Line::new("IRC Path", line_pts));
                    let pt_pts: PlotPoints<'_> = irc_rows
                        .iter()
                        .map(|r| [r.rxn_coord, r.energy_ha])
                        .collect();
                    plot_ui.points(Points::new("IRC Points", pt_pts).radius(4.0));
                });
        });
    }

    if let Some(f) = select_frame
        && let Some(group) = state.active_group_mut()
        && f < group.frames.len()
    {
        group.active_frame = f;
        state.fit_all_cameras();
        state.pending_sibling_repaint = true;
    }
}

fn draw_uv_vis(ui: &mut Ui, state: &mut WorkbenchState) {
    let excited = active_excited_states(state);
    if excited.is_empty() {
        ui.label("Open an OpenQC TD-DFT/CIS `results.json` or Gaussian `.log` with Excited State transitions.");
        return;
    }

    let mut h = std::collections::hash_map::DefaultHasher::new();
    excited.len().hash(&mut h);
    if let Some(es) = excited.first() {
        es.energy_ev.to_bits().hash(&mut h);
    }
    state.spectra_ui.uv_min_nm.to_bits().hash(&mut h);
    state.spectra_ui.uv_max_nm.to_bits().hash(&mut h);
    state.spectra_ui.uv_hwhm_ev.to_bits().hash(&mut h);
    let sig = h.finish();
    if state
        .spectra_ui
        .uv_cache
        .as_ref()
        .is_none_or(|(s, _)| *s != sig)
    {
        let uv = uv_vis_spectrum(
            "TD-DFT / CIS UV-Vis",
            &excited,
            state.spectra_ui.uv_min_nm,
            state.spectra_ui.uv_max_nm,
            state.spectra_ui.uv_hwhm_ev,
        );
        state.spectra_ui.uv_cache = Some((sig, uv));
    }
    let uv = &state.spectra_ui.uv_cache.as_ref().unwrap().1;

    let mut add_to_mix = false;
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::Slider::new(&mut state.spectra_ui.uv_hwhm_ev, 0.05..=0.8).text("HWHM (eV)"));
        if ui.button("Export SVG...").clicked() {
            export_svg_dialog(&[uv], "UV-Vis Spectrum", &mut state.status_message);
        }
        if ui.button("+ Mixture").clicked() {
            add_to_mix = true;
        }
    });
    if add_to_mix {
        let energy = state
            .active_results
            .as_ref()
            .map(|r| r.total_energy_ha)
            .or_else(|| {
                state
                    .active_log
                    .as_ref()
                    .and_then(|l| l.scf_energies_ha.last().copied())
            })
            .unwrap_or(0.0);
        let series = uv.clone();
        state.spectra_ui.mixture.push(MixtureComponent {
            label: format!("TD-DFT #{}", state.spectra_ui.mixture.len() + 1),
            energy_ha: energy,
            degeneracy: 1,
            manual_weight: None,
            series,
        });
    }

    let uv = &state.spectra_ui.uv_cache.as_ref().unwrap().1;
    let has_ecd = excited.iter().any(|e| e.rotatory_strength_cgs.is_some());
    let ecd = has_ecd.then(|| {
        ecd_spectrum(
            "TD-DFT ECD",
            &excited,
            state.spectra_ui.uv_min_nm,
            state.spectra_ui.uv_max_nm,
            state.spectra_ui.uv_hwhm_ev,
        )
    });
    if let Some(ref log) = state.active_log
        && !log.ord_rotations.is_empty()
    {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Optical Rotation (ORD):");
            for ord in &log.ord_rotations {
                ui.monospace(format!(
                    "{:.1} nm: [alpha] = {:.2} deg",
                    ord.wavelength_nm, ord.specific_rotation_deg
                ));
            }
        });
    }
    Plot::new("uv_vis_plot")
        .x_axis_label("Wavelength (nm)")
        .y_axis_label(if has_ecd {
            "Absorptivity / ECD R"
        } else {
            "Molar Absorptivity"
        })
        .label_formatter(plot_label_formatter("Wavelength", "nm", "Intensity", ""))
        .show(ui, |plot_ui| {
            let pts: PlotPoints<'_> = uv.curve.iter().copied().collect();
            plot_ui.line(Line::new(&uv.name, pts));
            if let Some(ref ecd_series) = ecd {
                let ecd_pts: PlotPoints<'_> = ecd_series.curve.iter().copied().collect();
                plot_ui.line(Line::new(&ecd_series.name, ecd_pts));
            }
        });
}

fn draw_nmr(ui: &mut Ui, state: &mut WorkbenchState) {
    let shieldings = active_nmr_shieldings(state);
    if shieldings.is_empty() {
        ui.label("Open an OpenQC NMR `results.json` or Gaussian GIAO NMR `.log` file.");
        return;
    }

    let tms_refs: Vec<(String, f64)> = state
        .active_results
        .as_ref()
        .map(|r| r.nmr_tms_references.clone())
        .unwrap_or_default();
    let is_giao = state.active_results.as_ref().and_then(|r| r.nmr_is_giao);
    let point_group = state.active_point_group();

    if !shieldings.iter().any(|s| {
        s.element_symbol
            .eq_ignore_ascii_case(&state.spectra_ui.nmr_element)
    }) && let Some(first) = shieldings.first()
    {
        state.spectra_ui.nmr_element = first.element_symbol.clone();
        state.spectra_ui.nmr_ref_ppm = tms_refs
            .iter()
            .find(|(el, _)| el.eq_ignore_ascii_case(&first.element_symbol))
            .map(|(_, v)| *v)
            .unwrap_or_else(|| {
                if first.element_symbol.eq_ignore_ascii_case("H") {
                    31.8
                } else {
                    184.0
                }
            });
    }

    let openqc_tms_for_active = tms_refs
        .iter()
        .find(|(el, _)| el.eq_ignore_ascii_case(&state.spectra_ui.nmr_element))
        .map(|(_, v)| *v);

    ui.horizontal_wrapped(|ui| {
        if let Some(pg) = point_group {
            ui.strong(format!("PG: {pg}"));
            ui.separator();
        }
        if let Some(g) = is_giao {
            ui.label(if g {
                "Method: GIAO"
            } else {
                "Method: CSGT/Common"
            });
            ui.separator();
        }
        ui.label("Nucleus:");
        for (sym, lbl, default_ref) in [
            ("C", "13C", 184.0),
            ("H", "1H", 31.8),
            ("O", "17O", 287.0),
            ("N", "15N", 244.0),
            ("F", "19F", 190.0),
            ("P", "31P", 328.0),
        ] {
            if shieldings
                .iter()
                .any(|s| s.element_symbol.eq_ignore_ascii_case(sym))
                && ui
                    .selectable_label(state.spectra_ui.nmr_element.eq_ignore_ascii_case(sym), lbl)
                    .clicked()
            {
                state.spectra_ui.nmr_element = sym.into();
                state.spectra_ui.nmr_ref_ppm = tms_refs
                    .iter()
                    .find(|(el, _)| el.eq_ignore_ascii_case(sym))
                    .map_or(default_ref, |(_, v)| *v);
            }
        }
        ui.add(
            egui::DragValue::new(&mut state.spectra_ui.nmr_ref_ppm)
                .speed(0.5)
                .prefix("Ref ppm: "),
        );
        if let Some(tms_val) = openqc_tms_for_active
            && ui
                .button(format!("Use OpenQC TMS ({tms_val:.2} ppm)"))
                .clicked()
        {
            state.spectra_ui.nmr_ref_ppm = tms_val;
        }
        ui.add(egui::Slider::new(&mut state.spectra_ui.nmr_fwhm_ppm, 0.1..=6.0).text("FWHM ppm"));
        ui.checkbox(&mut state.spectra_ui.show_nmr_sticks, "Sticks");
        ui.selectable_value(
            &mut state.spectra_ui.line_shape,
            LineShape::Lorentzian,
            "Lorentz",
        );
        ui.selectable_value(
            &mut state.spectra_ui.line_shape,
            LineShape::Gaussian,
            "Gauss",
        );
    });

    let mut h = std::collections::hash_map::DefaultHasher::new();
    shieldings.len().hash(&mut h);
    if let Some(sh) = shieldings.first() {
        sh.isotropic_ppm.to_bits().hash(&mut h);
    }
    state.spectra_ui.nmr_element.hash(&mut h);
    state.spectra_ui.nmr_ref_ppm.to_bits().hash(&mut h);
    state.spectra_ui.nmr_fwhm_ppm.to_bits().hash(&mut h);
    (state.spectra_ui.line_shape as u8).hash(&mut h);
    let sig = h.finish();
    if state
        .spectra_ui
        .nmr_cache
        .as_ref()
        .is_none_or(|(s, _)| *s != sig)
    {
        let nmr = nmr_spectrum(
            format!("{} NMR", state.spectra_ui.nmr_element),
            &shieldings,
            &state.spectra_ui.nmr_element,
            state.spectra_ui.nmr_ref_ppm,
            state.spectra_ui.nmr_fwhm_ppm,
            state.spectra_ui.line_shape,
        );
        state.spectra_ui.nmr_cache = Some((sig, nmr));
    }
    let nmr = state.spectra_ui.nmr_cache.as_ref().unwrap().1.clone();

    ui.horizontal_wrapped(|ui| {
        if ui.button("Export CSV...").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name("nmr_shieldings.csv")
                .save_file()
        {
            let csv = export_nmr_csv(
                &shieldings,
                &state.spectra_ui.nmr_element,
                state.spectra_ui.nmr_ref_ppm,
                &tms_refs,
            );
            if std::fs::write(&path, csv).is_ok() {
                state.status_message = format!("Exported NMR CSV to {}", path.display());
            }
        }
        if ui.button("Export PNG...").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name("nmr_spectrum.png")
                .save_file()
        {
            let png_bytes =
                export_spectrum_png(&[&nmr], state.spectra_ui.show_nmr_sticks, 960, 540);
            if std::fs::write(&path, png_bytes).is_ok() {
                state.status_message = format!("Exported NMR PNG to {}", path.display());
            }
        }
        if ui.button("Export SVG...").clicked() {
            export_svg_dialog(&[&nmr], "NMR Spectrum", &mut state.status_message);
        }
    });

    ui.columns(2, |cols| {
        TableBuilder::new(&mut cols[0])
            .striped(true)
            .max_scroll_height(260.0)
            .column(Column::auto().at_least(44.0))
            .column(Column::auto().at_least(32.0))
            .column(Column::auto().at_least(78.0))
            .column(Column::auto().at_least(84.0))
            .column(Column::remainder())
            .header(18.0, |mut h| {
                h.col(|ui| {
                    ui.strong("Atom");
                });
                h.col(|ui| {
                    ui.strong("El");
                });
                h.col(|ui| {
                    ui.strong("Shift (ppm)");
                });
                h.col(|ui| {
                    ui.strong("Isotropic (ppm)");
                });
                h.col(|ui| {
                    ui.strong("Aniso (ppm)");
                });
            })
            .body(|body| {
                body.rows(18.0, shieldings.len(), |mut row| {
                    let r_idx = row.index();
                    let s = &shieldings[r_idx];
                    let shift = if s
                        .element_symbol
                        .eq_ignore_ascii_case(&state.spectra_ui.nmr_element)
                    {
                        state.spectra_ui.nmr_ref_ppm - s.isotropic_ppm
                    } else if let Some((_, r)) = tms_refs
                        .iter()
                        .find(|(el, _)| el.eq_ignore_ascii_case(&s.element_symbol))
                    {
                        *r - s.isotropic_ppm
                    } else {
                        -s.isotropic_ppm
                    };
                    let sel = state.spectra_ui.nmr_selected_atom_idx == Some(r_idx);
                    row.col(|ui| {
                        if ui
                            .selectable_label(sel, format!("#{}", s.atom_index_1based))
                            .clicked()
                        {
                            state.spectra_ui.nmr_selected_atom_idx = Some(r_idx);
                        }
                    });
                    row.col(|ui| {
                        ui.label(&s.element_symbol);
                    });
                    row.col(|ui| {
                        ui.monospace(format!("{shift:.3}"));
                    });
                    row.col(|ui| {
                        ui.monospace(format!("{:.4}", s.isotropic_ppm));
                    });
                    row.col(|ui| {
                        ui.monospace(format!("{:.4}", s.anisotropy_ppm));
                    });
                });
            });

        let sel_idx = state
            .spectra_ui
            .nmr_selected_atom_idx
            .unwrap_or(0)
            .min(shieldings.len() - 1);
        let sel_s = &shieldings[sel_idx];
        if sel_s.tensor_ppm.is_some()
            || sel_s.eigenvalues_ppm.is_some()
            || sel_s.diamagnetic_iso_ppm.is_some()
        {
            cols[0].add_space(6.0);
            cols[0].strong(format!(
                "Shielding Tensor for {}{} (ppm)",
                sel_s.element_symbol, sel_s.atom_index_1based
            ));
            if let (Some(dia), Some(para)) =
                (sel_s.diamagnetic_iso_ppm, sel_s.paramagnetic_iso_ppm)
            {
                cols[0].monospace(format!("  Dia iso = {dia:.3}  |  Para iso = {para:.3}"));
            }
            if let Some(eigs) = sel_s.eigenvalues_ppm {
                cols[0].monospace(format!(
                    "  Eigenvalues: [{:.3}, {:.3}, {:.3}]",
                    eigs[0], eigs[1], eigs[2]
                ));
            }
            if let Some(t) = sel_s.tensor_ppm {
                cols[0].monospace(format!(
                    "  [{:8.3}, {:8.3}, {:8.3}]\n  [{:8.3}, {:8.3}, {:8.3}]\n  [{:8.3}, {:8.3}, {:8.3}]",
                    t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8]
                ));
            }
        }

        let show_sticks = state.spectra_ui.show_nmr_sticks;
        Plot::new("nmr_plot")
            .legend(Legend::default())
            .x_axis_label("Chemical Shift (ppm)")
            .y_axis_label("Intensity")
            .label_formatter(plot_label_formatter("Shift", "ppm", "Intensity", ""))
            .show(&mut cols[1], |plot_ui| {
                let pts: PlotPoints<'_> = nmr.curve.iter().copied().collect();
                plot_ui.line(Line::new(&nmr.name, pts));
                if show_sticks {
                    for st in &nmr.sticks {
                        let seg: PlotPoints<'_> =
                            vec![[st.position, 0.0], [st.position, st.intensity]]
                                .into_iter()
                                .collect();
                        plot_ui.line(Line::new(&st.label, seg));
                    }
                    let tip_pts: PlotPoints<'_> = nmr
                        .sticks
                        .iter()
                        .map(|st| [st.position, st.intensity])
                        .collect();
                    plot_ui.points(Points::new("Peaks", tip_pts).radius(3.5));
                }
            });
    });
}

fn draw_charges(ui: &mut Ui, state: &mut WorkbenchState) {
    let rows = active_charge_rows(state);
    if rows.is_empty() {
        ui.label("No population charges (Mulliken / ESP / NBO) loaded yet. Run or open a calculation with charges.");
        return;
    }

    let has_mulliken = rows.iter().any(|r| r.mulliken.is_some());
    let has_esp = rows.iter().any(|r| r.esp.is_some());
    let has_npa = rows.iter().any(|r| r.npa.is_some());
    let mut apply_scheme: Option<ChargeModel> = None;

    ui.horizontal_wrapped(|ui| {
        ui.strong("Atomic Population Charges (e)");
        if has_mulliken && ui.small_button("Color 3D: Mulliken").clicked() {
            apply_scheme = Some(ChargeModel::Mulliken);
        }
        if has_esp && ui.small_button("Color 3D: ESP").clicked() {
            apply_scheme = Some(ChargeModel::Esp);
        }
        if has_npa && ui.small_button("Color 3D: NBO/NPA").clicked() {
            apply_scheme = Some(ChargeModel::Nbo);
        }
    });
    if let Some(esp) = state
        .active_results
        .as_ref()
        .and_then(|r| r.esp_charges.as_ref())
    {
        ui.label(
            RichText::new(format!(
                "ESP Fit ({}): {} pts | RMS={:.4e} Ha | RRMS={:.4} | Dipole fitted={:.3} D / QM={:.3} D",
                esp.kind, esp.n_grid_points, esp.rms_esp_error_ha, esp.rrms, esp.fitted_dipole_debye, esp.qm_dipole_debye
            ))
            .small(),
        );
    }

    if let Some(cm) = apply_scheme {
        for vp in state.viewports.values_mut() {
            vp.options.color_scheme = ColorScheme::PartialCharge(cm);
        }
        state.pending_sibling_repaint = true;
        state.status_message = format!("Applied {cm:?} partial charge coloring to 3D view");
    }

    ui.separator();
    TableBuilder::new(ui)
        .striped(true)
        .column(Column::auto().at_least(50.0))
        .column(Column::auto().at_least(50.0))
        .column(Column::auto().at_least(100.0))
        .column(Column::auto().at_least(100.0))
        .column(Column::remainder())
        .header(18.0, |mut h| {
            h.col(|ui| {
                ui.strong("Atom");
            });
            h.col(|ui| {
                ui.strong("El");
            });
            h.col(|ui| {
                ui.strong("Mulliken (e)");
            });
            h.col(|ui| {
                ui.strong("ESP (e)");
            });
            h.col(|ui| {
                ui.strong("NBO/NPA (e)");
            });
        })
        .body(|body| {
            body.rows(18.0, rows.len(), |mut row| {
                let r = &rows[row.index()];
                row.col(|ui| {
                    ui.label(format!("#{}", r.atom_index_1based));
                });
                row.col(|ui| {
                    ui.label(&r.symbol);
                });
                row.col(|ui| {
                    ui.monospace(
                        r.mulliken
                            .map_or_else(|| "-".into(), |q| format!("{q:+.6}")),
                    );
                });
                row.col(|ui| {
                    ui.monospace(r.esp.map_or_else(|| "-".into(), |q| format!("{q:+.6}")));
                });
                row.col(|ui| {
                    ui.monospace(r.npa.map_or_else(|| "-".into(), |q| format!("{q:+.6}")));
                });
            });
        });
}

fn draw_mixture(ui: &mut Ui, state: &mut WorkbenchState) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Slider::new(&mut state.spectra_ui.mixture_temp_k, 10.0..=1000.0)
                .text("Temperature (K)"),
        );
        if !state.spectra_ui.mixture.is_empty() && ui.button("Clear Mixture").clicked() {
            state.spectra_ui.mixture.clear();
        }
    });

    if state.spectra_ui.mixture.is_empty() {
        ui.label("Use `+ Mixture` from the IR/Raman or UV-Vis tab across conformers to build a Boltzmann-weighted spectrum.");
        return;
    }

    let weights = boltzmann_weights(&state.spectra_ui.mixture, state.spectra_ui.mixture_temp_k);
    for (i, comp) in state.spectra_ui.mixture.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("{}:", comp.label));
            ui.add(
                egui::DragValue::new(&mut comp.energy_ha)
                    .speed(0.0001)
                    .prefix("E(Ha): "),
            );
            ui.add(
                egui::DragValue::new(&mut comp.degeneracy)
                    .range(1..=32)
                    .prefix("g="),
            );
            ui.strong(format!("Weight: {:.1}%", weights[i] * 100.0));
        });
    }

    if let Some(mixed) = mix_spectra(&state.spectra_ui.mixture, state.spectra_ui.mixture_temp_k) {
        if ui.button("Export Mixture SVG...").clicked() {
            export_svg_dialog(
                &[&mixed],
                "Boltzmann Mixture Spectrum",
                &mut state.status_message,
            );
        }
        Plot::new("mixture_plot")
            .x_axis_label(&mixed.x_label)
            .y_axis_label(&mixed.y_label)
            .label_formatter(plot_label_formatter("X", "", "Y", ""))
            .show(ui, |plot_ui| {
                let pts: PlotPoints<'_> = mixed.curve.iter().copied().collect();
                plot_ui.line(Line::new(&mixed.name, pts));
                for (comp, &w) in state.spectra_ui.mixture.iter().zip(&weights) {
                    let sub_pts: PlotPoints<'_> =
                        comp.series.curve.iter().map(|&[x, y]| [x, y * w]).collect();
                    plot_ui.line(Line::new(&comp.label, sub_pts));
                }
            });
    }
}

fn draw_isotopologues(ui: &mut Ui, state: &mut WorkbenchState) {
    let Some(fchk) = &state.active_fchk else {
        ui.label("Open a `.fchk` file containing `Cartesian Force Constants` (such as `examples/water_freq.fchk`) to perform mass-weighted Hessian isotopologue analysis.");
        return;
    };
    if fchk.cartesian_force_constants.is_empty() {
        ui.label(
            "The active `.fchk` does not contain a `Cartesian Force Constants` Hessian block.",
        );
        return;
    }

    if state.spectra_ui.custom_masses.len() != fchk.atomic_numbers.len() {
        state.spectra_ui.custom_masses =
            if fchk.real_atomic_weights.len() == fchk.atomic_numbers.len() {
                fchk.real_atomic_weights.clone()
            } else {
                default_atomic_masses(&fchk.atomic_numbers)
            };
    }

    ui.horizontal_wrapped(|ui| {
        if ui.button("Compute Isotopologue Frequencies").clicked() {
            match recalculate_isotopologue_modes(fchk, &state.spectra_ui.custom_masses) {
                Ok(modes) => {
                    state.spectra_ui.isotopologue_modes = modes;
                    state.status_message =
                        "Recomputed Hessian normal modes for isotopologue".into();
                }
                Err(e) => {
                    state.status_message = format!("Hessian diagonalization error: {e}");
                }
            }
        }
        if ui.button("Perdeuterate (All H -> D)").clicked() {
            for (i, &z) in fchk.atomic_numbers.iter().enumerate() {
                if z == 1 {
                    state.spectra_ui.custom_masses[i] = 2.014_101_78;
                }
            }
        }
        if ui.button("Reset Standard Masses").clicked() {
            state.spectra_ui.custom_masses = default_atomic_masses(&fchk.atomic_numbers);
        }
    });

    ui.columns(2, |cols| {
        TableBuilder::new(&mut cols[0])
            .striped(true)
            .column(Column::auto().at_least(45.0))
            .column(Column::auto().at_least(55.0))
            .column(Column::remainder())
            .header(18.0, |mut h| {
                h.col(|ui| {
                    ui.strong("Atom");
                });
                h.col(|ui| {
                    ui.strong("Z");
                });
                h.col(|ui| {
                    ui.strong("Mass (amu)");
                });
            })
            .body(|body| {
                body.rows(20.0, fchk.atomic_numbers.len(), |mut row| {
                    let i = row.index();
                    row.col(|ui| {
                        ui.label(format!("#{}", i + 1));
                    });
                    row.col(|ui| {
                        ui.label(format!("{}", fchk.atomic_numbers[i]));
                    });
                    row.col(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut state.spectra_ui.custom_masses[i])
                                .speed(0.01)
                                .range(0.5..=300.0),
                        );
                    });
                });
            });

        if !state.spectra_ui.isotopologue_modes.is_empty() {
            TableBuilder::new(&mut cols[1])
                .striped(true)
                .column(Column::auto().at_least(50.0))
                .column(Column::remainder())
                .header(18.0, |mut h| {
                    h.col(|ui| {
                        ui.strong("Mode");
                    });
                    h.col(|ui| {
                        ui.strong("Isotopologue Freq (cm⁻¹)");
                    });
                })
                .body(|body| {
                    body.rows(
                        18.0,
                        state.spectra_ui.isotopologue_modes.len(),
                        |mut row| {
                            let m = &state.spectra_ui.isotopologue_modes[row.index()];
                            row.col(|ui| {
                                ui.label(format!("{}", m.index));
                            });
                            row.col(|ui| {
                                ui.monospace(format!("{:.2}", m.frequency_cm1));
                            });
                        },
                    );
                });
        }
    });
}

fn export_svg_dialog(series: &[&SpectrumSeries], title: &str, status: &mut String) {
    if let Some(path) = rfd::FileDialog::new()
        .set_file_name("spectrum.svg")
        .save_file()
    {
        let svg = export_spectra_svg(series, title, 920.0, 520.0);
        if std::fs::write(&path, svg).is_ok() {
            *status = format!("Exported spectrum SVG to {}", path.display());
        }
    }
}

pub(crate) fn plot_label_formatter(
    x_label: &'static str,
    x_unit: &'static str,
    y_label: &'static str,
    y_unit: &'static str,
) -> impl Fn(&egui_plot::HoverPosition<'_>) -> Option<String> {
    move |pos| match pos {
        egui_plot::HoverPosition::NearDataPoint {
            plot_name,
            position,
            ..
        } => Some(format_plot_hover_text(
            Some(plot_name),
            x_label,
            x_unit,
            y_label,
            y_unit,
            position.x,
            position.y,
        )),
        egui_plot::HoverPosition::Elsewhere { position } => Some(format_plot_hover_text(
            None, x_label, x_unit, y_label, y_unit, position.x, position.y,
        )),
    }
}
