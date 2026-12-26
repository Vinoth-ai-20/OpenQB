//! OpenQC `<job>.telemetry.json` viewer and user-supplied `openqc cost-estimate` runner.
//!
//! Never bundles pricing tables; all cost figures and estimated power values are explicitly labeled `estimated`.

use std::path::Path;

use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Ui};
use external_engine_adapter::{OpenQcCostEstimate, run_openqc_cost_estimate};
use gaussian_output_parser::OpenQcTelemetryData;

use crate::WorkbenchState;
use crate::zed_widgets::zed_pill;

#[must_use]
pub fn format_telemetry_rows(
    tel: &OpenQcTelemetryData,
) -> Vec<(&'static str, &'static str, String)> {
    let mut rows = Vec::new();
    if let Some(ref job) = tel.job {
        rows.push((
            "Job",
            "Engine / Backend",
            format!(
                "{} / {} (status: {}, req CPUs: {})",
                job.engine_id,
                job.backend,
                job.status,
                job.requested_nproc
                    .map_or_else(|| "auto".into(), |n| n.to_string())
            ),
        ));
    }
    if let Some(ref t) = tel.time {
        rows.push((
            "Time",
            "Wall Clock",
            format!("{:.3} s ({:.6} h)", t.wall_secs, t.wall_hours),
        ));
    } else {
        rows.push((
            "Time",
            "Wall Hours",
            format!("{:.6} h", tel.cost_basis.wall_hours),
        ));
    }
    rows.push((
        "CPU",
        "Model / Topology",
        format!(
            "{} | {} phys / {} log",
            tel.cpu.model.as_deref().unwrap_or("n/a"),
            tel.cpu
                .physical_cores
                .map_or_else(|| "?".into(), |v| v.to_string()),
            tel.cpu
                .logical_threads
                .map_or_else(|| "?".into(), |v| v.to_string()),
        ),
    ));
    rows.push((
        "CPU",
        "Clock / Busy / Eff",
        format!(
            "peak {} MHz | avg {} MHz | busy {} cores | eff {}",
            tel.cpu
                .peak_mhz
                .map_or_else(|| "n/a".into(), |v| format!("{v:.0}")),
            tel.cpu
                .avg_mhz
                .map_or_else(|| "n/a".into(), |v| format!("{v:.0}")),
            tel.cpu
                .avg_cores_busy
                .map_or_else(|| "n/a".into(), |v| format!("{v:.2}")),
            tel.cpu
                .efficiency
                .map_or_else(|| "n/a".into(), |v| format!("{:.1}%", v * 100.0)),
        ),
    ));
    if let Some(ref mem) = tel.memory {
        rows.push((
            "Memory",
            "Process & System RAM",
            format!(
                "Peak RSS {} | Sys RAM {} / {} | RAM {:.6} GB-h",
                mem.peak_process_ram_mb
                    .map_or_else(|| "n/a".into(), |v| format!("{v:.2} MB")),
                mem.peak_system_ram_used_mb
                    .map_or_else(|| "n/a".into(), |v| format!("{v:.1} MB")),
                mem.system_ram_total_mb
                    .map_or_else(|| "n/a".into(), |v| format!("{v:.1} MB")),
                mem.ram_gb_hours
            ),
        ));
    }
    rows.push((
        "Disk",
        "I/O Read / Written",
        format!(
            "{} B read ({:.6} GB) | {} B written ({:.6} GB)",
            tel.disk.read_bytes.unwrap_or(0),
            tel.cost_basis.disk_gb_read,
            tel.disk.write_bytes.unwrap_or(0),
            tel.cost_basis.disk_gb_written
        ),
    ));
    rows.push((
        "GPU",
        "Adapter & Telemetry",
        if let Some(ref name) = tel.gpu.name {
            format!(
                "{name} (driver {}) | used={} | VRAM {}/{} MB | SM {} MHz | util {}% | temp {} C",
                tel.gpu.driver.as_deref().unwrap_or("n/a"),
                tel.gpu.used_by_job,
                tel.gpu
                    .peak_vram_used_mb
                    .map_or_else(|| "n/a".into(), |v| format!("{v:.1}")),
                tel.gpu
                    .vram_total_mb
                    .map_or_else(|| "n/a".into(), |v| format!("{v:.0}")),
                tel.gpu
                    .peak_sm_clock_mhz
                    .map_or_else(|| "n/a".into(), |v| format!("{v:.0}")),
                tel.gpu
                    .avg_util_pct
                    .map_or_else(|| "n/a".into(), |v| format!("{v:.1}")),
                tel.gpu
                    .peak_temp_c
                    .map_or_else(|| "n/a".into(), |v| format!("{v:.1}")),
            )
        } else {
            format!(
                "n/a (NVML available={}, used_by_job={})",
                tel.gpu.nvml_available, tel.gpu.used_by_job
            )
        },
    ));
    let cpu_pwr_tag = if tel.cpu_power_is_estimated() {
        "estimated"
    } else {
        tel.energy.cpu_power_source.as_deref().unwrap_or("sensor")
    };
    rows.push((
        "Energy",
        "CPU Power & Energy",
        format!(
            "avg {} W | peak {} W | total {} J ({cpu_pwr_tag})",
            tel.energy
                .cpu_avg_watts
                .map_or_else(|| "n/a".into(), |v| format!("{v:.2}")),
            tel.energy
                .cpu_peak_watts
                .map_or_else(|| "n/a".into(), |v| format!("{v:.2}")),
            tel.energy
                .cpu_energy_joules
                .map_or_else(|| "n/a".into(), |v| format!("{v:.2}")),
        ),
    ));
    rows.push((
        "Energy",
        "GPU Power & Energy",
        format!(
            "avg {} W | peak {} W | total {} J",
            tel.energy
                .gpu_avg_watts
                .map_or_else(|| "n/a".into(), |v| format!("{v:.2}")),
            tel.energy
                .gpu_peak_watts
                .map_or_else(|| "n/a".into(), |v| format!("{v:.2}")),
            tel.energy
                .gpu_energy_joules
                .map_or_else(|| "n/a".into(), |v| format!("{v:.2}")),
        ),
    ));
    rows.push((
        "Cost Basis",
        "Billing Metrics (estimated)",
        format!(
            "vcpu_h_billed={:.6} (req={}) | core_h_used={:.6} | peak_ram={:.4} GB | ram_gb_h={:.6} | gpu_h={:.6}",
            tel.cost_basis.vcpu_hours_billed,
            tel.cost_basis
                .requested_vcpus
                .map_or_else(|| "n/a".into(), |v| v.to_string()),
            tel.cost_basis.cpu_core_hours_used,
            tel.cost_basis.peak_ram_gb,
            tel.cost_basis.ram_gb_hours,
            tel.cost_basis.gpu_hours,
        ),
    ));
    rows
}

#[must_use]
pub fn format_cost_estimate_lines(est: &OpenQcCostEstimate) -> Vec<String> {
    vec![
        format!(
            "Total Cost (estimated): {:.4} {}",
            est.total_cost, est.currency
        ),
        format!(
            "Breakdown (estimated): vCPU {:.4} {} | RAM {:.4} {} | GPU {:.4} {} | Disk {:.4} {} | Flat {:.4} {}",
            est.vcpu_cost,
            est.currency,
            est.ram_cost,
            est.currency,
            est.gpu_cost,
            est.currency,
            est.disk_cost,
            est.currency,
            est.flat_instance_cost,
            est.currency,
        ),
    ]
}

fn ensure_telemetry_file_for_cost(state: &WorkbenchState) -> Option<std::path::PathBuf> {
    if let Some(ref p) = state.active_telemetry_path
        && p.exists()
    {
        return Some(p.clone());
    }
    if let Some(ref tel) = state.active_telemetry {
        let tmp = std::env::temp_dir().join("openqb_active_telemetry.json");
        if let Ok(json_txt) = serde_json::to_string_pretty(tel)
            && std::fs::write(&tmp, json_txt).is_ok()
        {
            return Some(tmp);
        }
    }
    None
}

pub fn trigger_cost_estimate_dialog(state: &mut WorkbenchState, prices_override: Option<&Path>) {
    let Some(tel_path) = ensure_telemetry_file_for_cost(state) else {
        state.openqc_cost_error =
            Some("No active `<job>.telemetry.json` loaded to estimate cost.".into());
        return;
    };
    let chosen_prices = match prices_override {
        Some(p) => Some(p.to_path_buf()),
        None => rfd::FileDialog::new()
            .set_title("Choose prices.toml for OpenQC cost-estimate")
            .add_filter("TOML Price Table", &["toml"])
            .pick_file(),
    };
    let Some(prices_path) = chosen_prices else {
        return;
    };
    match run_openqc_cost_estimate(&state.prefs.external_engines, &tel_path, &prices_path) {
        Ok(est) => {
            let label = prices_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("prices.toml")
                .to_string();
            state.status_message = format!(
                "Cost estimate ({label}): {:.4} {} (estimated)",
                est.total_cost, est.currency
            );
            state.openqc_cost_error = None;
            state.openqc_cost_estimate = Some((label, est));
        }
        Err(e) => {
            let msg = format!("openqc cost-estimate failed: {e}");
            state.status_message = msg.clone();
            state.openqc_cost_error = Some(msg);
        }
    }
}

pub fn draw_telemetry_panel(ui: &mut Ui, state: &mut WorkbenchState) {
    let tokens = state.theme_tokens.clone();

    ui.horizontal_wrapped(|ui| {
        ui.strong("Hardware Telemetry & Cost Basis");
        if let Some(ref p) = state.active_telemetry_path {
            ui.label(
                RichText::new(format!("({})", p.display()))
                    .small()
                    .color(tokens.text_muted),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let has_tel = state.active_telemetry.is_some();
            if ui
                .add_enabled_ui(has_tel, |ui| {
                    zed_pill(ui, &tokens, true, "Cost (prices.toml)...", None)
                        .on_hover_text("Select a prices.toml file to run `openqc cost-estimate`")
                })
                .inner
                .clicked()
            {
                trigger_cost_estimate_dialog(state, None);
            }
            if zed_pill(ui, &tokens, false, "Open telemetry.json...", None).clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("OpenQC Telemetry JSON", &["json"])
                    .pick_file()
            {
                state.open_path(&p);
            }
        });
    });
    ui.add_space(6.0);

    let Some(ref tel) = state.active_telemetry else {
        ui.label("Run an OpenQC job or open a `<job>.telemetry.json` / `<job>.results.json` file to inspect CPU, memory, disk, GPU, energy, and cost basis.");
        return;
    };

    let rows = format_telemetry_rows(tel);
    Frame::new()
        .fill(tokens.elevated_surface_bg)
        .stroke(Stroke::new(1.0, tokens.border_variant))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            egui::Grid::new("openqc_telemetry_grid")
                .num_columns(3)
                .striped(true)
                .spacing([12.0, 5.0])
                .show(ui, |ui| {
                    for (cat, metric, val) in rows {
                        ui.label(
                            RichText::new(cat)
                                .strong()
                                .small()
                                .color(tokens.text_accent),
                        );
                        ui.label(RichText::new(metric).small().color(tokens.text_muted));
                        ui.label(RichText::new(val).monospace().small().color(tokens.text));
                        ui.end_row();
                    }
                });
        });

    if let Some((ref price_file, ref est)) = state.openqc_cost_estimate {
        ui.add_space(8.0);
        Frame::new()
            .fill(tokens.toolbar_bg)
            .stroke(Stroke::new(1.0, tokens.border_focused))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!(
                        "Estimated Cost Summary ({price_file} — estimated; no prices bundled)"
                    ))
                    .strong()
                    .color(tokens.status_success),
                );
                for line in format_cost_estimate_lines(est) {
                    ui.label(RichText::new(line).monospace().color(tokens.text));
                }
            });
    }
    if let Some(ref err) = state.openqc_cost_error {
        ui.add_space(4.0);
        ui.label(RichText::new(err).small().color(tokens.status_error));
    }
}
