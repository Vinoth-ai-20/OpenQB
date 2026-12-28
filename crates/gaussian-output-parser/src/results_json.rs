//! Typed loader for OpenQC `<job>.results.json` and `<job>.telemetry.json` (`schema_version = 1`).
//!
//! Used as the primary structured result data source for OpenQC calculations, with strict
//! schema version checks and clear diagnostics.

use std::fs;
use std::path::Path;

use molecular_geometry::rebond;
use molecule_core::{Element, bohr_to_angstrom};
use molecule_model::{Atom, ChargeModel, Molecule, MoleculeGroup};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::log::{
    AnharmonicBand, ElectronicTransition, GaussianLogData, NmrShielding, NormalMode,
    OptimizationStep, ScanPoint,
};

/// Primary schema_version values supported (`1` = OpenQC v1 JSON, `2` = QCSchema-aligned v2).
pub const SUPPORTED_RESULTS_SCHEMA_VERSION: u32 = 1;
pub const SUPPORTED_RESULTS_SCHEMA_VERSIONS: &[u32] = &[1, 2];

#[derive(Debug, Error)]
pub enum ResultsJsonError {
    #[error("I/O error reading results file: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid OpenQC JSON payload: {0}")]
    Json(#[from] serde_json::Error),
    #[error("OpenQC JSON is missing required integer `schema_version` field")]
    MissingSchemaVersion,
    #[error(
        "unsupported OpenQC results schema_version {found} (supported versions: 1, 2; update OpenQB to inspect newer files)"
    )]
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    #[error("malformed OpenQC results payload: {0}")]
    Malformed(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsScfCycle {
    pub cycle: usize,
    pub total_energy_ha: f64,
    #[serde(default)]
    pub delta_energy_ha: f64,
    #[serde(default)]
    pub rms_density_change: f64,
    #[serde(default)]
    pub max_diis_error: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsOptStep {
    pub step: usize,
    pub energy_ha: f64,
    #[serde(default)]
    pub max_force: f64,
    #[serde(default)]
    pub rms_force: f64,
    #[serde(default)]
    pub max_disp: f64,
    #[serde(default)]
    pub rms_disp: f64,
    #[serde(default)]
    pub converged: bool,
    #[serde(default)]
    pub coords_bohr: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsThermochemistry {
    pub temperature_k: f64,
    pub pressure_atm: f64,
    pub rotational_symmetry_number: usize,
    pub is_linear: bool,
    #[serde(default)]
    pub rotational_temperatures_k: Vec<f64>,
    pub zero_point_energy_ha: f64,
    pub thermal_correction_energy_ha: f64,
    pub thermal_correction_enthalpy_ha: f64,
    pub thermal_correction_gibbs_ha: f64,
    pub entropy_total_cal_per_mol_k: f64,
    pub electronic_energy_ha: f64,
    pub sum_electronic_and_zpe_ha: f64,
    pub sum_electronic_and_thermal_energy_ha: f64,
    pub sum_electronic_and_thermal_enthalpy_ha: f64,
    pub sum_electronic_and_thermal_gibbs_ha: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsRamanMode {
    pub mode_index: usize,
    pub frequency_cm1: f64,
    pub raman_activity_a4_per_amu: f64,
    #[serde(default)]
    pub depolarization_ratio_p: f64,
    #[serde(default)]
    pub depolarization_ratio_u: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsAnharmonicMode {
    pub mode_index: usize,
    pub harmonic_cm1: f64,
    pub anharmonic_cm1: f64,
    #[serde(default)]
    pub anharmonic_shift_cm1: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsScanPoint {
    pub step: usize,
    #[serde(default)]
    pub parameter_values_au: Vec<f64>,
    pub energy_ha: f64,
    #[serde(default)]
    pub max_force: f64,
    #[serde(default)]
    pub rms_force: f64,
    #[serde(default)]
    pub converged: bool,
    #[serde(default)]
    pub coords_bohr: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsScanData {
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub points: Vec<ResultsScanPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsIrcPoint {
    pub step_index: isize,
    pub reaction_coord_amu_sqrt_bohr: f64,
    pub energy_ha: f64,
    #[serde(default)]
    pub max_force: f64,
    #[serde(default)]
    pub rms_force: f64,
    #[serde(default)]
    pub coords_bohr: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsIrcData {
    pub ts_energy_ha: f64,
    #[serde(default)]
    pub step_size_amu_sqrt_bohr: f64,
    #[serde(default)]
    pub forward_converged: bool,
    #[serde(default)]
    pub reverse_converged: bool,
    #[serde(default)]
    pub points: Vec<ResultsIrcPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsEspCharges {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub n_grid_points: usize,
    #[serde(default)]
    pub atomic_charges: Vec<f64>,
    #[serde(default)]
    pub rms_esp_error_ha: f64,
    #[serde(default)]
    pub rrms: f64,
    #[serde(default)]
    pub fitted_dipole_debye: f64,
    #[serde(default)]
    pub qm_dipole_debye: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsNpaAtom {
    pub atom_index: usize,
    pub symbol: String,
    #[serde(default)]
    pub nuclear_charge: f64,
    #[serde(default)]
    pub total_population: f64,
    #[serde(default)]
    pub natural_charge: f64,
    #[serde(default)]
    pub core_population: f64,
    #[serde(default)]
    pub valence_population: f64,
    #[serde(default)]
    pub rydberg_population: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsNboAnalysis {
    #[serde(default)]
    pub atom_populations: Vec<ResultsNpaAtom>,
    #[serde(default)]
    pub total_electrons_check: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResultsOrbitals {
    pub is_unrestricted: bool,
    pub n_electrons: usize,
    pub n_alpha: usize,
    pub n_beta: usize,
    pub n_basis: usize,
    #[serde(default)]
    pub alpha_energies_ha: Vec<f64>,
    #[serde(default)]
    pub beta_energies_ha: Vec<f64>,
    #[serde(default)]
    pub alpha_irreps: Vec<String>,
    #[serde(default)]
    pub beta_irreps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ResultsCostBasis {
    pub wall_hours: f64,
    pub requested_vcpus: Option<u32>,
    pub cpu_core_hours_used: f64,
    pub vcpu_hours_billed: f64,
    pub peak_ram_gb: f64,
    pub ram_gb_hours: f64,
    pub gpu_hours: f64,
    pub disk_gb_read: f64,
    pub disk_gb_written: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TelemetryJobInfo {
    pub id: u64,
    pub name: String,
    pub engine_id: String,
    pub backend: String,
    pub requested_nproc: Option<u32>,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TelemetryTimeInfo {
    pub wall_secs: f64,
    pub wall_hours: f64,
    pub samples: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TelemetryCpuInfo {
    pub model: Option<String>,
    pub physical_cores: Option<u32>,
    pub logical_threads: Option<u32>,
    pub min_mhz: Option<f64>,
    pub avg_mhz: Option<f64>,
    pub peak_mhz: Option<f64>,
    pub core_secs: Option<f64>,
    pub avg_cores_busy: Option<f64>,
    pub efficiency: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TelemetryMemoryInfo {
    pub peak_process_ram_mb: Option<f64>,
    pub peak_system_ram_used_mb: Option<f64>,
    pub system_ram_total_mb: Option<f64>,
    pub ram_gb_hours: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TelemetryDiskInfo {
    pub read_bytes: Option<u64>,
    pub write_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TelemetryGpuInfo {
    pub nvml_available: bool,
    pub used_by_job: bool,
    pub name: Option<String>,
    pub driver: Option<String>,
    pub peak_vram_used_mb: Option<f64>,
    pub vram_total_mb: Option<f64>,
    pub peak_sm_clock_mhz: Option<f64>,
    pub avg_util_pct: Option<f64>,
    pub peak_temp_c: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TelemetryEnergyInfo {
    pub cpu_avg_watts: Option<f64>,
    pub cpu_peak_watts: Option<f64>,
    pub cpu_energy_joules: Option<f64>,
    pub cpu_power_source: Option<String>,
    pub gpu_avg_watts: Option<f64>,
    pub gpu_peak_watts: Option<f64>,
    pub gpu_energy_joules: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct OpenQcTelemetryData {
    pub schema_version: Option<u32>,
    pub job: Option<TelemetryJobInfo>,
    pub time: Option<TelemetryTimeInfo>,
    pub cpu: TelemetryCpuInfo,
    pub memory: Option<TelemetryMemoryInfo>,
    pub disk: TelemetryDiskInfo,
    pub gpu: TelemetryGpuInfo,
    pub energy: TelemetryEnergyInfo,
    pub cost_basis: ResultsCostBasis,
}

impl OpenQcTelemetryData {
    #[must_use]
    pub fn cpu_power_is_estimated(&self) -> bool {
        self.energy
            .cpu_power_source
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("ESTIMATED"))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenQcResultsData {
    pub schema_version: u32,
    pub job_summary: String,
    pub job_kind: String,
    pub n_cycles: usize,
    pub engine_version: String,
    pub total_energy_ha: f64,
    pub electronic_energy_ha: Option<f64>,
    pub nuclear_repulsion_ha: Option<f64>,
    pub scf_cycles: Vec<ResultsScfCycle>,
    pub opt_converged: Option<bool>,
    pub opt_steps: Vec<ResultsOptStep>,
    pub opt_final_molecule: Option<Molecule>,
    pub freq_modes: Vec<NormalMode>,
    pub n_imaginary: Option<usize>,
    pub thermochemistry: Option<ResultsThermochemistry>,
    pub hessian_hartree_per_bohr2: Vec<f64>,
    pub raman_modes: Vec<ResultsRamanMode>,
    pub isotropic_polarizability_au: Option<f64>,
    pub anharmonic: Vec<ResultsAnharmonicMode>,
    pub scan: Option<ResultsScanData>,
    pub irc: Option<ResultsIrcData>,
    pub nmr_shieldings: Vec<NmrShielding>,
    pub nmr_gauge_origin_bohr: Option<[f64; 3]>,
    #[serde(default)]
    pub nmr_is_giao: Option<bool>,
    #[serde(default)]
    pub nmr_tms_references: Vec<(String, f64)>,
    pub excited_states: Vec<ElectronicTransition>,
    pub mulliken_charges: Vec<f64>,
    pub esp_charges: Option<ResultsEspCharges>,
    pub nbo: Option<ResultsNboAnalysis>,
    pub orbitals: Option<ResultsOrbitals>,
    #[serde(default)]
    pub point_group: Option<String>,
    #[serde(default)]
    pub cube_files: Vec<String>,
    #[serde(default)]
    pub molden_file: Option<String>,
    pub dipole_au: Option<[f64; 3]>,
    pub dipole_total_debye: Option<f64>,
    pub embedded_telemetry: Option<OpenQcTelemetryData>,
}

fn check_schema_version(
    val: &Value,
    allowed: &[u32],
    required: bool,
) -> Result<Option<u32>, ResultsJsonError> {
    let Some(v) = val.get("schema_version") else {
        return if required {
            Err(ResultsJsonError::MissingSchemaVersion)
        } else {
            Ok(None)
        };
    };
    let Some(ver) = v.as_u64() else {
        return Err(ResultsJsonError::Malformed(
            "`schema_version` must be an integer".into(),
        ));
    };
    let ver_u32 = u32::try_from(ver).unwrap_or(u32::MAX);
    if !allowed.contains(&ver_u32) {
        return Err(ResultsJsonError::UnsupportedSchemaVersion {
            found: ver_u32,
            supported: allowed[0],
        });
    }
    Ok(Some(ver_u32))
}

/// Parses a standalone `<job>.telemetry.json` file, validating `schema_version == 1`.
pub fn parse_telemetry_json_file(path: &Path) -> Result<OpenQcTelemetryData, ResultsJsonError> {
    let text = fs::read_to_string(path)?;
    parse_telemetry_json_str(&text)
}

/// Parses a standalone `<job>.telemetry.json` payload string, validating `schema_version == 1`.
pub fn parse_telemetry_json_str(json: &str) -> Result<OpenQcTelemetryData, ResultsJsonError> {
    let val: Value = serde_json::from_str(json)?;
    check_schema_version(&val, &[1], true)?;
    let parsed: OpenQcTelemetryData = serde_json::from_value(val)?;
    Ok(parsed)
}

/// Parses an OpenQC `<job>.results.json` file (`schema_version` 1 or QCSchema-aligned 2).
pub fn parse_results_json_file(path: &Path) -> Result<OpenQcResultsData, ResultsJsonError> {
    let text = fs::read_to_string(path)?;
    let label = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("openqc");
    parse_results_json_str(&text, label)
}

/// Parses an OpenQC `results.json` string (`schema_version` 1 or 2).
pub fn parse_results_json_str(
    json: &str,
    label: &str,
) -> Result<OpenQcResultsData, ResultsJsonError> {
    let val: Value = serde_json::from_str(json)?;
    let schema_version =
        check_schema_version(&val, SUPPORTED_RESULTS_SCHEMA_VERSIONS, true)?.unwrap_or(1);
    if schema_version == 2 {
        return parse_results_schema_v2(&val, label);
    }

    let job_obj = val
        .get("job")
        .ok_or_else(|| ResultsJsonError::Malformed("missing top-level `job` object".into()))?;
    let job_summary = job_obj
        .get("summary")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let n_cycles = job_obj.get("n_cycles").and_then(Value::as_u64).unwrap_or(0) as usize;
    let engine_version = job_obj
        .get("engine_version")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();

    let energy_obj = val
        .get("energy")
        .ok_or_else(|| ResultsJsonError::Malformed("missing top-level `energy` object".into()))?;
    let total_energy_ha = energy_obj
        .get("total_energy_ha")
        .and_then(Value::as_f64)
        .ok_or_else(|| {
            ResultsJsonError::Malformed("missing numeric `energy.total_energy_ha`".into())
        })?;

    let payload = val
        .get("payload")
        .ok_or_else(|| ResultsJsonError::Malformed("missing top-level `payload` object".into()))?;
    if !payload.is_object() {
        return Err(ResultsJsonError::Malformed(
            "`payload` must be a JSON object".into(),
        ));
    }

    let embedded_telemetry = val
        .get("telemetry")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value::<OpenQcTelemetryData>(v.clone()))
        .transpose()?;

    // Extract single-point core block (`payload` directly or `payload.rhf`/`payload.rks`).
    let sp_node = payload
        .get("rhf")
        .or_else(|| payload.get("rks"))
        .unwrap_or(payload);

    let electronic_energy_ha = sp_node
        .get("electronic_energy_ha")
        .or_else(|| payload.get("electronic_energy_ha"))
        .and_then(Value::as_f64);
    let nuclear_repulsion_ha = sp_node.get("nuclear_repulsion_ha").and_then(Value::as_f64);

    let scf_cycles: Vec<ResultsScfCycle> = sp_node
        .get("cycles")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    // Optimization block (`payload` directly for `Opt`/`TsOpt`, or `payload.opt` for `OptFreq`).
    let opt_node = payload.get("opt").unwrap_or(payload);
    let opt_steps: Vec<ResultsOptStep> = opt_node
        .get("steps")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let opt_converged = opt_node.get("converged").and_then(Value::as_bool);
    let opt_final_molecule = opt_node
        .get("final_molecule")
        .and_then(|m| parse_openqc_molecule(m, label));

    // Frequency / Raman / Anharmonic / Thermochemistry (`payload` or `payload.freq`).
    let freq_node = payload.get("freq").unwrap_or(payload);
    let mut freq_modes = parse_freq_modes(freq_node.get("modes"));
    let n_imaginary = freq_node
        .get("n_imaginary")
        .and_then(Value::as_u64)
        .map(|v| v as usize);
    let thermochemistry = freq_node
        .get("thermochemistry")
        .and_then(|v| serde_json::from_value::<ResultsThermochemistry>(v.clone()).ok());
    let hessian_hartree_per_bohr2: Vec<f64> = freq_node
        .get("hessian_hartree_per_bohr2")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    let raman_node = payload.get("raman").or_else(|| freq_node.get("raman"));
    let raman_modes: Vec<ResultsRamanMode> = raman_node
        .and_then(|r| r.get("modes"))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let isotropic_polarizability_au = raman_node
        .and_then(|r| r.get("isotropic_polarizability_au"))
        .and_then(Value::as_f64);
    for rm in &raman_modes {
        if let Some(m) = freq_modes.iter_mut().find(|m| m.index == rm.mode_index + 1) {
            m.raman_activity = Some(rm.raman_activity_a4_per_amu);
        }
    }

    let anharmonic: Vec<ResultsAnharmonicMode> = payload
        .get("anharmonic")
        .or_else(|| freq_node.get("anharmonic"))
        .and_then(|a| a.get("modes"))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    // Scan and IRC (`payload.scan`, `payload.irc`).
    let scan = payload
        .get("scan")
        .and_then(|v| serde_json::from_value::<ResultsScanData>(v.clone()).ok());
    let irc = payload
        .get("irc")
        .and_then(|v| serde_json::from_value::<ResultsIrcData>(v.clone()).ok());

    // NMR (`payload.nmr`).
    let nmr_node = payload.get("nmr");
    let parsed_nmr = parse_nmr_block(nmr_node);
    let nmr_gauge_origin_bohr = parsed_nmr.gauge_origin_bohr;
    let nmr_is_giao = parsed_nmr.is_giao;
    let nmr_tms_references = parsed_nmr.tms_references;
    let nmr_shieldings = parsed_nmr.shieldings;

    // Excited states (`payload.tddft.states` or `payload.cis.states`).
    let mut excited_states = Vec::new();
    for key in ["tddft", "cis"] {
        if let Some(states) = payload
            .get(key)
            .and_then(|k| k.get("states"))
            .and_then(Value::as_array)
        {
            for s in states {
                let ev = s
                    .get("excitation_energy_ev")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let wl = if ev > 1e-6 { 1_239.841_93 / ev } else { 0.0 };
                let idx = s.get("state_index").and_then(Value::as_u64).unwrap_or(1) as usize;
                let osc = s
                    .get("oscillator_strength")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                excited_states.push(ElectronicTransition {
                    state_index: idx,
                    multiplicity_symmetry: if key == "tddft" {
                        "TD-DFT".into()
                    } else {
                        "CIS".into()
                    },
                    energy_ev: ev,
                    wavelength_nm: wl,
                    oscillator_strength: osc,
                    spin_squared: None,
                    rotatory_strength_cgs: None,
                });
            }
        }
    }

    // Charges (`mulliken_charges`, `esp_charges`, `nbo`).
    let mulliken_charges: Vec<f64> = sp_node
        .get("mulliken_charges")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let esp_charges = payload
        .get("esp_charges")
        .and_then(|v| serde_json::from_value::<ResultsEspCharges>(v.clone()).ok());
    let nbo = payload
        .get("nbo")
        .and_then(|v| serde_json::from_value::<ResultsNboAnalysis>(v.clone()).ok());

    // Orbitals & Symmetry (`point_group`, irreps) & Artifacts (`cube_files`, `molden_file`).
    let point_group = payload
        .get("point_group")
        .or_else(|| payload.get("symmetry").and_then(|s| s.get("point_group")))
        .or_else(|| sp_node.get("point_group"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let orbitals = parse_orbitals(sp_node, payload);
    let (cube_files, molden_file) = parse_artifact_refs(&val, payload);

    // Dipole moment (`dipole_au` vector + `dipole_debye` scalar or Debye vector).
    let dipole_au = sp_node
        .get("dipole_au")
        .and_then(|v| serde_json::from_value::<[f64; 3]>(v.clone()).ok());
    let dipole_total_debye = sp_node
        .get("dipole_debye")
        .and_then(Value::as_f64)
        .or_else(|| {
            dipole_au.map(|d| {
                let norm_au = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                norm_au * 2.541_746_473
            })
        });

    let job_kind = if let Some(jk) = payload.get("job").and_then(Value::as_str) {
        jk.to_string()
    } else if irc.is_some() {
        "Irc".into()
    } else if scan.is_some() {
        "Scan".into()
    } else if !freq_modes.is_empty() {
        "Freq".into()
    } else if !opt_steps.is_empty() {
        "Opt".into()
    } else if payload.get("tddft").is_some() {
        "TD-DFT".into()
    } else if payload.get("cis").is_some() {
        "CIS".into()
    } else {
        "SP".into()
    };

    Ok(OpenQcResultsData {
        schema_version,
        job_summary,
        job_kind,
        n_cycles,
        engine_version,
        total_energy_ha,
        electronic_energy_ha,
        nuclear_repulsion_ha,
        scf_cycles,
        opt_converged,
        opt_steps,
        opt_final_molecule,
        freq_modes,
        n_imaginary,
        thermochemistry,
        hessian_hartree_per_bohr2,
        raman_modes,
        isotropic_polarizability_au,
        anharmonic,
        scan,
        irc,
        nmr_shieldings,
        nmr_gauge_origin_bohr,
        nmr_is_giao,
        nmr_tms_references,
        excited_states,
        mulliken_charges,
        esp_charges,
        nbo,
        orbitals,
        point_group,
        cube_files,
        molden_file,
        dipole_au,
        dipole_total_debye,
        embedded_telemetry,
    })
}

#[derive(Default)]
struct ParsedNmrBlock {
    gauge_origin_bohr: Option<[f64; 3]>,
    is_giao: Option<bool>,
    tms_references: Vec<(String, f64)>,
    shieldings: Vec<NmrShielding>,
}

fn parse_nmr_block(nmr_node: Option<&Value>) -> ParsedNmrBlock {
    let Some(n) = nmr_node else {
        return ParsedNmrBlock::default();
    };
    let gauge = n
        .get("gauge_origin_bohr")
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let is_giao = n.get("is_giao").and_then(Value::as_bool);
    let mut tms_refs = Vec::new();
    if let Some(obj) = n
        .get("tms_references")
        .or_else(|| n.get("tms_reference_ppm"))
        .and_then(Value::as_object)
    {
        for (sym, v) in obj {
            if let Some(ppm) = v.as_f64() {
                tms_refs.push((sym.clone(), ppm));
            }
        }
    } else if let Some(ppm) = n.get("tms_reference_ppm").and_then(Value::as_f64) {
        let sym = n.get("tms_element").and_then(Value::as_str).unwrap_or("H");
        tms_refs.push((sym.to_string(), ppm));
    }

    let shieldings = n
        .get("atom_shieldings")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    Some(NmrShielding {
                        atom_index_1based: item.get("atom_index")?.as_u64()? as usize + 1,
                        element_symbol: item.get("symbol")?.as_str()?.to_string(),
                        isotropic_ppm: item.get("isotropic_ppm")?.as_f64()?,
                        anisotropy_ppm: item
                            .get("anisotropy_ppm")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0),
                        eigenvalues_ppm: item
                            .get("eigenvalues_ppm")
                            .and_then(|v| serde_json::from_value(v.clone()).ok()),
                        tensor_ppm: item
                            .get("tensor_ppm")
                            .and_then(|v| serde_json::from_value(v.clone()).ok()),
                        diamagnetic_iso_ppm: item
                            .get("diamagnetic_iso_ppm")
                            .and_then(Value::as_f64),
                        paramagnetic_iso_ppm: item
                            .get("paramagnetic_iso_ppm")
                            .and_then(Value::as_f64),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    ParsedNmrBlock {
        gauge_origin_bohr: gauge,
        is_giao,
        tms_references: tms_refs,
        shieldings,
    }
}

fn parse_artifact_refs(root: &Value, payload: &Value) -> (Vec<String>, Option<String>) {
    let mut cubes = Vec::new();
    let mut molden: Option<String> = None;
    for node in [
        root.get("artifacts"),
        payload.get("artifacts"),
        root.get("extras"),
        Some(payload),
    ] {
        let Some(obj) = node.and_then(Value::as_object) else {
            continue;
        };
        if let Some(arr) = obj
            .get("cube_files")
            .or_else(|| obj.get("cubes"))
            .and_then(Value::as_array)
        {
            for item in arr {
                let candidate = item
                    .as_str()
                    .or_else(|| item.get("path").and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(path) = candidate {
                    let s = path.to_string();
                    if !cubes.contains(&s) {
                        cubes.push(s);
                    }
                }
            }
        }
        if molden.is_none() {
            molden = obj
                .get("molden_file")
                .or_else(|| obj.get("molden"))
                .and_then(Value::as_str)
                .map(str::to_string);
        }
    }
    (cubes, molden)
}

fn parse_results_schema_v2(
    val: &Value,
    label: &str,
) -> Result<OpenQcResultsData, ResultsJsonError> {
    let props = val.get("properties").unwrap_or(&Value::Null);
    let extras = val.get("extras").unwrap_or(&Value::Null);
    let payload = val.get("payload").unwrap_or(props);
    let wf = val.get("wavefunction").unwrap_or(props);

    let provenance = val.get("provenance").unwrap_or(&Value::Null);
    let engine_version = provenance
        .get("version")
        .or_else(|| val.get("job").and_then(|j| j.get("engine_version")))
        .and_then(Value::as_str)
        .unwrap_or("openqc-v2")
        .to_string();
    let job_kind = val
        .get("driver")
        .and_then(Value::as_str)
        .unwrap_or("SP")
        .to_string();
    let job_summary = val
        .get("job")
        .and_then(|j| j.get("summary"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| format!("QCSchema v2 ({job_kind})"));
    let n_cycles = props
        .get("scf_iterations")
        .or_else(|| val.get("job").and_then(|j| j.get("n_cycles")))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;

    let total_energy_ha = val
        .get("return_result")
        .and_then(Value::as_f64)
        .or_else(|| props.get("return_energy").and_then(Value::as_f64))
        .or_else(|| props.get("scf_total_energy").and_then(Value::as_f64))
        .or_else(|| {
            val.get("energy")
                .and_then(|e| e.get("total_energy_ha"))
                .and_then(Value::as_f64)
        })
        .ok_or_else(|| {
            ResultsJsonError::Malformed(
                "schema_version 2 JSON missing `return_result` / `properties.return_energy`".into(),
            )
        })?;

    let final_mol = val
        .get("final_molecule")
        .or_else(|| val.get("molecule"))
        .and_then(|m| {
            parse_qcschema_molecule(m, label).or_else(|| parse_openqc_molecule(m, label))
        });
    let point_group = val
        .get("molecule")
        .and_then(|m| m.get("point_group").or_else(|| m.get("symmetry")))
        .or_else(|| val.get("symmetry").and_then(|s| s.get("point_group")))
        .or_else(|| props.get("point_group"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut opt_steps = Vec::new();
    if let Some(traj) = val.get("trajectory").and_then(Value::as_array) {
        for (i, step) in traj.iter().enumerate() {
            let energy = step
                .get("return_result")
                .and_then(Value::as_f64)
                .or_else(|| {
                    step.get("properties")
                        .and_then(|p| p.get("return_energy"))
                        .and_then(Value::as_f64)
                })
                .or_else(|| step.get("energy_ha").and_then(Value::as_f64))
                .unwrap_or(total_energy_ha);
            let coords_bohr = step
                .get("molecule")
                .and_then(|m| m.get("geometry"))
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.as_chunks::<3>()
                        .0
                        .iter()
                        .filter_map(|c| Some([c[0].as_f64()?, c[1].as_f64()?, c[2].as_f64()?]))
                        .collect()
                })
                .unwrap_or_default();
            opt_steps.push(ResultsOptStep {
                step: i + 1,
                energy_ha: energy,
                max_force: step.get("max_force").and_then(Value::as_f64).unwrap_or(0.0),
                rms_force: step.get("rms_force").and_then(Value::as_f64).unwrap_or(0.0),
                max_disp: step.get("max_disp").and_then(Value::as_f64).unwrap_or(0.0),
                rms_disp: step.get("rms_disp").and_then(Value::as_f64).unwrap_or(0.0),
                converged: step
                    .get("converged")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                coords_bohr,
            });
        }
    }

    let nmr_node = val
        .get("nmr")
        .or_else(|| props.get("nmr"))
        .or_else(|| extras.get("nmr"));
    let parsed_nmr = parse_nmr_block(nmr_node);
    let nmr_gauge_origin_bohr = parsed_nmr.gauge_origin_bohr;
    let nmr_is_giao = parsed_nmr.is_giao;
    let nmr_tms_references = parsed_nmr.tms_references;
    let nmr_shieldings = parsed_nmr.shieldings;

    let orbitals = parse_orbitals_v2(props, wf, val);
    let freq_modes = parse_freq_modes(
        val.get("frequencies")
            .or_else(|| props.get("frequencies"))
            .or_else(|| payload.get("modes")),
    );
    let dipole_au = props
        .get("scf_dipole_moment")
        .and_then(|v| serde_json::from_value::<[f64; 3]>(v.clone()).ok());
    let dipole_total_debye =
        dipole_au.map(|d| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() * 2.541_746_473);
    let embedded_telemetry = val
        .get("telemetry")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value::<OpenQcTelemetryData>(v.clone()))
        .transpose()?;
    let (cube_files, molden_file) = parse_artifact_refs(val, extras);

    Ok(OpenQcResultsData {
        schema_version: 2,
        job_summary,
        job_kind,
        n_cycles,
        engine_version,
        total_energy_ha,
        electronic_energy_ha: props.get("scf_one_electron_energy").and_then(Value::as_f64),
        nuclear_repulsion_ha: props
            .get("nuclear_repulsion_energy")
            .and_then(Value::as_f64),
        scf_cycles: Vec::new(),
        opt_converged: (!opt_steps.is_empty()).then_some(true),
        opt_steps,
        opt_final_molecule: final_mol,
        freq_modes,
        n_imaginary: None,
        thermochemistry: None,
        hessian_hartree_per_bohr2: Vec::new(),
        raman_modes: Vec::new(),
        isotropic_polarizability_au: None,
        anharmonic: Vec::new(),
        scan: payload
            .get("scan")
            .and_then(|v| serde_json::from_value(v.clone()).ok()),
        irc: payload
            .get("irc")
            .and_then(|v| serde_json::from_value(v.clone()).ok()),
        nmr_shieldings,
        nmr_gauge_origin_bohr,
        nmr_is_giao,
        nmr_tms_references,
        excited_states: Vec::new(),
        mulliken_charges: props
            .get("mulliken_charges")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default(),
        esp_charges: None,
        nbo: None,
        orbitals,
        point_group,
        cube_files,
        molden_file,
        dipole_au,
        dipole_total_debye,
        embedded_telemetry,
    })
}

fn parse_orbitals_v2(props: &Value, wf: &Value, root: &Value) -> Option<ResultsOrbitals> {
    let alpha_energies_ha: Vec<f64> = wf
        .get("scf_eigenvalues_a")
        .or_else(|| props.get("scf_eigenvalues_a"))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let beta_energies_ha: Vec<f64> = wf
        .get("scf_eigenvalues_b")
        .or_else(|| props.get("scf_eigenvalues_b"))
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    if alpha_energies_ha.is_empty() && beta_energies_ha.is_empty() {
        return parse_orbitals(wf, root);
    }
    let alpha_irreps: Vec<String> = wf
        .get("scf_irreps_a")
        .or_else(|| props.get("scf_irreps_a"))
        .or_else(|| root.get("symmetry").and_then(|s| s.get("orbital_irreps")))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let beta_irreps: Vec<String> = wf
        .get("scf_irreps_b")
        .or_else(|| props.get("scf_irreps_b"))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let n_basis = props
        .get("calcinfo_nbasis")
        .and_then(Value::as_u64)
        .map_or(alpha_energies_ha.len(), |v| v as usize);
    let n_alpha = props
        .get("calcinfo_nalpha")
        .and_then(Value::as_u64)
        .unwrap_or(1) as usize;
    let n_beta = props
        .get("calcinfo_nbeta")
        .and_then(Value::as_u64)
        .unwrap_or(n_alpha as u64) as usize;
    Some(ResultsOrbitals {
        is_unrestricted: !beta_energies_ha.is_empty(),
        n_electrons: n_alpha + n_beta,
        n_alpha,
        n_beta,
        n_basis,
        alpha_energies_ha,
        beta_energies_ha,
        alpha_irreps,
        beta_irreps,
    })
}

fn parse_qcschema_molecule(val: &Value, label: &str) -> Option<Molecule> {
    let symbols = val.get("symbols")?.as_array()?;
    let geom = val.get("geometry")?.as_array()?;
    if geom.len() < symbols.len() * 3 {
        return None;
    }
    let charge = val
        .get("molecular_charge")
        .and_then(Value::as_i64)
        .unwrap_or(0) as i32;
    let mult = val
        .get("molecular_multiplicity")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1) as u16;
    let mut mol = Molecule::new(1, label);
    mol.charge = charge;
    mol.multiplicity = mult;
    mol.metadata.source_format = Some("results.json".into());
    for (idx, sym_val) in symbols.iter().enumerate() {
        let sym = sym_val.as_str()?;
        let el = Element::from_symbol(sym).unwrap_or(Element::DUMMY);
        let x = geom[idx * 3].as_f64()?;
        let y = geom[idx * 3 + 1].as_f64()?;
        let z = geom[idx * 3 + 2].as_f64()?;
        mol.add_atom(Atom::new(
            el,
            [
                bohr_to_angstrom(x),
                bohr_to_angstrom(y),
                bohr_to_angstrom(z),
            ],
        ));
    }
    rebond(&mut mol, 0.45);
    Some(mol)
}

fn parse_freq_modes(val: Option<&Value>) -> Vec<NormalMode> {
    let Some(arr) = val.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for (pos, item) in arr.iter().enumerate() {
        let mode_idx = item
            .get("mode_index")
            .and_then(Value::as_u64)
            .map_or(pos + 1, |v| v as usize + 1);
        let freq = item
            .get("frequency_cm1")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let reduced_mass = item.get("reduced_mass_amu").and_then(Value::as_f64);
        let force_constant = item
            .get("force_constant_mdyne_per_a")
            .and_then(Value::as_f64);
        let ir_intensity = item.get("ir_intensity_km_per_mol").and_then(Value::as_f64);
        let displacements: Vec<[f64; 3]> = item
            .get("displacement_vectors")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let symmetry = item
            .get("symmetry")
            .or_else(|| item.get("irrep"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        out.push(NormalMode {
            index: mode_idx,
            symmetry,
            frequency_cm1: freq,
            reduced_mass,
            force_constant,
            ir_intensity,
            raman_activity: None,
            vcd_rot_strength: None,
            displacements,
        });
    }
    out
}

fn parse_orbitals(sp_node: &Value, payload: &Value) -> Option<ResultsOrbitals> {
    let n_basis = sp_node.get("n_basis").and_then(Value::as_u64)? as usize;
    let n_electrons = sp_node
        .get("n_electrons")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;

    let alpha_energies_ha: Vec<f64> = sp_node
        .get("orbital_energies_ha")
        .or_else(|| sp_node.get("alpha_orbital_energies_ha"))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let beta_energies_ha: Vec<f64> = sp_node
        .get("beta_orbital_energies_ha")
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    if alpha_energies_ha.is_empty() && beta_energies_ha.is_empty() {
        return None;
    }

    let alpha_irreps: Vec<String> = sp_node
        .get("orbital_irreps")
        .or_else(|| sp_node.get("alpha_irreps"))
        .or_else(|| {
            payload
                .get("symmetry")
                .and_then(|s| s.get("orbital_irreps"))
        })
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let beta_irreps: Vec<String> = sp_node
        .get("beta_irreps")
        .or_else(|| payload.get("symmetry").and_then(|s| s.get("beta_irreps")))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    let spin_kind = sp_node
        .get("spin_kind")
        .and_then(Value::as_str)
        .unwrap_or("Restricted");
    let is_unrestricted = spin_kind != "Restricted" && !beta_energies_ha.is_empty();
    let n_alpha = sp_node
        .get("n_alpha")
        .or_else(|| sp_node.get("n_occ"))
        .and_then(Value::as_u64)
        .map_or(n_electrons.div_ceil(2), |v| v as usize);
    let n_beta = sp_node
        .get("n_beta")
        .or_else(|| sp_node.get("n_occ"))
        .and_then(Value::as_u64)
        .map_or(n_electrons / 2, |v| v as usize);

    Some(ResultsOrbitals {
        is_unrestricted,
        n_electrons,
        n_alpha,
        n_beta,
        n_basis,
        alpha_energies_ha,
        beta_energies_ha,
        alpha_irreps,
        beta_irreps,
    })
}

fn parse_openqc_molecule(val: &Value, label: &str) -> Option<Molecule> {
    let atoms_arr = val.get("atoms")?.as_array()?;
    let charge = val.get("charge").and_then(Value::as_i64).unwrap_or(0) as i32;
    let multiplicity = val
        .get("multiplicity")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1) as u16;
    let name = val
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(label);

    let mut mol = Molecule::new(1, name);
    mol.charge = charge;
    mol.multiplicity = multiplicity;
    mol.metadata.source_format = Some("results.json".into());

    for a in atoms_arr {
        let z = a
            .get("element")
            .and_then(|e| e.get("atomic_number"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as u8;
        let pos: [f64; 3] = a
            .get("position_bohr")
            .and_then(|v| serde_json::from_value(v.clone()).ok())?;
        let el = Element::from_atomic_number(z).unwrap_or(Element::DUMMY);
        mol.add_atom(Atom::new(
            el,
            [
                bohr_to_angstrom(pos[0]),
                bohr_to_angstrom(pos[1]),
                bohr_to_angstrom(pos[2]),
            ],
        ));
    }
    rebond(&mut mol, 0.45);
    Some(mol)
}

fn build_frame_from_bohr(
    template: Option<&Molecule>,
    coords_bohr: &[[f64; 3]],
    id: u64,
    title: String,
    energy_ha: f64,
) -> Option<Molecule> {
    let tpl = template?;
    if tpl.atoms.len() != coords_bohr.len() {
        return None;
    }
    let mut mol = Molecule::new(id, title);
    mol.charge = tpl.charge;
    mol.multiplicity = tpl.multiplicity;
    mol.metadata.source_format = Some("results.json".into());
    mol.metadata.energy_hartree = Some(energy_ha);
    for (atom_tpl, &pos_bohr) in tpl.atoms.iter().zip(coords_bohr.iter()) {
        let mut atom = atom_tpl.clone();
        atom.position = [
            bohr_to_angstrom(pos_bohr[0]),
            bohr_to_angstrom(pos_bohr[1]),
            bohr_to_angstrom(pos_bohr[2]),
        ];
        mol.add_atom(atom);
    }
    rebond(&mut mol, 0.45);
    Some(mol)
}

impl OpenQcResultsData {
    /// Converts this typed `results.json` dataset into a `GaussianLogData` + multi-frame `MoleculeGroup`,
    /// preserving all geometries across Opt/Scan/IRC steps and atomic partial charges.
    #[must_use]
    pub fn to_gaussian_log_data(
        &self,
        name: &str,
        template_group: Option<&MoleculeGroup>,
    ) -> GaussianLogData {
        let template_mol = self
            .opt_final_molecule
            .as_ref()
            .or_else(|| template_group.and_then(|g| g.active()));

        let mut frames: Vec<Molecule> = Vec::new();
        if let Some(ref irc) = self.irc
            && !irc.points.is_empty()
        {
            for (idx, pt) in irc.points.iter().enumerate() {
                if let Some(m) = build_frame_from_bohr(
                    template_mol,
                    &pt.coords_bohr,
                    (idx + 1) as u64,
                    format!(
                        "{name} (IRC pt {}, s={:.3})",
                        pt.step_index, pt.reaction_coord_amu_sqrt_bohr
                    ),
                    pt.energy_ha,
                ) {
                    frames.push(m);
                }
            }
        } else if let Some(ref scan) = self.scan
            && !scan.points.is_empty()
        {
            for (idx, pt) in scan.points.iter().enumerate() {
                if let Some(m) = build_frame_from_bohr(
                    template_mol,
                    &pt.coords_bohr,
                    (idx + 1) as u64,
                    format!("{name} (Scan step {})", pt.step),
                    pt.energy_ha,
                ) {
                    frames.push(m);
                }
            }
        } else if !self.opt_steps.is_empty() {
            for (idx, st) in self.opt_steps.iter().enumerate() {
                if let Some(m) = build_frame_from_bohr(
                    template_mol,
                    &st.coords_bohr,
                    (idx + 1) as u64,
                    format!("{name} (Opt step {})", st.step),
                    st.energy_ha,
                ) {
                    frames.push(m);
                }
            }
        }

        if frames.is_empty() {
            if let Some(mut m) = template_mol.cloned() {
                m.title = name.to_string();
                m.metadata.source_format = Some("results.json".into());
                m.metadata.energy_hartree = Some(self.total_energy_ha);
                frames.push(m);
            } else {
                let mut m = Molecule::new(1, name);
                m.metadata.source_format = Some("results.json".into());
                m.metadata.energy_hartree = Some(self.total_energy_ha);
                frames.push(m);
            }
        }

        // Apply atomic charges onto all frames (Mulliken / ESP / NPA).
        for m in &mut frames {
            for (i, &q) in self.mulliken_charges.iter().enumerate() {
                if let Some(a) = m.atoms.get_mut(i) {
                    a.partial_charges.insert(ChargeModel::Mulliken, q);
                }
            }
            if let Some(ref esp) = self.esp_charges {
                for (i, &q) in esp.atomic_charges.iter().enumerate() {
                    if let Some(a) = m.atoms.get_mut(i) {
                        a.partial_charges.insert(ChargeModel::Esp, q);
                    }
                }
            }
            if let Some(ref nbo) = self.nbo {
                for atom_npa in &nbo.atom_populations {
                    if let Some(a) = m.atoms.get_mut(atom_npa.atom_index) {
                        a.partial_charges
                            .insert(ChargeModel::Nbo, atom_npa.natural_charge);
                    }
                }
            }
        }

        let mut group = MoleculeGroup::new(1, name, frames[0].clone());
        group.active_frame = frames.len().saturating_sub(1);
        group.frames = frames;

        let scf_energies_ha: Vec<f64> = if let Some(ref irc) = self.irc {
            irc.points.iter().map(|p| p.energy_ha).collect()
        } else if let Some(ref scan) = self.scan {
            scan.points.iter().map(|p| p.energy_ha).collect()
        } else if !self.opt_steps.is_empty() {
            self.opt_steps.iter().map(|s| s.energy_ha).collect()
        } else if !self.scf_cycles.is_empty() {
            self.scf_cycles.iter().map(|c| c.total_energy_ha).collect()
        } else {
            vec![self.total_energy_ha]
        };

        let optimization_steps: Vec<OptimizationStep> = self
            .opt_steps
            .iter()
            .map(|s| OptimizationStep {
                step_index: s.step,
                scf_energy_ha: Some(s.energy_ha),
                max_force: Some(s.max_force),
                rms_force: Some(s.rms_force),
            })
            .collect();

        let pes_scan_points: Vec<ScanPoint> = self
            .scan
            .as_ref()
            .map(|sc| {
                sc.points
                    .iter()
                    .map(|p| ScanPoint {
                        step: p.step,
                        coord_values: p.parameter_values_au.clone(),
                        scf_energy_ha: p.energy_ha,
                    })
                    .collect()
            })
            .unwrap_or_default();

        let anharmonic_fundamentals: Vec<AnharmonicBand> = self
            .anharmonic
            .iter()
            .map(|a| AnharmonicBand {
                mode_label: format!("Mode {}", a.mode_index + 1),
                harmonic_cm1: a.harmonic_cm1,
                anharmonic_cm1: a.anharmonic_cm1,
            })
            .collect();

        let dipole_debye = self.dipole_au.map(|d| {
            [
                d[0] * 2.541_746_473,
                d[1] * 2.541_746_473,
                d[2] * 2.541_746_473,
            ]
        });

        GaussianLogData {
            route: Some(self.job_summary.clone()),
            normal_termination: true,
            group,
            scf_energies_ha,
            optimization_steps,
            pes_scan_points,
            normal_modes: self.freq_modes.clone(),
            anharmonic_fundamentals,
            nmr_shieldings: self.nmr_shieldings.clone(),
            excited_states: self.excited_states.clone(),
            ord_rotations: Vec::new(),
            pcm_summary: None,
            point_group: self.point_group.clone(),
            dipole_debye,
            dipole_total_debye: self.dipole_total_debye,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_or_wrong_schema_version() {
        let missing = r#"{"job":{"summary":"x","n_cycles":1,"engine_version":"0.2.43"},"energy":{"total_energy_ha":-1.0},"payload":{}}"#;
        assert!(matches!(
            parse_results_json_str(missing, "test"),
            Err(ResultsJsonError::MissingSchemaVersion)
        ));

        let future = r#"{"schema_version":99,"job":{"summary":"x","n_cycles":1,"engine_version":"9.9.9"},"energy":{"total_energy_ha":-1.0},"payload":{}}"#;
        let err = parse_results_json_str(future, "test").unwrap_err();
        assert!(matches!(
            err,
            ResultsJsonError::UnsupportedSchemaVersion {
                found: 99,
                supported: 1
            }
        ));
        assert!(err.to_string().contains("supported versions: 1, 2"));
    }

    #[test]
    fn parses_schema_v2_qcschema_nmr_tensors_tms_and_symmetry() {
        let v2_json = r#"{
            "schema_version": 2,
            "driver": "properties",
            "provenance": {"version": "0.2.46"},
            "return_result": -75.0123,
            "molecule": {
                "symbols": ["O", "H", "H"],
                "geometry": [0.0, 0.0, 0.22, 0.0, 1.43, -0.89, 0.0, -1.43, -0.89],
                "molecular_charge": 0,
                "molecular_multiplicity": 1,
                "point_group": "C2v"
            },
            "properties": {
                "calcinfo_nbasis": 7,
                "calcinfo_nalpha": 5,
                "calcinfo_nbeta": 5,
                "nmr": {
                    "is_giao": true,
                    "tms_references": {"H": 31.7, "O": 287.5},
                    "atom_shieldings": [
                        {
                            "atom_index": 0,
                            "symbol": "O",
                            "isotropic_ppm": 325.0,
                            "anisotropy_ppm": 42.0,
                            "eigenvalues_ppm": [300.0, 320.0, 355.0],
                            "tensor_ppm": [300.0, 0.0, 0.0, 0.0, 320.0, 0.0, 0.0, 0.0, 355.0]
                        },
                        {
                            "atom_index": 1,
                            "symbol": "H",
                            "isotropic_ppm": 30.2,
                            "anisotropy_ppm": 9.5
                        }
                    ]
                }
            },
            "wavefunction": {
                "scf_eigenvalues_a": [-20.5, -1.3, -0.7, -0.5, -0.4, 0.2, 0.5],
                "scf_irreps_a": ["1a1", "2a1", "1b2", "3a1", "1b1", "4a1", "2b2"]
            },
            "extras": {
                "molden_file": "water.molden",
                "cube_files": ["water_homo.cub"]
            }
        }"#;
        let parsed = parse_results_json_str(v2_json, "water_v2").unwrap();
        assert_eq!(parsed.schema_version, 2);
        assert_eq!(parsed.point_group.as_deref(), Some("C2v"));
        assert_eq!(parsed.nmr_is_giao, Some(true));
        assert_eq!(parsed.nmr_tms_references.len(), 2);
        assert_eq!(parsed.nmr_shieldings[0].tensor_ppm.unwrap()[0], 300.0);
        assert_eq!(
            parsed.orbitals.as_ref().unwrap().alpha_irreps,
            vec!["1a1", "2a1", "1b2", "3a1", "1b1", "4a1", "2b2"]
        );
        assert_eq!(parsed.molden_file.as_deref(), Some("water.molden"));
        assert_eq!(parsed.cube_files, vec!["water_homo.cub"]);
    }

    #[test]
    fn parses_real_freq_opt_scan_irc_schema_v1_payloads() {
        let opt_json = r#"{
            "schema_version": 1,
            "job": {"summary": "Opt converged", "n_cycles": 2, "engine_version": "0.2.43"},
            "energy": {"total_energy_ha": -74.9659},
            "payload": {
                "job": "Opt",
                "converged": true,
                "final_molecule": {
                    "name": "H2O", "charge": 0, "multiplicity": 1,
                    "atoms": [
                        {"element": {"atomic_number": 8, "symbol": "O"}, "position_bohr": [0.0, 0.0, 0.2]},
                        {"element": {"atomic_number": 1, "symbol": "H"}, "position_bohr": [0.0, 1.4, -0.9]},
                        {"element": {"atomic_number": 1, "symbol": "H"}, "position_bohr": [0.0, -1.4, -0.9]}
                    ]
                },
                "steps": [
                    {"step": 1, "energy_ha": -74.964, "max_force": 0.04, "rms_force": 0.02, "converged": false, "coords_bohr": [[0.0,0.0,0.2],[0.0,1.4,-0.9],[0.0,-1.4,-0.9]]},
                    {"step": 2, "energy_ha": -74.9659, "max_force": 0.0001, "rms_force": 0.00005, "converged": true, "coords_bohr": [[0.0,0.0,0.22],[0.0,1.43,-0.91],[0.0,-1.43,-0.91]]}
                ]
            },
            "telemetry": {"cost_basis": {"wall_hours": 0.001}, "energy": {"cpu_power_source": "ESTIMATED"}}
        }"#;
        let parsed = parse_results_json_str(opt_json, "water_opt").unwrap();
        assert_eq!(parsed.schema_version, 1);
        assert_eq!(parsed.opt_steps.len(), 2);
        assert!(
            parsed
                .embedded_telemetry
                .as_ref()
                .unwrap()
                .cpu_power_is_estimated()
        );
        let log_equiv = parsed.to_gaussian_log_data("water_opt", None);
        assert_eq!(log_equiv.group.frames.len(), 2);
        assert_eq!(log_equiv.optimization_steps.len(), 2);
        assert!((log_equiv.optimization_steps[0].scf_energy_ha.unwrap() - (-74.964)).abs() < 1e-9);
    }
}
