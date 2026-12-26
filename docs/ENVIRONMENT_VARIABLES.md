# Environment Variables and CLI Flags

OpenQB honors the following environment variables and command-line flags.

## Environment Variables

| Variable | Purpose | Default |
| --- | --- | --- |
| `OPENQC_BIN` | Override path to the `openqc` executable | Auto-detected from `PATH` or sibling workspace |
| `OPENQC_DFTD3_LIB` | Path to the `s-dftd3` shared library forwarded to OpenQC probes and runs | Auto-detected by OpenQC |
| `ORCA_BIN` | Override path to the `orca` executable | Auto-detected from `PATH` |
| `GAUSS_EXEDIR` | Directory containing external Gaussian binaries (`g16` / `g09` / `formchk` / `cubegen`) | Auto-detected from `PATH` |
| `GAUSS_SCRDIR` | Scratch directory for external Gaussian calculations | System temporary directory |

## Command-Line Flags

| Flag | Description |
| --- | --- |
| `--version` | Print `openqb <version>` and exit |
| `-V` | Short alias for `--version` |
