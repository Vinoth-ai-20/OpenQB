# OpenQB Example Files and OpenQC Fixtures

This directory contains molecular structure/output examples alongside small real OpenQC `<job>.results.json` (`schema_version = 1`) and `<job>.telemetry.json` fixtures used by OpenQB's headless window and integration tests.

## OpenQC Fixtures

| Stem | OpenQC Release | Job Type | Description |
| --- | --- | --- | --- |
| `water_openqc_freq` | `0.2.43` | `Freq` | Water RHF/STO-3G harmonic frequencies, normal modes, thermochemistry, and telemetry |
| `water_openqc_opt` | `0.2.43` | `Opt` | Water RHF/STO-3G geometry optimization trajectory (steps, energies, forces, geometries) |
| `water_openqc_scan` | `0.2.43` | `Scan` | Water RHF/STO-3G relaxed O-H bond scan (`4` points, energies, orbitals, charges) |
| `nh3_openqc_irc` | `0.2.43` | `IRC` | Planar `D3h` ammonia RHF/STO-3G forward IRC reaction path (`4` points, geometries, charges) |
| `water_openqc_opt_freq` | `0.2.44` | `Opt+Freq` | Water HF/STO-3G combined optimization + frequency trajectory, Hessian, and telemetry |
| `benzene_openqc_sp` | `0.2.44` | `SP` | Benzene (`C6H6`) HF/STO-3G single-point energy, orbitals, and charges |
| `water_openqc_b3lyp_d3bj` | `0.2.44` | `DFT+D3(BJ)` | Water B3LYP-D3(BJ)/STO-3G single point with `s-dftd3` dispersion energy and telemetry |
| `water_openqc_solvent_sp` | `0.2.44` | `SCRF=CPCM` | Water HF/STO-3G CPCM (`Water`) solvation single point and telemetry |
| `water_openqc_nmr` | `0.2.44` | `NMR` | Water HF/STO-3G NMR shielding tensors, isotropic/anisotropy/eigenvalues, and telemetry |

## Generating Commands

Fixture pairs (`.results.json` and `.telemetry.json`) were generated from the committed `.gjf` decks with the OpenQC CLI:

```bash
openqc run examples/water_openqc_freq.gjf --backend cpu
openqc run examples/water_openqc_opt.gjf --backend cpu
openqc run examples/water_openqc_scan.gjf --backend cpu
openqc run examples/nh3_openqc_irc.gjf --backend cpu
openqc run examples/water_openqc_opt_freq.gjf --backend cpu
openqc run examples/benzene_openqc_sp.gjf --backend cpu
openqc run examples/water_openqc_b3lyp_d3bj.gjf --backend cpu
openqc run examples/water_openqc_solvent_sp.gjf --backend cpu
openqc run examples/water_openqc_nmr.gjf --backend cpu
```
