use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/NetworkTrendPoint.ts")]
pub struct NetworkTrendPoint {
    pub date: String,
    #[ts(type = "number")]
    pub physical_rx: u64,
    #[ts(type = "number")]
    pub physical_tx: u64,
    #[ts(type = "number")]
    pub tunnel_rx: u64,
    #[ts(type = "number")]
    pub tunnel_tx: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/CleanerTrendPoint.ts")]
pub struct CleanerTrendPoint {
    pub date: String,
    #[ts(type = "number")]
    pub bytes_freed: u64,
    #[ts(type = "number")]
    pub run_count: u32,
    pub top_category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/SystemTrendPoint.ts")]
pub struct SystemTrendPoint {
    #[ts(type = "number")]
    pub timestamp_ms: u64,
    pub cpu_percent: f32,
    pub ram_percent: f32,
    /// `None` when GPU engine usage was unavailable for that sample.
    pub gpu_percent: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/AnalyticsSummary.ts")]
pub struct AnalyticsSummary {
    #[ts(type = "number")]
    pub total_physical_bytes: u64,
    #[ts(type = "number")]
    pub total_tunnel_bytes: u64,
    pub tunnel_overhead_ratio: f32,
    #[ts(type = "number")]
    pub total_cleaned_bytes: u64,
    #[ts(type = "number")]
    pub total_clean_runs: u32,
    pub avg_cpu_percent: f32,
    pub avg_ram_percent: f32,
    /// `None` when no recorded sample had a real GPU engine-usage reading.
    pub avg_gpu_percent: Option<f32>,
    #[ts(type = "number")]
    pub db_size_bytes: u64,
    #[ts(type = "number")]
    pub total_network_days: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/PruneResult.ts")]
pub struct PruneResult {
    #[ts(type = "number")]
    pub network_rows_deleted: u64,
    #[ts(type = "number")]
    pub cleaner_rows_deleted: u64,
    #[ts(type = "number")]
    pub telemetry_rows_deleted: u64,
    #[ts(type = "number")]
    pub db_size_before_bytes: u64,
    #[ts(type = "number")]
    pub db_size_after_bytes: u64,
}

/// Calculate the overhead multiplier of tunnel (VPN) traffic relative to physical traffic.
/// Safely returns 0.0 when physical traffic is zero to prevent division by zero or NaN.
pub fn calculate_tunnel_overhead_ratio(physical_bytes: u64, tunnel_bytes: u64) -> f32 {
    if physical_bytes == 0 {
        0.0
    } else {
        (tunnel_bytes as f64 / physical_bytes as f64) as f32
    }
}

/// Formats network daily usage trends to standard RFC 4180 CSV
pub fn format_network_trends_csv(points: &[NetworkTrendPoint]) -> String {
    let mut out = String::from(
        "date,physical_rx_bytes,physical_tx_bytes,tunnel_rx_bytes,tunnel_tx_bytes\r\n",
    );
    for p in points {
        out.push_str(&format!(
            "{},{},{},{},{}\r\n",
            p.date, p.physical_rx, p.physical_tx, p.tunnel_rx, p.tunnel_tx
        ));
    }
    out
}

/// Formats cleaner reclamation trends to standard RFC 4180 CSV
pub fn format_cleaner_trends_csv(points: &[CleanerTrendPoint]) -> String {
    let mut out = String::from("date,bytes_freed,run_count,top_category\r\n");
    for p in points {
        out.push_str(&format!(
            "{},{},{},\"{}\"\r\n",
            p.date,
            p.bytes_freed,
            p.run_count,
            p.top_category.replace('\"', "\"\"")
        ));
    }
    out
}

/// Formats full combined analytics data as a structured JSON string
pub fn format_export_json(
    summary: &AnalyticsSummary,
    net_trends: &[NetworkTrendPoint],
    cleaner_trends: &[CleanerTrendPoint],
    sys_trends: &[SystemTrendPoint],
) -> Result<String, serde_json::Error> {
    #[derive(Serialize)]
    struct CombinedExport<'a> {
        summary: &'a AnalyticsSummary,
        network_trends: &'a [NetworkTrendPoint],
        cleaner_trends: &'a [CleanerTrendPoint],
        system_trends: &'a [SystemTrendPoint],
        exported_at_utc: String,
    }

    let payload = CombinedExport {
        summary,
        network_trends: net_trends,
        cleaner_trends,
        system_trends: sys_trends,
        exported_at_utc: chrono_stub_timestamp(),
    };

    serde_json::to_string_pretty(&payload)
}

fn chrono_stub_timestamp() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{now} (epoch seconds)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tunnel_ratio_zero_division() {
        assert_eq!(calculate_tunnel_overhead_ratio(0, 5000), 0.0);
        assert_eq!(calculate_tunnel_overhead_ratio(0, 0), 0.0);
    }

    #[test]
    fn test_tunnel_ratio_positive() {
        let ratio = calculate_tunnel_overhead_ratio(1000, 2000);
        assert!((ratio - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_format_network_csv() {
        let points = vec![
            NetworkTrendPoint {
                date: "2026-10-09".to_string(),
                physical_rx: 100,
                physical_tx: 50,
                tunnel_rx: 80,
                tunnel_tx: 40,
            },
            NetworkTrendPoint {
                date: "2026-10-10".to_string(),
                physical_rx: 200,
                physical_tx: 100,
                tunnel_rx: 160,
                tunnel_tx: 80,
            },
        ];
        let csv = format_network_trends_csv(&points);
        assert!(csv.starts_line_or_contains("date,physical_rx_bytes,physical_tx_bytes"));
        assert!(csv.contains("2026-10-09,100,50,80,40\r\n"));
        assert!(csv.contains("2026-10-10,200,100,160,80\r\n"));
    }

    #[test]
    fn test_format_cleaner_csv() {
        let points = vec![CleanerTrendPoint {
            date: "2026-10-10".to_string(),
            bytes_freed: 524288,
            run_count: 3,
            top_category: "DevCaches".to_string(),
        }];
        let csv = format_cleaner_trends_csv(&points);
        assert!(csv.contains("2026-10-10,524288,3,\"DevCaches\"\r\n"));
    }

    #[test]
    fn test_format_json() -> Result<(), serde_json::Error> {
        let summary = AnalyticsSummary {
            total_physical_bytes: 5000,
            total_tunnel_bytes: 4000,
            tunnel_overhead_ratio: 0.8,
            total_cleaned_bytes: 100000,
            total_clean_runs: 5,
            avg_cpu_percent: 12.5,
            avg_ram_percent: 45.0,
            avg_gpu_percent: Some(8.0),
            db_size_bytes: 65536,
            total_network_days: 2,
        };
        let json_str = format_export_json(&summary, &[], &[], &[])?;
        assert!(json_str.contains("\"total_physical_bytes\": 5000"));
        assert!(json_str.contains("\"total_cleaned_bytes\": 100000"));
        Ok(())
    }

    trait StrExt {
        fn starts_line_or_contains(&self, s: &str) -> bool;
    }
    impl StrExt for String {
        fn starts_line_or_contains(&self, s: &str) -> bool {
            self.starts_with(s) || self.contains(s)
        }
    }
}
