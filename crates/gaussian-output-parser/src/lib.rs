#![forbid(unsafe_code)]
//! Streaming parsers for Gaussian `.fchk` formatted checkpoints and `.log` / `.out` / `.log.gz` files.

pub mod esp;
pub mod fchk;
pub mod log;
pub mod molden;
pub mod orca;
pub mod results_json;

pub use esp::{EspFileData, EspGridPoint, parse_esp_file, parse_esp_reader};
pub use fchk::{FchkData, parse_fchk, parse_fchk_file};
pub use log::{
    AnharmonicBand, ElectronicTransition, GaussianLogData, NmrShielding, NormalMode,
    OptimizationStep, OrdRotation, PcmSummary, ScanPoint, parse_log_file, parse_log_reader,
};
pub use molden::{MoldenData, MoldenError, parse_molden_file, parse_molden_str};
pub use results_json::{
    OpenQcResultsData, OpenQcTelemetryData, ResultsAnharmonicMode, ResultsCostBasis,
    ResultsEspCharges, ResultsIrcData, ResultsIrcPoint, ResultsJsonError, ResultsNboAnalysis,
    ResultsNpaAtom, ResultsOptStep, ResultsOrbitals, ResultsRamanMode, ResultsScanData,
    ResultsScanPoint, ResultsScfCycle, ResultsThermochemistry, SUPPORTED_RESULTS_SCHEMA_VERSION,
    SUPPORTED_RESULTS_SCHEMA_VERSIONS, parse_results_json_file, parse_results_json_str,
    parse_telemetry_json_file, parse_telemetry_json_str,
};
