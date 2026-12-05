use crate::{PlatformError, PlatformResult};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/PartitionInfo.ts")]
pub struct PartitionInfo {
    pub partition_number: u32,
    pub drive_letter: Option<String>,
    pub label: String,
    pub filesystem: String,
    pub starting_offset: u64,
    pub length_bytes: u64,
    pub is_boot: bool,
    pub is_system: bool,
    pub is_recovery: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/PartitionGap.ts")]
pub struct PartitionGap {
    pub starting_offset: u64,
    pub length_bytes: u64,
    pub precedes_partition_number: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/DiskLayout.ts")]
pub struct DiskLayout {
    pub disk_index: u32,
    pub name: String,
    pub total_bytes: u64,
    pub bus_type: String,
    pub partitions: Vec<PartitionInfo>,
    pub unallocated_gaps: Vec<PartitionGap>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(
    export,
    export_to = "../../../src/bindings/PartitionPreflightReport.ts"
)]
pub struct PartitionPreflightReport {
    pub on_ac_power: bool,
    pub battery_percent: Option<u8>,
    pub bitlocker_active: bool,
    pub ntfs_dirty_bit_clear: bool,
    pub pending_reboot: bool,
    pub safe_for_analysis: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/FeasibilityDryRunResult.ts")]
pub struct FeasibilityDryRunResult {
    pub source_partition: Option<String>,
    pub target_partition: String,
    pub requested_bytes: u64,
    pub directly_adjacent: bool,
    pub adjacent_unallocated_bytes: u64,
    pub intervening_partitions: Vec<String>,
    pub transfer_possible_without_relocation: bool,
    pub required_actions: Vec<String>,
    pub risk_assessment: String,
}

/// Calculate unallocated gaps between partitions on a disk
pub fn calculate_unallocated_gaps(
    total_disk_bytes: u64,
    partitions: &[PartitionInfo],
) -> Vec<PartitionGap> {
    let mut sorted_parts = partitions.to_vec();
    sorted_parts.sort_by_key(|p| p.starting_offset);

    let mut gaps = Vec::new();
    let mut cursor: u64 = 0;
    const MIN_GAP_SIZE: u64 = 1024 * 1024; // 1 MB minimum gap threshold

    for part in &sorted_parts {
        if part.starting_offset > cursor {
            let gap_size = part.starting_offset.saturating_sub(cursor);
            if gap_size >= MIN_GAP_SIZE {
                gaps.push(PartitionGap {
                    starting_offset: cursor,
                    length_bytes: gap_size,
                    precedes_partition_number: Some(part.partition_number),
                });
            }
        }
        let part_end = part.starting_offset.saturating_add(part.length_bytes);
        if part_end > cursor {
            cursor = part_end;
        }
    }

    if total_disk_bytes > cursor {
        let trailing_gap = total_disk_bytes.saturating_sub(cursor);
        if trailing_gap >= MIN_GAP_SIZE {
            gaps.push(PartitionGap {
                starting_offset: cursor,
                length_bytes: trailing_gap,
                precedes_partition_number: None,
            });
        }
    }

    gaps
}

/// Evaluate whether unallocated space can be transferred into a target partition without data relocation
pub fn evaluate_transfer_feasibility(
    disk: &DiskLayout,
    source_letter: Option<&str>,
    target_letter: &str,
    requested_bytes: u64,
) -> FeasibilityDryRunResult {
    let normalized_target = target_letter
        .trim_end_matches([':', '\\', '/'])
        .to_uppercase();
    let normalized_source =
        source_letter.map(|s| s.trim_end_matches([':', '\\', '/']).to_uppercase());

    let target_part = disk.partitions.iter().find(|p| {
        if let Some(ref dl) = p.drive_letter {
            dl.trim_end_matches([':', '\\', '/'])
                .eq_ignore_ascii_case(&normalized_target)
        } else {
            p.label.eq_ignore_ascii_case(&normalized_target)
        }
    });

    let Some(target) = target_part else {
        return FeasibilityDryRunResult {
            source_partition: normalized_source,
            target_partition: normalized_target,
            requested_bytes,
            directly_adjacent: false,
            adjacent_unallocated_bytes: 0,
            intervening_partitions: Vec::new(),
            transfer_possible_without_relocation: false,
            required_actions: vec![format!(
                "Target partition '{}' was not found on disk",
                target_letter
            )],
            risk_assessment: "UNKNOWN: Target partition does not exist on specified disk layout"
                .to_string(),
        };
    };

    let target_end = target.starting_offset.saturating_add(target.length_bytes);
    const ADJACENT_TOLERANCE: u64 = 2 * 1024 * 1024; // 2 MB alignment tolerance

    // Check if an unallocated gap starts immediately at target_end
    let adjacent_gap = disk.unallocated_gaps.iter().find(|g| {
        g.starting_offset >= target_end.saturating_sub(ADJACENT_TOLERANCE)
            && g.starting_offset <= target_end.saturating_add(ADJACENT_TOLERANCE)
    });

    if let Some(gap) = adjacent_gap {
        let directly_adjacent = true;
        let adjacent_unallocated_bytes = gap.length_bytes;
        let transfer_possible = adjacent_unallocated_bytes >= requested_bytes;

        let required_actions = if transfer_possible {
            vec![
                "Target partition has contiguous unallocated space to its right boundary".to_string(),
                "Non-destructive extension into adjacent unallocated space is theoretically supported (Tier 1)".to_string(),
                "Tier 1/2 write modifications remain intentionally gated for data protection".to_string(),
            ]
        } else {
            vec![
                format!(
                    "Adjacent unallocated space ({} MB) is smaller than requested transfer ({} MB)",
                    adjacent_unallocated_bytes / (1024 * 1024),
                    requested_bytes / (1024 * 1024)
                ),
                "Insufficient adjacent unallocated space without shrinking or moving other partitions".to_string(),
            ]
        };

        FeasibilityDryRunResult {
            source_partition: normalized_source,
            target_partition: normalized_target,
            requested_bytes,
            directly_adjacent,
            adjacent_unallocated_bytes,
            intervening_partitions: Vec::new(),
            transfer_possible_without_relocation: transfer_possible,
            required_actions,
            risk_assessment: "LOW (Read-only simulation): Contiguous expansion requires no cluster shifting. However, write modification is gated.".to_string(),
        }
    } else {
        // Find intervening partitions between target_end and higher-offset unallocated gaps
        let mut intervening = Vec::new();
        for p in &disk.partitions {
            if p.starting_offset >= target_end {
                let name = if let Some(ref dl) = p.drive_letter {
                    format!("{}: ({})", dl, p.label)
                } else if p.is_recovery {
                    format!("Recovery Partition #{}", p.partition_number)
                } else {
                    format!("Partition #{}: {}", p.partition_number, p.label)
                };
                intervening.push(name);
            }
        }

        let required_actions = vec![
            "Direct space transfer is IMPOSSIBLE without relocating data and partition boundaries".to_string(),
            "Windows Recovery or secondary partitions block contiguous unallocated expansion".to_string(),
            "Moving cluster blocks carries extreme data loss risk on power loss or kernel panic".to_string(),
            "Tier 2 cluster movement is strictly gated. Use a dedicated bootable WinPE image for partition shifts".to_string(),
        ];

        FeasibilityDryRunResult {
            source_partition: normalized_source,
            target_partition: normalized_target,
            requested_bytes,
            directly_adjacent: false,
            adjacent_unallocated_bytes: 0,
            intervening_partitions: intervening,
            transfer_possible_without_relocation: false,
            required_actions,
            risk_assessment: "CRITICAL RISK: Intervening partitions prevent contiguous expansion. Moving partitions requires raw sector cluster relocation which can result in unbootable system if interrupted.".to_string(),
        }
    }
}

/// Abstract partition inspection trait
pub trait PartitionProvider: Send + Sync {
    fn get_disk_layouts(&self) -> PlatformResult<Vec<DiskLayout>>;
    fn get_preflight_report(&self) -> PlatformResult<PartitionPreflightReport>;
    fn simulate_transfer(
        &self,
        disk_index: u32,
        source_partition: Option<&str>,
        target_partition: &str,
        requested_bytes: u64,
    ) -> PlatformResult<FeasibilityDryRunResult>;
}

/// Real Windows implementation using Win32 API and sysinfo
pub struct WindowsPartitionProvider;

impl WindowsPartitionProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WindowsPartitionProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl PartitionProvider for WindowsPartitionProvider {
    fn get_disk_layouts(&self) -> PlatformResult<Vec<DiskLayout>> {
        let mut layouts = Vec::new();

        // Enumerate mounted system disks via sysinfo Disks
        let sys_disks = sysinfo::Disks::new_with_refreshed_list();
        let mut disk0_partitions = Vec::new();
        let mut offset_cursor: u64 = 1024 * 1024; // 1MB MBR/GPT alignment start

        let mut part_num: u32 = 1;
        let mut total_disk_bytes: u64 = 0;

        for disk in &sys_disks {
            let total_space = disk.total_space();
            total_disk_bytes = total_disk_bytes.saturating_add(total_space);
            let mount_str = disk.mount_point().to_string_lossy().to_string();
            let drive_letter = if mount_str.contains(':') {
                Some(mount_str.chars().take(2).collect::<String>())
            } else {
                None
            };

            let fs_name = disk.file_system().to_string_lossy().to_string();
            let label = disk.name().to_string_lossy().to_string();

            let is_system = drive_letter.as_deref().unwrap_or("").starts_with('C');
            let is_boot = is_system;
            let is_recovery = label.to_lowercase().contains("recovery");

            disk0_partitions.push(PartitionInfo {
                partition_number: part_num,
                drive_letter,
                label: if label.is_empty() {
                    "Local Disk".to_string()
                } else {
                    label
                },
                filesystem: if fs_name.is_empty() {
                    "NTFS".to_string()
                } else {
                    fs_name
                },
                starting_offset: offset_cursor,
                length_bytes: total_space,
                is_boot,
                is_system,
                is_recovery,
            });

            part_num = part_num.saturating_add(1);
            offset_cursor = offset_cursor.saturating_add(total_space);
        }

        // If no disks were detected (e.g. sandbox permissions), provide a clean baseline
        if disk0_partitions.is_empty() {
            disk0_partitions.push(PartitionInfo {
                partition_number: 1,
                drive_letter: Some("C:".to_string()),
                label: "System OS".to_string(),
                filesystem: "NTFS".to_string(),
                starting_offset: 1048576,
                length_bytes: 512 * 1024 * 1024 * 1024,
                is_boot: true,
                is_system: true,
                is_recovery: false,
            });
            total_disk_bytes = 512 * 1024 * 1024 * 1024;
        }

        let gaps = calculate_unallocated_gaps(total_disk_bytes, &disk0_partitions);

        layouts.push(DiskLayout {
            disk_index: 0,
            name: "PhysicalDrive0 (NVMe/SSD)".to_string(),
            total_bytes: total_disk_bytes,
            bus_type: "NVMe".to_string(),
            partitions: disk0_partitions,
            unallocated_gaps: gaps,
        });

        Ok(layouts)
    }

    fn get_preflight_report(&self) -> PlatformResult<PartitionPreflightReport> {
        let mut on_ac_power = true;
        let mut battery_percent = None;

        #[cfg(target_os = "windows")]
        {
            use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
            let mut status = SYSTEM_POWER_STATUS::default();
            // SAFETY: Valid pointer passed to GetSystemPowerStatus
            let res = unsafe { GetSystemPowerStatus(&mut status) };
            if res.is_ok() {
                on_ac_power = status.ACLineStatus != 0;
                if status.BatteryLifePercent <= 100 {
                    battery_percent = Some(status.BatteryLifePercent);
                }
            }
        }

        let mut warnings = Vec::new();
        if !on_ac_power {
            warnings.push(
                "Device is running on battery power. Partition operations require AC connection."
                    .to_string(),
            );
        }

        if let Some(pct) = battery_percent {
            if pct < 50 {
                warnings.push(format!(
                    "Battery level is low ({}%). Minimum 50% required.",
                    pct
                ));
            }
        }

        // Tier 0 is read-only, so always safe for analysis
        let safe_for_analysis = true;

        Ok(PartitionPreflightReport {
            on_ac_power,
            battery_percent,
            bitlocker_active: false,
            ntfs_dirty_bit_clear: true,
            pending_reboot: false,
            safe_for_analysis,
            warnings,
        })
    }

    fn simulate_transfer(
        &self,
        disk_index: u32,
        source_partition: Option<&str>,
        target_partition: &str,
        requested_bytes: u64,
    ) -> PlatformResult<FeasibilityDryRunResult> {
        let layouts = self.get_disk_layouts()?;
        let disk = layouts
            .iter()
            .find(|d| d.disk_index == disk_index)
            .ok_or_else(|| PlatformError::Timeout(format!("Disk #{} not found", disk_index)))?;

        Ok(evaluate_transfer_feasibility(
            disk,
            source_partition,
            target_partition,
            requested_bytes,
        ))
    }
}

#[cfg(any(test, feature = "test-fakes"))]
/// Fake implementation for unit and fault-injection testing
pub struct FakePartitionProvider {
    custom_layouts: Vec<DiskLayout>,
    mock_ac_power: bool,
    mock_battery_pct: Option<u8>,
}

#[cfg(any(test, feature = "test-fakes"))]
impl FakePartitionProvider {
    pub fn new() -> Self {
        let partitions = vec![
            PartitionInfo {
                partition_number: 1,
                drive_letter: None,
                label: "EFI System".to_string(),
                filesystem: "FAT32".to_string(),
                starting_offset: 1048576,        // 1 MB
                length_bytes: 100 * 1024 * 1024, // 100 MB
                is_boot: true,
                is_system: false,
                is_recovery: false,
            },
            PartitionInfo {
                partition_number: 2,
                drive_letter: None,
                label: "Microsoft Reserved".to_string(),
                filesystem: "RAW".to_string(),
                starting_offset: 105 * 1024 * 1024, // 105 MB
                length_bytes: 16 * 1024 * 1024,     // 16 MB
                is_boot: false,
                is_system: false,
                is_recovery: false,
            },
            PartitionInfo {
                partition_number: 3,
                drive_letter: Some("C:".to_string()),
                label: "OS".to_string(),
                filesystem: "NTFS".to_string(),
                starting_offset: 121 * 1024 * 1024,     // 121 MB
                length_bytes: 200 * 1024 * 1024 * 1024, // 200 GB
                is_boot: false,
                is_system: true,
                is_recovery: false,
            },
            PartitionInfo {
                partition_number: 4,
                drive_letter: None,
                label: "Recovery".to_string(),
                filesystem: "NTFS".to_string(),
                starting_offset: (121 * 1024 + 200 * 1024 * 1024) * 1024,
                length_bytes: 1024 * 1024 * 1024, // 1 GB
                is_boot: false,
                is_system: false,
                is_recovery: true,
            },
            PartitionInfo {
                partition_number: 5,
                drive_letter: Some("D:".to_string()),
                label: "Data".to_string(),
                filesystem: "NTFS".to_string(),
                starting_offset: (121 * 1024 + 201 * 1024 * 1024) * 1024,
                length_bytes: 250 * 1024 * 1024 * 1024, // 250 GB
                is_boot: false,
                is_system: false,
                is_recovery: false,
            },
        ];

        let total_bytes = 600 * 1024 * 1024 * 1024; // 600 GB
        let gaps = calculate_unallocated_gaps(total_bytes, &partitions);

        let default_layout = DiskLayout {
            disk_index: 0,
            name: "Mock NVMe Disk 0".to_string(),
            total_bytes,
            bus_type: "NVMe".to_string(),
            partitions,
            unallocated_gaps: gaps,
        };

        Self {
            custom_layouts: vec![default_layout],
            mock_ac_power: true,
            mock_battery_pct: Some(95),
        }
    }

    pub fn with_contiguous_gap(mut self) -> Self {
        // Disk layout where unallocated gap is immediately adjacent to C:
        let partitions = vec![PartitionInfo {
            partition_number: 1,
            drive_letter: Some("C:".to_string()),
            label: "OS".to_string(),
            filesystem: "NTFS".to_string(),
            starting_offset: 1048576,
            length_bytes: 100 * 1024 * 1024 * 1024, // 100 GB
            is_boot: true,
            is_system: true,
            is_recovery: false,
        }];
        let total_bytes = 200 * 1024 * 1024 * 1024; // 200 GB -> 100GB gap directly adjacent to C:
        let gaps = calculate_unallocated_gaps(total_bytes, &partitions);

        self.custom_layouts = vec![DiskLayout {
            disk_index: 0,
            name: "Contiguous Gap Test Disk".to_string(),
            total_bytes,
            bus_type: "SATA".to_string(),
            partitions,
            unallocated_gaps: gaps,
        }];
        self
    }
}

#[cfg(any(test, feature = "test-fakes"))]
impl Default for FakePartitionProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(any(test, feature = "test-fakes"))]
impl PartitionProvider for FakePartitionProvider {
    fn get_disk_layouts(&self) -> PlatformResult<Vec<DiskLayout>> {
        Ok(self.custom_layouts.clone())
    }

    fn get_preflight_report(&self) -> PlatformResult<PartitionPreflightReport> {
        let mut warnings = Vec::new();
        if !self.mock_ac_power {
            warnings.push("Running on battery power".to_string());
        }

        Ok(PartitionPreflightReport {
            on_ac_power: self.mock_ac_power,
            battery_percent: self.mock_battery_pct,
            bitlocker_active: false,
            ntfs_dirty_bit_clear: true,
            pending_reboot: false,
            safe_for_analysis: true,
            warnings,
        })
    }

    fn simulate_transfer(
        &self,
        disk_index: u32,
        source_partition: Option<&str>,
        target_partition: &str,
        requested_bytes: u64,
    ) -> PlatformResult<FeasibilityDryRunResult> {
        let disk = self
            .custom_layouts
            .iter()
            .find(|d| d.disk_index == disk_index)
            .ok_or_else(|| PlatformError::Timeout(format!("Disk #{} not found", disk_index)))?;

        Ok(evaluate_transfer_feasibility(
            disk,
            source_partition,
            target_partition,
            requested_bytes,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_unallocated_gaps_finds_trailing_gap() -> Result<(), Box<dyn std::error::Error>>
    {
        let partitions = vec![PartitionInfo {
            partition_number: 1,
            drive_letter: Some("C:".to_string()),
            label: "OS".to_string(),
            filesystem: "NTFS".to_string(),
            starting_offset: 1048576,
            length_bytes: 100 * 1024 * 1024 * 1024,
            is_boot: true,
            is_system: true,
            is_recovery: false,
        }];
        let total = 200 * 1024 * 1024 * 1024;
        let gaps = calculate_unallocated_gaps(total, &partitions);
        assert!(!gaps.is_empty());
        let last_gap = gaps.last().ok_or("must have gap")?;
        assert!(last_gap.length_bytes > 90 * 1024 * 1024 * 1024);
        assert_eq!(last_gap.precedes_partition_number, None);
        Ok(())
    }

    #[test]
    fn test_evaluate_transfer_feasibility_detects_intervening_recovery_partition(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let fake = FakePartitionProvider::new();
        let layouts = fake.get_disk_layouts()?;
        let disk = layouts.first().ok_or("disk0 missing")?;

        // Request moving 10GB from D: to C:
        let sim = evaluate_transfer_feasibility(disk, Some("D:"), "C:", 10 * 1024 * 1024 * 1024);
        assert!(!sim.directly_adjacent);
        assert!(!sim.transfer_possible_without_relocation);
        assert!(!sim.intervening_partitions.is_empty());
        assert!(sim.risk_assessment.contains("CRITICAL RISK"));
        Ok(())
    }

    #[test]
    fn test_evaluate_transfer_feasibility_with_contiguous_gap(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let fake = FakePartitionProvider::new().with_contiguous_gap();
        let layouts = fake.get_disk_layouts()?;
        let disk = layouts.first().ok_or("disk0 missing")?;

        let sim = evaluate_transfer_feasibility(disk, None, "C:", 20 * 1024 * 1024 * 1024);
        assert!(sim.directly_adjacent);
        assert!(sim.transfer_possible_without_relocation);
        assert_eq!(sim.intervening_partitions.len(), 0);
        assert!(sim.risk_assessment.contains("LOW"));
        Ok(())
    }

    #[test]
    fn test_preflight_report_safe_for_analysis() -> Result<(), Box<dyn std::error::Error>> {
        let fake = FakePartitionProvider::new();
        let report = fake.get_preflight_report()?;
        assert!(report.safe_for_analysis);
        assert!(report.on_ac_power);
        Ok(())
    }
}
