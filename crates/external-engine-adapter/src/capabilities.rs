//! Capability-driven discovery for OpenQC (`openqc --capabilities` / `openqc capabilities --json`)
//! with element-coverage filtering, optional library status, functional validation, and legacy fallback.

use molecule_model::Molecule;
use preferences::ExternalEnginePreferences;
use serde::{Deserialize, Serialize};

use crate::{OPENQC_SMD_SOLVENTS, OpenQcDispersionStatus, hidden_command, openqc_cli_exe};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CapabilityState {
    #[default]
    Supported,
    Experimental,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityItem {
    pub name: String,
    pub state: CapabilityState,
    pub reason: Option<String>,
    pub supported_elements: Option<Vec<u8>>,
    pub max_z: Option<u8>,
}

impl CapabilityItem {
    #[must_use]
    pub fn supported(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            state: CapabilityState::Supported,
            reason: None,
            supported_elements: None,
            max_z: None,
        }
    }

    #[must_use]
    pub fn experimental(name: impl Into<String>, reason: Option<String>) -> Self {
        Self {
            name: name.into(),
            state: CapabilityState::Experimental,
            reason,
            supported_elements: None,
            max_z: None,
        }
    }

    #[must_use]
    pub fn unsupported(name: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            state: CapabilityState::Unsupported,
            reason: Some(reason.into()),
            supported_elements: None,
            max_z: None,
        }
    }

    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.state != CapabilityState::Unsupported
    }

    #[must_use]
    pub fn is_experimental(&self) -> bool {
        self.state == CapabilityState::Experimental
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionalLibStatus {
    pub name: String,
    pub available: bool,
    pub version: Option<String>,
    pub library_path: Option<String>,
    pub install_hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FunctionalValidation {
    BuiltIn { experimental: bool },
    LibxcValid { canonical: String },
    Unsupported { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenQcCapabilities {
    pub is_legacy_fallback: bool,
    pub source_command: String,
    pub version: String,
    pub protocol_version: Option<String>,
    pub schema_versions: Vec<u32>,
    pub methods: Vec<CapabilityItem>,
    pub functionals: Vec<CapabilityItem>,
    pub basis_sets: Vec<CapabilityItem>,
    pub dispersion_models: Vec<CapabilityItem>,
    pub solvation_models: Vec<CapabilityItem>,
    pub solvents: Vec<CapabilityItem>,
    pub density_fitting_modes: Vec<CapabilityItem>,
    pub features: Vec<CapabilityItem>,
    pub nmr_supported: bool,
    pub nmr_giao_supported: bool,
    pub nmr_giao_state: CapabilityState,
    pub nmr_dft_supported: bool,
    pub nmr_reason: Option<String>,
    pub symmetry_supported: bool,
    pub symmetry_state: CapabilityState,
    pub symmetry_modes: Vec<String>,
    pub libxc_supported: bool,
    pub libxc_functionals: Vec<String>,
    pub libxc_reason: Option<String>,
    pub optional_libs: Vec<OptionalLibStatus>,
}

const KNOWN_OPENQC_EXPERIMENTAL: &[&str] = &[
    "ccsd(t)",
    "casscf",
    "smd",
    "freq=anharmonic",
    "anharmonic",
    "freq=raman",
    "raman",
    "irc",
    "opt=qst2",
    "opt=qst3",
    "qst2",
    "qst3",
    "ecp",
    "genecp",
    "cis",
    "td-dft",
    "nmr",
    "pop=nbo",
    "nbo",
];

fn is_known_dft_token(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "svwn5"
            | "pbe"
            | "pbepbe"
            | "blyp"
            | "b3lyp"
            | "b3lyp5"
            | "pbe0"
            | "tpss"
            | "m06-2x"
            | "m062x"
            | "wb97x-d"
            | "wb97xd"
            | "apfd"
            | "cam-b3lyp"
            | "b97d"
            | "scan"
    )
}

fn default_experimental_reason(name: &str) -> Option<String> {
    let low = name.trim().to_ascii_lowercase();
    KNOWN_OPENQC_EXPERIMENTAL
        .contains(&low.as_str())
        .then(|| format!("{name} is marked experimental in OpenQC"))
}

fn default_basis_max_z(basis: &str) -> Option<u8> {
    let k = basis.trim().to_ascii_lowercase().replace(' ', "");
    if k.starts_with("sto-3g") || k == "sto3g" {
        Some(53) // H - I (OpenQC BSE table)
    } else if k.starts_with("3-21g") || k == "321g" {
        Some(55) // H - Cs
    } else if k.starts_with("4-31g") || k == "431g" {
        Some(18) // H - Ar
    } else if k.starts_with("6-31")
        || k.starts_with("631")
        || k.starts_with("cc-p")
        || k.starts_with("aug-cc-")
    {
        Some(36) // H - Kr
    } else if k.starts_with("def2") {
        Some(86) // H - Rn
    } else if k == "lanl2dz" || k == "sdd" {
        Some(94) // H - Pu (with ECP)
    } else {
        None
    }
}

fn parse_cap_entry(val: &serde_json::Value) -> Option<CapabilityItem> {
    if let Some(s) = val.as_str() {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }
        let reason = default_experimental_reason(trimmed);
        let state = if reason.is_some() {
            CapabilityState::Experimental
        } else {
            CapabilityState::Supported
        };
        return Some(CapabilityItem {
            name: trimmed.to_string(),
            state,
            reason,
            supported_elements: None,
            max_z: default_basis_max_z(trimmed),
        });
    }
    let obj = val.as_object()?;
    let name = obj
        .get("name")
        .or_else(|| obj.get("id"))
        .and_then(|v| v.as_str())?
        .trim()
        .to_string();
    if name.is_empty() {
        return None;
    }
    let status_str = obj
        .get("status")
        .and_then(|v| v.as_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let explicit_supported = obj.get("supported").and_then(|v| v.as_bool());
    let explicit_exp = obj.get("experimental").and_then(|v| v.as_bool());
    let reason = obj
        .get("reason")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| default_experimental_reason(&name));
    let state = if explicit_supported == Some(false)
        || status_str == "unsupported"
        || status_str == "disabled"
    {
        CapabilityState::Unsupported
    } else if explicit_exp == Some(true)
        || status_str == "experimental"
        || reason.is_some()
            && explicit_exp.is_none()
            && default_experimental_reason(&name).is_some()
    {
        CapabilityState::Experimental
    } else {
        CapabilityState::Supported
    };
    let supported_elements = obj
        .get("supported_elements")
        .or_else(|| obj.get("elements"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|n| n.as_u64().and_then(|z| u8::try_from(z).ok()))
                .collect::<Vec<u8>>()
        })
        .filter(|v| !v.is_empty());
    let max_z = obj
        .get("max_z")
        .and_then(|v| v.as_u64())
        .and_then(|z| u8::try_from(z).ok())
        .or_else(|| default_basis_max_z(&name));

    Some(CapabilityItem {
        name,
        state,
        reason,
        supported_elements,
        max_z,
    })
}

fn parse_cap_array(val: Option<&serde_json::Value>) -> Vec<CapabilityItem> {
    val.and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(parse_cap_entry).collect())
        .unwrap_or_default()
}

fn find_lib_obj<'a>(
    root: &'a serde_json::Value,
    keys: &[&str],
) -> Option<&'a serde_json::Map<String, serde_json::Value>> {
    for container_key in ["optional_libraries", "libraries"] {
        if let Some(map) = root.get(container_key).and_then(|v| v.as_object()) {
            for k in keys {
                if let Some(obj) = map.get(*k).and_then(|v| v.as_object()) {
                    return Some(obj);
                }
            }
        }
    }
    None
}

fn extract_lib_status(
    root: &serde_json::Value,
    display_name: &str,
    keys: &[&str],
    default_hint: &str,
    d3_probe: Option<&OpenQcDispersionStatus>,
) -> OptionalLibStatus {
    if let Some(obj) = find_lib_obj(root, keys) {
        let available = obj
            .get("available")
            .or_else(|| obj.get("found"))
            .or_else(|| obj.get("loaded"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let version = obj
            .get("version")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let library_path = obj
            .get("path")
            .or_else(|| obj.get("library_path"))
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let install_hint = obj
            .get("install_hint")
            .or_else(|| obj.get("hint"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| default_hint.to_string());
        return OptionalLibStatus {
            name: display_name.to_string(),
            available,
            version,
            library_path,
            install_hint,
        };
    }

    if display_name == "s-dftd3"
        && let Some(d3) = d3_probe
    {
        let version = d3.status_lines.iter().find_map(|l| {
            l.trim()
                .strip_prefix("Library version:")
                .map(|s| s.trim().to_string())
        });
        return OptionalLibStatus {
            name: "s-dftd3".into(),
            available: d3.found,
            version,
            library_path: d3.library_path.clone(),
            install_hint: default_hint.to_string(),
        };
    }

    OptionalLibStatus {
        name: display_name.to_string(),
        available: false,
        version: None,
        library_path: None,
        install_hint: default_hint.to_string(),
    }
}

impl OpenQcCapabilities {
    /// Static fallback capability set when `openqc` is older than 0.2.45 or unavailable.
    #[must_use]
    pub fn fallback_static() -> Self {
        let functionals = [
            "B3LYP", "wB97X-D", "M06-2X", "PBE", "PBE0", "BLYP", "TPSS", "SVWN5",
        ]
        .into_iter()
        .map(CapabilityItem::supported)
        .collect();
        let methods = [
            CapabilityItem::supported("HF"),
            CapabilityItem::supported("RHF"),
            CapabilityItem::supported("UHF"),
            CapabilityItem::supported("ROHF"),
            CapabilityItem::supported("DFT"),
            CapabilityItem::supported("MP2"),
            CapabilityItem::experimental(
                "CCSD(T)",
                Some("CCSD(T) is experimental in OpenQC".into()),
            ),
        ]
        .into_iter()
        .collect();
        let basis_sets = [
            "STO-3G",
            "3-21G",
            "6-31G",
            "6-31G(d)",
            "6-31G(d,p)",
            "def2-SVP",
            "def2-TZVP",
            "LANL2DZ",
        ]
        .into_iter()
        .filter_map(|b| parse_cap_entry(&serde_json::Value::String(b.into())))
        .collect();
        let solvation_models = vec![
            CapabilityItem::supported("CPCM"),
            CapabilityItem::supported("IEFPCM"),
            CapabilityItem::supported("COSMO"),
            CapabilityItem::experimental("SMD", Some("SMD is experimental in OpenQC".into())),
            CapabilityItem::unsupported("Onsager", "Onsager is not supported in OpenQC"),
        ];
        let solvents = OPENQC_SMD_SOLVENTS
            .iter()
            .map(|s| CapabilityItem::supported(*s))
            .collect();
        let dispersion_models = vec![
            CapabilityItem::unsupported("D3(0)", "Requires OpenQC capabilities and s-dftd3"),
            CapabilityItem::unsupported("D3(BJ)", "Requires OpenQC capabilities and s-dftd3"),
            CapabilityItem::unsupported("D4", "s-dftd4 is not reported by this OpenQC build"),
        ];
        Self {
            is_legacy_fallback: true,
            source_command: "fallback-static".into(),
            version: "unknown".into(),
            protocol_version: None,
            schema_versions: vec![1],
            methods,
            functionals,
            basis_sets,
            dispersion_models,
            solvation_models,
            solvents,
            density_fitting_modes: Vec::new(),
            features: Vec::new(),
            nmr_supported: true,
            nmr_giao_supported: true,
            nmr_giao_state: CapabilityState::Experimental,
            nmr_dft_supported: false,
            nmr_reason: Some("RHF NMR only in legacy fallback mode".into()),
            symmetry_supported: true,
            symmetry_state: CapabilityState::Supported,
            symmetry_modes: vec!["Symm".into(), "NoSymm".into()],
            libxc_supported: false,
            libxc_functionals: Vec::new(),
            libxc_reason: Some("libxc status not exposed by older OpenQC builds".into()),
            optional_libs: vec![
                OptionalLibStatus {
                    name: "s-dftd3".into(),
                    available: false,
                    version: None,
                    library_path: None,
                    install_hint: "Install s-dftd3 and set OPENQC_DFTD3_LIB in Settings -> External Engines.".into(),
                },
                OptionalLibStatus {
                    name: "libxc".into(),
                    available: false,
                    version: None,
                    library_path: None,
                    install_hint: "Build/install OpenQC with libxc support to enable custom libxc functionals.".into(),
                },
                OptionalLibStatus {
                    name: "s-dftd4".into(),
                    available: false,
                    version: None,
                    library_path: None,
                    install_hint: "Install s-dftd4 alongside OpenQC when D4 dispersion is supported.".into(),
                },
            ],
        }
    }

    /// Parses `openqc --capabilities` or `openqc capabilities --json` JSON payload.
    pub fn from_json_str(
        raw: &str,
        source_command: &str,
        d3_probe: Option<&OpenQcDispersionStatus>,
    ) -> Result<Self, String> {
        let root: serde_json::Value = serde_json::from_str(raw.trim())
            .map_err(|e| format!("invalid capabilities JSON: {e}"))?;
        let obj = root
            .as_object()
            .ok_or_else(|| "capabilities JSON root must be an object".to_string())?;

        let version = obj
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        let protocol_version = obj
            .get("protocol_version")
            .and_then(|v| v.as_str())
            .map(str::to_string);

        let mut schema_versions: Vec<u32> = obj
            .get("schema_versions")
            .or_else(|| obj.get("results_schema_versions"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|n| n.as_u64().and_then(|x| u32::try_from(x).ok()))
                    .collect()
            })
            .unwrap_or_default();
        if schema_versions.is_empty() {
            schema_versions.push(1);
        }

        let raw_methods = parse_cap_array(obj.get("methods"));
        let explicit_funcs = parse_cap_array(obj.get("functionals"));

        let mut methods = Vec::new();
        let mut functionals = explicit_funcs;
        for m in raw_methods {
            if is_known_dft_token(&m.name)
                && functionals
                    .iter()
                    .all(|f| !f.name.eq_ignore_ascii_case(&m.name))
            {
                functionals.push(m.clone());
            } else {
                methods.push(m);
            }
        }
        if methods.iter().all(|m| !m.name.eq_ignore_ascii_case("DFT")) && !functionals.is_empty() {
            methods.push(CapabilityItem::supported("DFT"));
        }

        let basis_sets = parse_cap_array(obj.get("basis_sets"));
        let features = parse_cap_array(obj.get("features"));

        let mut optional_libs = Vec::new();
        let d3_status = extract_lib_status(
            &root,
            "s-dftd3",
            &["s-dftd3", "s_dftd3", "dftd3"],
            "Install s-dftd3 (conda-forge `s-dftd3` or shared library) and set OPENQC_DFTD3_LIB.",
            d3_probe,
        );
        let libxc_status = extract_lib_status(
            &root,
            "libxc",
            &["libxc"],
            "Install libxc and build OpenQC with libxc enabled for arbitrary functionals.",
            None,
        );
        let d4_status = extract_lib_status(
            &root,
            "s-dftd4",
            &["s-dftd4", "s_dftd4", "dftd4"],
            "Install s-dftd4 (`dftd4`) shared library when OpenQC adds D4 dispersion support.",
            None,
        );
        optional_libs.push(d3_status.clone());
        optional_libs.push(libxc_status.clone());
        optional_libs.push(d4_status.clone());

        let mut dispersion_models = parse_cap_array(
            obj.get("dispersion")
                .or_else(|| obj.get("dispersion_models")),
        );
        if dispersion_models.is_empty() {
            let d3_state = if d3_status.available {
                CapabilityState::Supported
            } else {
                CapabilityState::Unsupported
            };
            let d3_reason = (!d3_status.available).then(|| {
                d3_probe
                    .map(|d| d.tooltip.clone())
                    .unwrap_or_else(|| d3_status.install_hint.clone())
            });
            dispersion_models.push(CapabilityItem {
                name: "D3(BJ)".into(),
                state: d3_state,
                reason: d3_reason.clone(),
                supported_elements: None,
                max_z: None,
            });
            dispersion_models.push(CapabilityItem {
                name: "D3(0)".into(),
                state: d3_state,
                reason: d3_reason,
                supported_elements: None,
                max_z: None,
            });
            if d4_status.available {
                dispersion_models.push(CapabilityItem::supported("D4"));
            }
        }

        let mut solvation_models = parse_cap_array(
            obj.get("solvation_models")
                .or_else(|| obj.get("solvation").and_then(|s| s.get("models"))),
        );
        if solvation_models.is_empty() {
            for candidate in ["CPCM", "IEFPCM", "COSMO", "SMD"] {
                if let Some(f) = features
                    .iter()
                    .find(|item| item.name.eq_ignore_ascii_case(candidate))
                {
                    solvation_models.push(f.clone());
                }
            }
            solvation_models.push(CapabilityItem::unsupported(
                "Onsager",
                "Onsager is not supported in OpenQC",
            ));
        }

        let mut solvents = parse_cap_array(
            obj.get("solvents")
                .or_else(|| obj.get("solvation").and_then(|s| s.get("solvents"))),
        );
        if solvents.is_empty() {
            solvents = OPENQC_SMD_SOLVENTS
                .iter()
                .map(|s| CapabilityItem::supported(*s))
                .collect();
        }

        let mut density_fitting_modes = parse_cap_array(
            obj.get("density_fitting")
                .or_else(|| obj.get("density_fitting_modes")),
        );
        if density_fitting_modes.is_empty() {
            for f in &features {
                let low = f.name.to_ascii_lowercase();
                if low.contains("densityfit")
                    || low.contains("density_fit")
                    || low == "ri-j"
                    || low == "ri-jk"
                    || low == "df"
                {
                    density_fitting_modes.push(f.clone());
                }
            }
        }

        let nmr_obj = obj.get("nmr").and_then(|v| v.as_object());
        let nmr_feat = features.iter().find(|f| {
            f.name.eq_ignore_ascii_case("NMR") || f.name.eq_ignore_ascii_case("NMR=GIAO")
        });
        let nmr_supported = nmr_obj
            .and_then(|o| o.get("supported").and_then(|v| v.as_bool()))
            .unwrap_or_else(|| nmr_feat.is_some_and(CapabilityItem::is_enabled));
        let nmr_giao_supported = nmr_obj
            .and_then(|o| o.get("giao").and_then(|v| v.as_bool()))
            .unwrap_or(nmr_supported);
        let nmr_dft_supported = nmr_obj
            .and_then(|o| o.get("dft").and_then(|v| v.as_bool()))
            .unwrap_or(false);
        let nmr_giao_state = if !nmr_giao_supported {
            CapabilityState::Unsupported
        } else if nmr_obj
            .and_then(|o| o.get("experimental").and_then(|v| v.as_bool()))
            .unwrap_or_else(|| nmr_feat.is_some_and(CapabilityItem::is_experimental))
        {
            CapabilityState::Experimental
        } else {
            CapabilityState::Supported
        };
        let nmr_reason = nmr_obj
            .and_then(|o| o.get("reason").and_then(|v| v.as_str()))
            .map(str::to_string)
            .or_else(|| nmr_feat.and_then(|f| f.reason.clone()));

        let symm_obj = obj.get("symmetry").and_then(|v| v.as_object());
        let symmetry_supported = symm_obj
            .and_then(|o| o.get("supported").and_then(|v| v.as_bool()))
            .unwrap_or(true);
        let symmetry_state = if !symmetry_supported {
            CapabilityState::Unsupported
        } else if symm_obj
            .and_then(|o| o.get("experimental").and_then(|v| v.as_bool()))
            .unwrap_or(false)
        {
            CapabilityState::Experimental
        } else {
            CapabilityState::Supported
        };
        let mut symmetry_modes: Vec<String> = symm_obj
            .and_then(|o| o.get("modes").and_then(|v| v.as_array()))
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if symmetry_modes.is_empty() && symmetry_supported {
            symmetry_modes = vec!["Auto Symmetry".into(), "NoSymm".into()];
        }

        let libxc_obj = obj
            .get("libxc")
            .and_then(|v| v.as_object())
            .or_else(|| find_lib_obj(&root, &["libxc"]));
        let libxc_supported = libxc_obj
            .and_then(|o| {
                o.get("available")
                    .or_else(|| o.get("supported"))
                    .and_then(|v| v.as_bool())
            })
            .unwrap_or(libxc_status.available);
        let libxc_functionals: Vec<String> = libxc_obj
            .and_then(|o| o.get("functionals").and_then(|v| v.as_array()))
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let libxc_reason = libxc_obj
            .and_then(|o| o.get("reason").and_then(|v| v.as_str()))
            .map(str::to_string)
            .or_else(|| (!libxc_supported).then(|| libxc_status.install_hint.clone()));

        Ok(Self {
            is_legacy_fallback: false,
            source_command: source_command.to_string(),
            version,
            protocol_version,
            schema_versions,
            methods,
            functionals,
            basis_sets,
            dispersion_models,
            solvation_models,
            solvents,
            density_fitting_modes,
            features,
            nmr_supported,
            nmr_giao_supported,
            nmr_giao_state,
            nmr_dft_supported,
            nmr_reason,
            symmetry_supported,
            symmetry_state,
            symmetry_modes,
            libxc_supported,
            libxc_functionals,
            libxc_reason,
            optional_libs,
        })
    }

    /// Checks whether a basis set covers all elements in `mol`.
    /// Returns `Ok(())` when supported, or `Err(reason)` when any element is unsupported.
    pub fn check_basis_for_molecule(&self, basis_name: &str, mol: &Molecule) -> Result<(), String> {
        let item = self
            .basis_sets
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(basis_name.trim()));
        if let Some(cap) = item
            && cap.state == CapabilityState::Unsupported
        {
            return Err(cap
                .reason
                .clone()
                .unwrap_or_else(|| format!("{basis_name} is marked unsupported by OpenQC")));
        }
        let explicit_elems = item.and_then(|b| b.supported_elements.as_ref());
        let max_z = item
            .and_then(|b| b.max_z)
            .or_else(|| default_basis_max_z(basis_name));

        let mut missing: Vec<String> = Vec::new();
        for atom in &mol.atoms {
            let z = atom.kind.element().atomic_number();
            if z == 0 {
                continue;
            }
            let sym = atom.kind.symbol();
            let covered = if let Some(elems) = explicit_elems {
                elems.contains(&z)
            } else if let Some(limit) = max_z {
                z <= limit
            } else {
                true
            };
            if !covered {
                let tag = format!("{sym} (Z={z})");
                if !missing.contains(&tag) {
                    missing.push(tag);
                }
            }
        }
        if missing.is_empty() {
            Ok(())
        } else {
            let cap_note = max_z.map(|m| format!(" (max Z={m})")).unwrap_or_default();
            Err(format!(
                "{basis_name}{cap_note} does not cover element(s): {}",
                missing.join(", ")
            ))
        }
    }

    /// Validates a free-text functional or `libxc:` functional expression against capabilities.
    #[must_use]
    pub fn validate_functional(&self, raw: &str) -> FunctionalValidation {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return FunctionalValidation::Unsupported {
                reason: "Functional name cannot be empty".into(),
            };
        }
        if let Some(cap) = self
            .functionals
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(trimmed))
        {
            return match cap.state {
                CapabilityState::Unsupported => FunctionalValidation::Unsupported {
                    reason: cap
                        .reason
                        .clone()
                        .unwrap_or_else(|| format!("{trimmed} is unsupported")),
                },
                CapabilityState::Experimental => {
                    FunctionalValidation::BuiltIn { experimental: true }
                }
                CapabilityState::Supported => FunctionalValidation::BuiltIn {
                    experimental: false,
                },
            };
        }
        // Normalize Gaussian shorthand like PBEPBE -> PBE, M062X -> M06-2X, wB97XD -> wB97X-D
        let alias = match trimmed.to_ascii_lowercase().as_str() {
            "pbepbe" => Some("PBE"),
            "m062x" => Some("M06-2X"),
            "wb97xd" => Some("wB97X-D"),
            "b3lyp5" => Some("B3LYP5"),
            _ => None,
        };
        if let Some(ali) = alias
            && let Some(cap) = self
                .functionals
                .iter()
                .find(|f| f.name.eq_ignore_ascii_case(ali))
        {
            return FunctionalValidation::BuiltIn {
                experimental: cap.is_experimental(),
            };
        }

        let stripped = trimmed
            .strip_prefix("libxc:")
            .or_else(|| trimmed.strip_prefix("LIBXC:"))
            .unwrap_or(trimmed);
        if self.libxc_supported {
            if self.libxc_functionals.is_empty()
                || self
                    .libxc_functionals
                    .iter()
                    .any(|f| f.eq_ignore_ascii_case(stripped))
            {
                return FunctionalValidation::LibxcValid {
                    canonical: format!("libxc:{stripped}"),
                };
            }
            return FunctionalValidation::Unsupported {
                reason: format!("libxc functional '{stripped}' is not listed by OpenQC"),
            };
        }

        FunctionalValidation::Unsupported {
            reason: self.libxc_reason.clone().unwrap_or_else(|| {
                format!("Functional '{trimmed}' is not built in and libxc is unavailable in OpenQC")
            }),
        }
    }
}

/// Probes `openqc --capabilities` first, falling back to `openqc capabilities --json`,
/// and finally `OpenQcCapabilities::fallback_static()` if unsupported or missing.
#[must_use]
pub fn probe_openqc_capabilities(
    cfg: &ExternalEnginePreferences,
    d3_probe: Option<&OpenQcDispersionStatus>,
) -> OpenQcCapabilities {
    let Ok(exe) = openqc_cli_exe(cfg) else {
        return OpenQcCapabilities::fallback_static();
    };
    for (args, src) in [
        (&["--capabilities"][..], "--capabilities"),
        (&["capabilities", "--json"][..], "capabilities --json"),
    ] {
        if let Ok(out) = hidden_command(&exe).args(args).output()
            && out.status.success()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Ok(caps) = OpenQcCapabilities::from_json_str(&text, src, d3_probe) {
                return caps;
            }
        }
    }
    let mut fb = OpenQcCapabilities::fallback_static();
    if let Some(d3) = d3_probe {
        for lib in &mut fb.optional_libs {
            if lib.name == "s-dftd3" {
                lib.available = d3.found;
                lib.library_path = d3.library_path.clone();
            }
        }
    }
    fb
}

#[cfg(test)]
mod tests {
    use super::*;
    use molecule_core::Element;
    use molecule_model::{Atom, Molecule};

    #[test]
    fn parses_openqc_capabilities_and_filters_basis_by_element_and_validates_libxc() {
        let json = r#"{
            "engine": "OpenQC",
            "version": "0.2.46",
            "protocol_version": "1.0",
            "schema_versions": [1, 2],
            "methods": ["HF", "DFT", {"name": "CCSD(T)", "experimental": true}],
            "functionals": ["B3LYP", "PBE", {"name": "SCAN", "status": "experimental", "reason": "meta-GGA beta"}],
            "basis_sets": [
                {"name": "STO-3G", "max_z": 53},
                {"name": "6-31G(d)", "max_z": 36},
                {"name": "def2-SVP", "max_z": 86}
            ],
            "features": ["SP", "Opt", "Freq", "NMR", "CPCM", "SMD"],
            "dispersion": [
                {"name": "D3(BJ)", "supported": true},
                {"name": "D4", "supported": false, "reason": "Install s-dftd4"}
            ],
            "density_fitting": ["RI-J", "RI-JK"],
            "optional_libraries": {
                "s-dftd3": {"available": true, "version": "1.2.1"},
                "libxc": {"available": true, "functionals": ["HYB_GGA_XC_B3LYP"]},
                "s-dftd4": {"available": false, "install_hint": "Install dftd4"}
            },
            "nmr": {"supported": true, "giao": true, "dft": false},
            "symmetry": {"supported": true, "modes": ["Auto", "NoSymm"]}
        }"#;
        let caps = OpenQcCapabilities::from_json_str(json, "--capabilities", None).unwrap();
        assert!(!caps.is_legacy_fallback);
        assert_eq!(caps.schema_versions, vec![1, 2]);
        assert!(caps.libxc_supported);
        assert_eq!(caps.density_fitting_modes.len(), 2);

        let mut pd = Molecule::new(1, "PdH2");
        pd.add_atom(Atom::new(Element(46), [0.0, 0.0, 0.0]));
        pd.add_atom(Atom::new(Element::H, [1.5, 0.0, 0.0]));
        assert!(caps.check_basis_for_molecule("def2-SVP", &pd).is_ok());
        let err = caps.check_basis_for_molecule("6-31G(d)", &pd).unwrap_err();
        assert!(err.contains("Pd"));

        assert!(matches!(
            caps.validate_functional("B3LYP"),
            FunctionalValidation::BuiltIn {
                experimental: false
            }
        ));
        assert!(matches!(
            caps.validate_functional("SCAN"),
            FunctionalValidation::BuiltIn { experimental: true }
        ));
        assert!(matches!(
            caps.validate_functional("libxc:HYB_GGA_XC_B3LYP"),
            FunctionalValidation::LibxcValid { .. }
        ));
        assert!(matches!(
            caps.validate_functional("libxc:NON_EXISTENT"),
            FunctionalValidation::Unsupported { .. }
        ));
    }
}
