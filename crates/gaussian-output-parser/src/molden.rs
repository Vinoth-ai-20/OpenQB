//! Pure-Rust Molden (`.molden` / `.molden.input`) parser for molecular orbitals,
//! symmetry irreps, and contracted Gaussian basis shells (`FchkData` compatible).

use std::fs;
use std::path::Path;

use molecule_core::{Element, angstrom_to_bohr, bohr_to_angstrom};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::fchk::FchkData;

#[derive(Debug, Error)]
pub enum MoldenError {
    #[error("I/O error reading Molden file: {0}")]
    Io(#[from] std::io::Error),
    #[error("malformed Molden file: {0}")]
    Malformed(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoldenData {
    pub title: String,
    pub point_group: Option<String>,
    pub alpha_irreps: Vec<String>,
    pub beta_irreps: Vec<String>,
    pub fchk_equiv: FchkData,
}

#[derive(Clone)]
struct MoldenOrbitalRecord {
    sym: String,
    ene: f64,
    spin_beta: bool,
    occup: f64,
    coeffs: Vec<f64>,
}

pub fn parse_molden_file(path: &Path) -> Result<MoldenData, MoldenError> {
    let text = fs::read_to_string(path)?;
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Molden")
        .to_string();
    parse_molden_str(&text, title)
}

pub fn parse_molden_str(text: &str, title: impl Into<String>) -> Result<MoldenData, MoldenError> {
    let title = title.into();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0usize;

    let mut pure_d = false;
    let mut pure_f = false;
    let mut atomic_numbers: Vec<u8> = Vec::new();
    let mut coords_angstrom: Vec<[f64; 3]> = Vec::new();
    let mut coords_bohr: Vec<[f64; 3]> = Vec::new();
    let mut point_group: Option<String> = None;

    let mut shell_types: Vec<i32> = Vec::new();
    let mut primitives_per_shell: Vec<usize> = Vec::new();
    let mut shell_to_atom: Vec<usize> = Vec::new();
    let mut primitive_exponents: Vec<f64> = Vec::new();
    let mut contraction_coeffs: Vec<f64> = Vec::new();
    let mut sp_contraction_coeffs: Vec<f64> = Vec::new();
    let mut shell_coords_bohr: Vec<[f64; 3]> = Vec::new();
    let mut num_basis_functions = 0usize;

    let mut orbitals: Vec<MoldenOrbitalRecord> = Vec::new();

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        None,
        Title,
        AtomsAngs,
        AtomsAu,
        Gto,
        Mo,
        Other,
    }
    let mut section = Section::None;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed.starts_with('[') {
            let low = trimmed.to_ascii_lowercase();
            if low.starts_with("[atoms]") {
                section = if low.contains("au") {
                    Section::AtomsAu
                } else {
                    Section::AtomsAngs
                };
            } else if low.starts_with("[title]") {
                section = Section::Title;
            } else if low.starts_with("[gto]") {
                section = Section::Gto;
            } else if low.starts_with("[mo]") {
                section = Section::Mo;
            } else if low.starts_with("[5d") {
                pure_d = true;
                if low.contains("7f") {
                    pure_f = true;
                }
                section = Section::Other;
            } else if low.starts_with("[7f]") {
                pure_f = true;
                section = Section::Other;
            } else {
                section = Section::Other;
            }
            i += 1;
            continue;
        }

        match section {
            Section::Title => {
                if let Some(pg) = trimmed
                    .split("Point Group:")
                    .nth(1)
                    .or_else(|| trimmed.split("point_group=").nth(1))
                {
                    let cleaned = pg.split_whitespace().next().unwrap_or("").trim();
                    if !cleaned.is_empty() {
                        point_group = Some(cleaned.to_string());
                    }
                }
                i += 1;
            }
            Section::AtomsAngs | Section::AtomsAu => {
                let toks: Vec<&str> = trimmed.split_whitespace().collect();
                if toks.len() >= 6 {
                    let z_num = toks[2].parse::<u8>().ok().unwrap_or_else(|| {
                        Element::from_symbol(toks[0]).map_or(0, Element::atomic_number)
                    });
                    let x: f64 = toks[3].parse().unwrap_or(0.0);
                    let y: f64 = toks[4].parse().unwrap_or(0.0);
                    let z: f64 = toks[5].parse().unwrap_or(0.0);
                    let (ang, bohr) = if section == Section::AtomsAu {
                        (
                            [
                                bohr_to_angstrom(x),
                                bohr_to_angstrom(y),
                                bohr_to_angstrom(z),
                            ],
                            [x, y, z],
                        )
                    } else {
                        (
                            [x, y, z],
                            [
                                angstrom_to_bohr(x),
                                angstrom_to_bohr(y),
                                angstrom_to_bohr(z),
                            ],
                        )
                    };
                    atomic_numbers.push(z_num);
                    coords_angstrom.push(ang);
                    coords_bohr.push(bohr);
                }
                i += 1;
            }
            Section::Gto => {
                // Atom block starts with `<atom_idx_1based> 0`
                let atom_toks: Vec<&str> = trimmed.split_whitespace().collect();
                let Ok(atom_idx_1based) = atom_toks[0].parse::<usize>() else {
                    i += 1;
                    continue;
                };
                i += 1;
                let atom_idx = atom_idx_1based.saturating_sub(1);
                let atom_pos_bohr = coords_bohr.get(atom_idx).copied().unwrap_or([0.0; 3]);
                while i < lines.len() {
                    let sl = lines[i].trim();
                    if sl.is_empty() {
                        i += 1;
                        break;
                    }
                    if sl.starts_with('[') {
                        break;
                    }
                    let sh_toks: Vec<&str> = sl.split_whitespace().collect();
                    let label = sh_toks[0].to_ascii_lowercase();
                    let n_prim = sh_toks
                        .get(1)
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(0);
                    i += 1;
                    let shell_type = match label.as_str() {
                        "s" => Some(0),
                        "p" => Some(1),
                        "sp" => Some(-1),
                        "d" => Some(if pure_d { -2 } else { 2 }),
                        "f" => Some(if pure_f { -3 } else { 3 }),
                        _ => None,
                    };
                    let n_ao = match shell_type {
                        Some(0) => 1,
                        Some(1) => 3,
                        Some(-1) => 4,
                        Some(2) => 6,
                        Some(-2) => 5,
                        Some(3) => 10,
                        Some(-3) => 7,
                        _ => 0,
                    };
                    let mut exps = Vec::with_capacity(n_prim);
                    let mut c1s = Vec::with_capacity(n_prim);
                    let mut c2s = Vec::with_capacity(n_prim);
                    for _ in 0..n_prim {
                        if i >= lines.len() {
                            break;
                        }
                        let pl = lines[i].trim();
                        if pl.is_empty() || pl.starts_with('[') {
                            break;
                        }
                        let p_toks: Vec<&str> = pl.split_whitespace().collect();
                        if p_toks.len() >= 2 {
                            let exp = parse_f_sci(p_toks[0]);
                            let c1 = parse_f_sci(p_toks[1]);
                            let c2 = p_toks.get(2).map_or(0.0, |s| parse_f_sci(s));
                            exps.push(exp);
                            c1s.push(c1);
                            c2s.push(c2);
                        }
                        i += 1;
                    }
                    if let Some(st) = shell_type
                        && !exps.is_empty()
                    {
                        num_basis_functions += n_ao;
                        shell_types.push(st);
                        primitives_per_shell.push(exps.len());
                        shell_to_atom.push(atom_idx_1based);
                        shell_coords_bohr.push(atom_pos_bohr);
                        primitive_exponents.extend_from_slice(&exps);
                        contraction_coeffs.extend_from_slice(&c1s);
                        sp_contraction_coeffs.extend_from_slice(&c2s);
                    }
                }
            }
            Section::Mo => {
                let mut sym = String::new();
                let mut ene = 0.0_f64;
                let mut spin_beta = false;
                let mut occup = 0.0_f64;
                let mut coeffs: Vec<f64> = Vec::new();
                while i < lines.len() {
                    let ml = lines[i].trim();
                    if ml.starts_with('[') {
                        break;
                    }
                    if ml.is_empty() {
                        i += 1;
                        continue;
                    }
                    if let Some(v) = ml.strip_prefix("Sym=") {
                        if !coeffs.is_empty() {
                            break;
                        }
                        sym = v.trim().to_string();
                        i += 1;
                    } else if let Some(v) = ml.strip_prefix("Ene=") {
                        if !coeffs.is_empty() {
                            break;
                        }
                        ene = parse_f_sci(v.trim());
                        i += 1;
                    } else if let Some(v) = ml.strip_prefix("Spin=") {
                        spin_beta = v.trim().eq_ignore_ascii_case("beta");
                        i += 1;
                    } else if let Some(v) = ml.strip_prefix("Occup=") {
                        occup = parse_f_sci(v.trim());
                        i += 1;
                    } else {
                        let toks: Vec<&str> = ml.split_whitespace().collect();
                        if toks.len() >= 2 && toks[0].parse::<usize>().is_ok() {
                            let idx_1based = toks[0].parse::<usize>().unwrap_or(1);
                            let val = parse_f_sci(toks[1]);
                            if coeffs.len() < idx_1based {
                                coeffs.resize(idx_1based, 0.0);
                            }
                            coeffs[idx_1based - 1] = val;
                            i += 1;
                        } else {
                            break;
                        }
                    }
                }
                if !coeffs.is_empty() {
                    if num_basis_functions == 0 {
                        num_basis_functions = coeffs.len();
                    } else if coeffs.len() < num_basis_functions {
                        coeffs.resize(num_basis_functions, 0.0);
                    }
                    orbitals.push(MoldenOrbitalRecord {
                        sym,
                        ene,
                        spin_beta,
                        occup,
                        coeffs,
                    });
                } else {
                    i += 1;
                }
            }
            Section::Other | Section::None => {
                i += 1;
            }
        }
    }

    if atomic_numbers.is_empty() {
        return Err(MoldenError::Malformed(
            "Molden file contains no `[Atoms]` geometry".into(),
        ));
    }

    let mut alpha_energies_ha = Vec::new();
    let mut beta_energies_ha = Vec::new();
    let mut alpha_mo_coefficients = Vec::new();
    let mut beta_mo_coefficients = Vec::new();
    let mut alpha_irreps = Vec::new();
    let mut beta_irreps = Vec::new();
    let mut num_alpha = 0usize;
    let mut num_beta = 0usize;

    for orb in orbitals {
        if orb.spin_beta {
            beta_energies_ha.push(orb.ene);
            beta_mo_coefficients.extend_from_slice(&orb.coeffs);
            beta_irreps.push(orb.sym);
            if orb.occup > 0.5 {
                num_beta += 1;
            }
        } else {
            alpha_energies_ha.push(orb.ene);
            alpha_mo_coefficients.extend_from_slice(&orb.coeffs);
            alpha_irreps.push(orb.sym);
            if orb.occup >= 1.5 {
                num_alpha += 1;
                num_beta += 1;
            } else if orb.occup > 0.5 {
                num_alpha += 1;
            }
        }
    }

    let nuclear_charges: Vec<f64> = atomic_numbers.iter().map(|&z| f64::from(z)).collect();
    let num_electrons = num_alpha + num_beta;
    let spin_excess = num_alpha.saturating_sub(num_beta) as u16;
    let fchk_equiv = FchkData {
        title: title.clone(),
        job_line: "Molden".into(),
        charge: 0,
        multiplicity: spin_excess + 1,
        num_electrons,
        num_alpha,
        num_beta,
        num_basis_functions,
        num_independent_functions: alpha_energies_ha.len().max(num_basis_functions),
        atomic_numbers,
        coordinates_angstrom: coords_angstrom,
        alpha_orbital_energies_ha: alpha_energies_ha,
        beta_orbital_energies_ha: beta_energies_ha,
        alpha_mo_coefficients,
        beta_mo_coefficients,
        mulliken_charges: Vec::new(),
        dipole_moment_au: None,
        scf_energy_ha: None,
        total_energy_ha: None,
        real_atomic_weights: Vec::new(),
        cartesian_force_constants: Vec::new(),
        vib_frequencies_cm1: Vec::new(),
        vib_modes: Vec::new(),
        pure_d_shells: pure_d,
        pure_f_shells: pure_f,
        shell_types,
        primitives_per_shell,
        shell_to_atom,
        primitive_exponents,
        contraction_coeffs,
        sp_contraction_coeffs,
        shell_coords_bohr,
        nuclear_charges,
        total_scf_density: Vec::new(),
        spin_scf_density: Vec::new(),
    };

    Ok(MoldenData {
        title,
        point_group,
        alpha_irreps,
        beta_irreps,
        fchk_equiv,
    })
}

fn parse_f_sci(tok: &str) -> f64 {
    tok.replace(['D', 'd'], "E").parse::<f64>().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_molden_atoms_gto_orbitals_and_irreps() {
        let sample = "\
[Molden Format]
[Title]
Water Point Group: C2v
[Atoms] AU
O 1 8 0.0 0.0 0.22166
H 2 1 0.0 1.4309 -0.8866
H 3 1 0.0 -1.4309 -0.8866
[GTO]
1 0
s 1 1.0
 1.0 1.0

2 0
s 1 1.0
 1.0 1.0

3 0
s 1 1.0
 1.0 1.0

[MO]
Sym= 1a1
Ene= -0.50
Spin= Alpha
Occup= 2.0
 1 0.90
 2 0.20
 3 0.20
Sym= 1b2
Ene= 0.25
Spin= Alpha
Occup= 0.0
 1 0.0
 2 0.707
 3 -0.707
";
        let md = parse_molden_str(sample, "water").unwrap();
        assert_eq!(md.point_group.as_deref(), Some("C2v"));
        assert_eq!(md.alpha_irreps, vec!["1a1", "1b2"]);
        assert_eq!(md.fchk_equiv.num_basis_functions, 3);
        assert_eq!(md.fchk_equiv.num_alpha, 1);
        assert_eq!(md.fchk_equiv.shell_types.len(), 3);
        assert_eq!(md.fchk_equiv.alpha_mo_coefficients.len(), 6);
    }
}
