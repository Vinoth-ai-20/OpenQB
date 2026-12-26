# OpenQB Example Files and OpenQC Fixtures

This directory contains molecular structure/output examples alongside small real OpenQC `0.2.43` `<job>.results.json` (`schema_version = 1`) and `<job>.telemetry.json` fixtures used by OpenQB's headless window and integration tests.

## OpenQC Fixtures

| Stem | Job Type | Description |
| --- | --- | --- |
| `water_openqc_freq` | `Freq` | Water RHF/STO-3G harmonic frequencies, normal modes, thermochemistry, and telemetry |
| `water_openqc_opt` | `Opt` | Water RHF/STO-3G geometry optimization trajectory (steps, energies, forces, geometries) |
| `water_openqc_scan` | `Scan` | Water RHF/STO-3G relaxed O-H bond scan (`4` points, energies, orbitals, charges) |
| `nh3_openqc_irc` | `IRC` | Planar `D3h` ammonia RHF/STO-3G forward IRC reaction path (`4` points, geometries, charges) |

## Generating Commands

All four fixture pairs (`.results.json` and `.telemetry.json`) were generated from the committed `.gjf` decks with the OpenQC CLI:

```bash
openqc run examples/water_openqc_freq.gjf --backend cpu
openqc run examples/water_openqc_opt.gjf --backend cpu
openqc run examples/water_openqc_scan.gjf --backend cpu
openqc run examples/nh3_openqc_irc.gjf --backend cpu
```
