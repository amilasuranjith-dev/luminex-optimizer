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
    /// `true` only when the raw on-disk partition table was read successfully.
    pub layout_verified: bool,
    /// `true` when this layout is built from mounted-volume extents only and gaps are unknown.
    pub is_estimated: bool,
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
    /// `None` means the encryption state could not be verified without elevation.
    pub bitlocker_active: Option<bool>,
    /// `None` means the NTFS dirty-bit state could not be read without elevation.
    pub ntfs_dirty_bit_clear: Option<bool>,
    /// `None` means the pending-reboot registry evidence was unreadable.
    pub pending_reboot: Option<bool>,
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

/// Evaluate whether a reboot is pending from independent registry evidence checks.
/// Any `Some(true)` wins, `Some(false)` only when every check was readable and false.
pub fn evaluate_pending_reboot(checks: [Option<bool>; 3]) -> Option<bool> {
    if checks.contains(&Some(true)) {
        return Some(true);
    }
    if checks.iter().all(|check| *check == Some(false)) {
        return Some(false);
    }
    None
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

#[cfg(target_os = "windows")]
mod win_disk {
    use super::*;
    use std::collections::BTreeMap;
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS, GENERIC_READ,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
        FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, OPEN_EXISTING,
    };
    use windows::Win32::System::Ioctl::{
        DISK_EXTENT, DRIVE_LAYOUT_INFORMATION_EX, FSCTL_IS_VOLUME_DIRTY,
        IOCTL_DISK_GET_DRIVE_LAYOUT_EX, IOCTL_DISK_GET_LENGTH_INFO,
        IOCTL_STORAGE_GET_DEVICE_NUMBER, PARTITION_INFORMATION_EX, PARTITION_STYLE_GPT,
        PARTITION_STYLE_MBR, PARTITION_STYLE_RAW, STORAGE_DEVICE_NUMBER, VOLUME_DISK_EXTENTS,
        VOLUME_IS_DIRTY,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
        KEY_WOW64_64KEY, REG_SZ,
    };
    use windows::Win32::System::IO::DeviceIoControl;

    const DRIVE_FIXED_VALUE: u32 = 3;

    const GPT_EFI_SYSTEM: GUID = GUID::from_u128(0xc12a_7328_f81f_11d2_ba4b_00a0_c93e_c93b);
    const GPT_MICROSOFT_RESERVED: GUID = GUID::from_u128(0xe3c9_e316_0b5c_4db8_817d_f92d_f002_15ae);
    const GPT_RECOVERY: GUID = GUID::from_u128(0xde94_bba4_06d1_4d40_a16a_bfd5_0179_d6ac);

    #[derive(Debug, Clone)]
    struct MountedVolume {
        drive_letter: String,
        disk_number: u32,
        partition_number: Option<u32>,
        start_offset: u64,
        length_bytes: u64,
        label: String,
        filesystem: String,
    }

    fn to_wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn trim_utf16(buffer: &[u16]) -> String {
        let end = buffer
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(buffer.len());
        match buffer.get(..end) {
            Some(slice) => String::from_utf16_lossy(slice),
            None => String::new(),
        }
    }

    fn system_drive_letter() -> Option<String> {
        std::env::var("SystemDrive")
            .ok()
            .map(|value| value.trim().to_uppercase())
            .filter(|value| !value.is_empty())
    }

    fn is_system_letter(letter: &str, system_drive: Option<&str>) -> bool {
        system_drive.is_some_and(|sys| letter.eq_ignore_ascii_case(sys))
    }

    fn fixed_drive_roots() -> Vec<String> {
        let mut buffer = vec![0u16; 512];
        // SAFETY: `buffer` is valid writable memory for `buffer.len()` UTF-16 units; the API
        // writes a null-terminated list of drive-root strings and returns the unit count.
        let len = unsafe { GetLogicalDriveStringsW(Some(&mut buffer)) } as usize;
        if len == 0 {
            return Vec::new();
        }
        let slice = match buffer.get(..len.min(buffer.len())) {
            Some(s) => s,
            None => return Vec::new(),
        };
        let mut roots = Vec::new();
        let mut current = String::new();
        for &unit in slice {
            if unit == 0 {
                if !current.is_empty() {
                    let wide = to_wide(&current);
                    // SAFETY: `wide` is a valid null-terminated UTF-16 string.
                    let drive_type = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
                    if drive_type == DRIVE_FIXED_VALUE {
                        roots.push(current.clone());
                    }
                    current.clear();
                }
            } else if let Some(ch) = char::from_u32(u32::from(unit)) {
                current.push(ch);
            }
        }
        roots
    }

    fn volume_label_and_fs(root: &str) -> (String, String) {
        let root_wide = to_wide(root);
        let mut name_buf = [0u16; 128];
        let mut fs_buf = [0u16; 32];
        // SAFETY: buffers are valid for writes and sized according to MAX_PATH / filesystem
        // name requirements; root_wide is a null-terminated volume root path.
        let ok = unsafe {
            GetVolumeInformationW(
                PCWSTR(root_wide.as_ptr()),
                Some(&mut name_buf),
                None,
                None,
                None,
                Some(&mut fs_buf),
            )
        }
        .is_ok();
        if ok {
            (trim_utf16(&name_buf), trim_utf16(&fs_buf).to_uppercase())
        } else {
            (String::new(), "Unknown".to_string())
        }
    }

    fn read_volume_extents(buffer: &[u64]) -> Vec<DISK_EXTENT> {
        let buffer_bytes = buffer.len().saturating_mul(std::mem::size_of::<u64>());
        let header_bytes = std::mem::size_of::<VOLUME_DISK_EXTENTS>()
            .saturating_sub(std::mem::size_of::<DISK_EXTENT>());
        let max_extents =
            buffer_bytes.saturating_sub(header_bytes) / std::mem::size_of::<DISK_EXTENT>();
        if max_extents == 0 {
            return Vec::new();
        }
        let base = buffer.as_ptr().cast::<VOLUME_DISK_EXTENTS>();
        // SAFETY: `buffer` is 8-byte aligned (`u64`), large enough for the header, and was
        // populated by IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS.
        let reported = unsafe { std::ptr::addr_of!((*base).NumberOfDiskExtents).read() } as usize;
        let count = reported.min(max_extents);
        if count == 0 {
            return Vec::new();
        }
        // SAFETY: the flexible `Extents` array starts inside the buffer; the API reported
        // `count` entries that fit within `max_extents`.
        let first = unsafe { std::ptr::addr_of!((*base).Extents) as *const DISK_EXTENT };
        let mut out = Vec::with_capacity(count);
        for index in 0..count {
            // SAFETY: `index < count <= max_extents`, so the entry lies inside `buffer`.
            out.push(unsafe { std::ptr::read_unaligned(first.add(index)) });
        }
        out
    }

    fn enumerate_mounted_volumes() -> Vec<MountedVolume> {
        let mut volumes = Vec::new();
        for root in fixed_drive_roots() {
            let device = format!("\\\\.\\{}", root.trim_end_matches('\\'));
            let device_wide = to_wide(&device);
            // SAFETY: `device_wide` is a valid null-terminated volume device path; access 0 is
            // query-only and requires no elevation, sharing flags avoid locking the volume.
            let handle = match unsafe {
                CreateFileW(
                    PCWSTR(device_wide.as_ptr()),
                    0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                )
            } {
                Ok(handle) => handle,
                Err(_) => continue,
            };

            let mut extents_buf = vec![0u64; 64];
            let mut returned: u32 = 0;
            // SAFETY: `handle` is an open volume handle and `extents_buf` is a valid writable
            // buffer sized in bytes for the volume disk extents query.
            let extents_res = unsafe {
                DeviceIoControl(
                    handle,
                    IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
                    None,
                    0,
                    Some(extents_buf.as_mut_ptr().cast()),
                    (extents_buf.len() * std::mem::size_of::<u64>()) as u32,
                    Some(&mut returned),
                    None,
                )
            };

            // Also query the real device/partition number (read-only); failures are tolerated.
            let mut sdn = STORAGE_DEVICE_NUMBER::default();
            // SAFETY: `sdn` is a valid writable STORAGE_DEVICE_NUMBER and `handle` is open.
            let sdn_ok = unsafe {
                DeviceIoControl(
                    handle,
                    IOCTL_STORAGE_GET_DEVICE_NUMBER,
                    None,
                    0,
                    Some((&mut sdn as *mut STORAGE_DEVICE_NUMBER).cast()),
                    std::mem::size_of::<STORAGE_DEVICE_NUMBER>() as u32,
                    Some(&mut returned),
                    None,
                )
            }
            .is_ok();
            let partition_number = if sdn_ok && sdn.PartitionNumber > 0 {
                Some(sdn.PartitionNumber)
            } else {
                None
            };

            let extent = if extents_res.is_ok() {
                read_volume_extents(&extents_buf).into_iter().next()
            } else {
                None
            };
            let (label, filesystem) = volume_label_and_fs(&root);

            // SAFETY: `handle` was returned by CreateFileW above and is not used afterwards.
            let _ = unsafe { CloseHandle(handle) };

            let Some(extent) = extent else {
                continue;
            };
            let length_bytes = u64::try_from(extent.ExtentLength).unwrap_or(0);
            if length_bytes == 0 {
                continue;
            }
            volumes.push(MountedVolume {
                drive_letter: root.chars().take(2).collect(),
                disk_number: extent.DiskNumber,
                partition_number,
                start_offset: u64::try_from(extent.StartingOffset).unwrap_or(0),
                length_bytes,
                label,
                filesystem,
            });
        }
        volumes
    }

    fn parse_layout_buffer(
        buffer: &[u64],
        disk_number: u32,
        mounted: &[MountedVolume],
        system_drive: Option<&str>,
    ) -> Option<Vec<PartitionInfo>> {
        let header_bytes = std::mem::size_of::<DRIVE_LAYOUT_INFORMATION_EX>()
            .saturating_sub(std::mem::size_of::<PARTITION_INFORMATION_EX>());
        let buffer_bytes = buffer.len().saturating_mul(std::mem::size_of::<u64>());
        let max_entries = buffer_bytes.saturating_sub(header_bytes)
            / std::mem::size_of::<PARTITION_INFORMATION_EX>();
        let base = buffer.as_ptr().cast::<DRIVE_LAYOUT_INFORMATION_EX>();
        // SAFETY: `buffer` is 8-byte aligned and was populated by IOCTL_DISK_GET_DRIVE_LAYOUT_EX.
        let reported = unsafe { std::ptr::addr_of!((*base).PartitionCount).read() } as usize;
        let count = reported.min(max_entries);
        // SAFETY: `PartitionEntry` starts inside the buffer; entries are bounded by `count`.
        let entries = unsafe {
            std::ptr::addr_of!((*base).PartitionEntry) as *const PARTITION_INFORMATION_EX
        };

        let mut partitions = Vec::new();
        for index in 0..count {
            // SAFETY: `index < count <= max_entries`, so this entry is inside `buffer`.
            let entry = unsafe { std::ptr::read_unaligned(entries.add(index)) };
            let length_bytes = u64::try_from(entry.PartitionLength).unwrap_or(0);
            if length_bytes == 0 {
                continue;
            }
            let starting_offset = u64::try_from(entry.StartingOffset).unwrap_or(0);
            let style_id = entry.PartitionStyle.0;

            let (mut label, is_boot, is_recovery) = if style_id == PARTITION_STYLE_GPT.0 {
                // SAFETY: the API reported PARTITION_STYLE_GPT so the `Gpt` union member is active.
                let gpt = unsafe { entry.Anonymous.Gpt };
                let raw_name = trim_utf16(&gpt.Name);
                let (fallback, recovery) = if gpt.PartitionType == GPT_EFI_SYSTEM {
                    ("EFI System Partition", false)
                } else if gpt.PartitionType == GPT_MICROSOFT_RESERVED {
                    ("Microsoft Reserved", false)
                } else if gpt.PartitionType == GPT_RECOVERY {
                    ("Recovery Partition", true)
                } else {
                    ("Basic Data Partition", false)
                };
                let label = if raw_name.is_empty() {
                    fallback.to_string()
                } else {
                    raw_name
                };
                (label, gpt.PartitionType == GPT_EFI_SYSTEM, recovery)
            } else if style_id == PARTITION_STYLE_MBR.0 {
                // SAFETY: the API reported PARTITION_STYLE_MBR so the `Mbr` union member is active.
                let mbr = unsafe { entry.Anonymous.Mbr };
                let boot = mbr.BootIndicator.0 != 0;
                ("MBR Partition".to_string(), boot, false)
            } else if style_id == PARTITION_STYLE_RAW.0 {
                ("RAW Partition".to_string(), false, false)
            } else {
                ("Partition".to_string(), false, false)
            };

            let mounted_match = mounted.iter().find(|volume| {
                volume.disk_number == disk_number && volume.start_offset == starting_offset
            });
            let drive_letter = mounted_match.map(|volume| volume.drive_letter.clone());
            let mut filesystem = "Unknown".to_string();
            if let Some(volume) = mounted_match {
                if !volume.label.is_empty() {
                    label = volume.label.clone();
                }
                if !volume.filesystem.is_empty() {
                    filesystem = volume.filesystem.clone();
                }
            }
            let is_system = drive_letter
                .as_deref()
                .is_some_and(|letter| is_system_letter(letter, system_drive));

            partitions.push(PartitionInfo {
                partition_number: entry.PartitionNumber,
                drive_letter,
                label,
                filesystem,
                starting_offset,
                length_bytes,
                is_boot,
                is_system,
                is_recovery,
            });
        }
        partitions.sort_by_key(|partition| partition.starting_offset);
        Some(partitions)
    }

    fn read_physical_layout(
        disk_number: u32,
        mounted: &[MountedVolume],
        system_drive: Option<&str>,
    ) -> Option<DiskLayout> {
        let device = format!("\\\\.\\PhysicalDrive{}", disk_number);
        let device_wide = to_wide(&device);
        // SAFETY: `device_wide` is a valid null-terminated physical drive path.
        let handle = unsafe {
            CreateFileW(
                PCWSTR(device_wide.as_ptr()),
                GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        }
        .ok()?;

        let mut partitions_opt: Option<Vec<PartitionInfo>> = None;
        for words in [2048usize, 8192, 32768] {
            let mut buffer = vec![0u64; words];
            let mut returned: u32 = 0;
            // SAFETY: `handle` is an open physical drive handle and `buffer` is a valid writable
            // output buffer sized in bytes for the drive layout query.
            let res = unsafe {
                DeviceIoControl(
                    handle,
                    IOCTL_DISK_GET_DRIVE_LAYOUT_EX,
                    None,
                    0,
                    Some(buffer.as_mut_ptr().cast()),
                    (buffer.len() * std::mem::size_of::<u64>()) as u32,
                    Some(&mut returned),
                    None,
                )
            };
            if res.is_ok() {
                partitions_opt = parse_layout_buffer(&buffer, disk_number, mounted, system_drive);
                break;
            }
        }
        let Some(partitions) = partitions_opt else {
            // SAFETY: `handle` is open and not used after this point.
            let _ = unsafe { CloseHandle(handle) };
            return None;
        };

        let mut length: i64 = 0;
        let mut returned: u32 = 0;
        // SAFETY: `length` is a valid writable i64 output buffer and `handle` is open.
        let length_res = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_DISK_GET_LENGTH_INFO,
                None,
                0,
                Some((&mut length as *mut i64).cast()),
                std::mem::size_of::<i64>() as u32,
                Some(&mut returned),
                None,
            )
        };
        // SAFETY: `handle` is open and closed exactly once here.
        let _ = unsafe { CloseHandle(handle) };

        // Without the real disk length we cannot compute trailing gaps honestly; fall back
        // to the mounted-volumes-only layout instead of assuming the last partition ends the disk.
        if length_res.is_err() || length <= 0 {
            return None;
        }
        let total_bytes = length as u64;
        let gaps = calculate_unallocated_gaps(total_bytes, &partitions);

        Some(DiskLayout {
            disk_index: disk_number,
            name: format!("PhysicalDrive{}", disk_number),
            total_bytes,
            bus_type: "Unknown".to_string(),
            layout_verified: true,
            is_estimated: false,
            partitions,
            unallocated_gaps: gaps,
        })
    }

    fn mounted_only_layout(
        disk_number: u32,
        mounted: &[MountedVolume],
        system_drive: Option<&str>,
    ) -> DiskLayout {
        let mut volumes: Vec<&MountedVolume> = mounted
            .iter()
            .filter(|volume| volume.disk_number == disk_number)
            .collect();
        volumes.sort_by_key(|volume| volume.start_offset);
        let mut partitions = Vec::with_capacity(volumes.len());
        let mut total_bytes: u64 = 0;
        for (index, volume) in volumes.iter().enumerate() {
            total_bytes = total_bytes.saturating_add(volume.length_bytes);
            partitions.push(PartitionInfo {
                partition_number: volume
                    .partition_number
                    .unwrap_or_else(|| (index as u32).saturating_add(1)),
                drive_letter: Some(volume.drive_letter.clone()),
                label: if volume.label.is_empty() {
                    "Local Disk".to_string()
                } else {
                    volume.label.clone()
                },
                filesystem: if volume.filesystem.is_empty() {
                    "Unknown".to_string()
                } else {
                    volume.filesystem.clone()
                },
                starting_offset: volume.start_offset,
                length_bytes: volume.length_bytes,
                is_boot: false,
                is_system: is_system_letter(&volume.drive_letter, system_drive),
                is_recovery: false,
            });
        }
        DiskLayout {
            disk_index: disk_number,
            name: format!("PhysicalDrive{} (mounted volumes only)", disk_number),
            total_bytes,
            bus_type: "Unknown".to_string(),
            layout_verified: false,
            is_estimated: true,
            partitions,
            unallocated_gaps: Vec::new(),
        }
    }

    pub fn windows_disk_layouts() -> Vec<DiskLayout> {
        let volumes = enumerate_mounted_volumes();
        if volumes.is_empty() {
            return Vec::new();
        }
        let mut by_disk: BTreeMap<u32, Vec<MountedVolume>> = BTreeMap::new();
        for volume in volumes {
            by_disk.entry(volume.disk_number).or_default().push(volume);
        }
        let system_drive = system_drive_letter();
        let mut layouts = Vec::new();
        for (disk_number, disk_volumes) in by_disk {
            let layout = read_physical_layout(disk_number, &disk_volumes, system_drive.as_deref())
                .unwrap_or_else(|| {
                    mounted_only_layout(disk_number, &disk_volumes, system_drive.as_deref())
                });
            layouts.push(layout);
        }
        layouts
    }

    pub fn query_ntfs_dirty_bit_clear() -> Option<bool> {
        let system_drive = system_drive_letter()?;
        let device = format!("\\\\.\\{}", system_drive);
        let wide = to_wide(&device);
        // SAFETY: `wide` is a valid null-terminated volume device path.
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        }
        .ok()?;
        let mut flags: u32 = 0;
        let mut returned: u32 = 0;
        // SAFETY: `handle` is open and `flags` is a valid writable u32 output buffer.
        let res = unsafe {
            DeviceIoControl(
                handle,
                FSCTL_IS_VOLUME_DIRTY,
                None,
                0,
                Some((&mut flags as *mut u32).cast()),
                std::mem::size_of::<u32>() as u32,
                Some(&mut returned),
                None,
            )
        };
        // SAFETY: `handle` is open and closed exactly once here.
        let _ = unsafe { CloseHandle(handle) };
        res.ok().map(|_| (flags & VOLUME_IS_DIRTY) == 0)
    }

    fn registry_value_present(subkey: &str, value_name: Option<&str>) -> Option<bool> {
        let subkey_wide = to_wide(subkey);
        let mut hkey = HKEY::default();
        // SAFETY: `subkey_wide` is a valid null-terminated wide string and `hkey` is a valid
        // out-pointer; the opened key is closed before returning.
        let open_status = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(subkey_wide.as_ptr()),
                0,
                KEY_READ | KEY_WOW64_64KEY,
                &mut hkey,
            )
        };
        if open_status != ERROR_SUCCESS {
            return if open_status == ERROR_FILE_NOT_FOUND {
                Some(false)
            } else {
                None
            };
        }

        let result = match value_name {
            None => Some(true),
            Some(name) => {
                let name_wide = to_wide(name);
                let mut value_type = REG_SZ;
                let mut data_len: u32 = 0;
                // SAFETY: `hkey` is an open registry key; `name_wide` is a valid wide value name;
                // a NULL data pointer queries the required byte size only.
                let query = unsafe {
                    RegQueryValueExW(
                        hkey,
                        PCWSTR(name_wide.as_ptr()),
                        None,
                        Some(&mut value_type),
                        None,
                        Some(&mut data_len),
                    )
                };
                if query == ERROR_SUCCESS {
                    Some(data_len > 0)
                } else if query == ERROR_MORE_DATA {
                    Some(true)
                } else if query == ERROR_FILE_NOT_FOUND {
                    Some(false)
                } else {
                    None
                }
            }
        };

        // SAFETY: `hkey` was opened by RegOpenKeyExW above and is closed exactly once here.
        let _ = unsafe { RegCloseKey(hkey) };
        result
    }

    pub fn query_pending_reboot() -> Option<bool> {
        let pending_renames = registry_value_present(
            r"SYSTEM\CurrentControlSet\Control\Session Manager",
            Some("PendingFileRenameOperations"),
        );
        let windows_update = registry_value_present(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired",
            None,
        );
        let servicing = registry_value_present(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending",
            None,
        );
        evaluate_pending_reboot([pending_renames, windows_update, servicing])
    }
}

/// Real Windows implementation using read-only Win32 queries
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
        #[cfg(target_os = "windows")]
        {
            Ok(win_disk::windows_disk_layouts())
        }
        #[cfg(not(target_os = "windows"))]
        {
            Ok(Vec::new())
        }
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

        // No reliable non-elevated API exposes per-volume BitLocker state; report unknown
        // instead of claiming encryption is off.
        let bitlocker_active: Option<bool> = None;
        let ntfs_dirty_bit_clear: Option<bool> = {
            #[cfg(target_os = "windows")]
            {
                win_disk::query_ntfs_dirty_bit_clear()
            }
            #[cfg(not(target_os = "windows"))]
            {
                None
            }
        };
        let pending_reboot: Option<bool> = {
            #[cfg(target_os = "windows")]
            {
                win_disk::query_pending_reboot()
            }
            #[cfg(not(target_os = "windows"))]
            {
                None
            }
        };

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
        if bitlocker_active.is_none() {
            warnings.push(
                "BitLocker status unknown — elevation required to verify encryption state."
                    .to_string(),
            );
        }
        if ntfs_dirty_bit_clear.is_none() {
            warnings.push(
                "NTFS dirty-bit status unknown — elevation required to read volume flags."
                    .to_string(),
            );
        }
        match pending_reboot {
            Some(true) => warnings.push(
                "Windows reports a pending reboot. Restart before any disk operations.".to_string(),
            ),
            None => {
                warnings.push("Pending reboot status unknown (registry unreadable).".to_string())
            }
            _ => {}
        }

        // Tier 0 is strictly read-only, so analysis itself cannot modify the disk.
        let safe_for_analysis = true;

        Ok(PartitionPreflightReport {
            on_ac_power,
            battery_percent,
            bitlocker_active,
            ntfs_dirty_bit_clear,
            pending_reboot,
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
            layout_verified: true,
            is_estimated: false,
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
            layout_verified: true,
            is_estimated: false,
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
            bitlocker_active: Some(false),
            ntfs_dirty_bit_clear: Some(true),
            pending_reboot: Some(false),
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
        assert_eq!(report.bitlocker_active, Some(false));
        assert_eq!(report.ntfs_dirty_bit_clear, Some(true));
        assert_eq!(report.pending_reboot, Some(false));
        Ok(())
    }

    #[test]
    fn test_pending_reboot_evaluation_is_conservative() {
        assert_eq!(evaluate_pending_reboot([None, None, None]), None);
        assert_eq!(
            evaluate_pending_reboot([Some(false), None, Some(false)]),
            None
        );
        assert_eq!(
            evaluate_pending_reboot([Some(true), None, None]),
            Some(true)
        );
        assert_eq!(
            evaluate_pending_reboot([Some(false), Some(true), Some(false)]),
            Some(true)
        );
        assert_eq!(
            evaluate_pending_reboot([Some(false), Some(false), Some(false)]),
            Some(false)
        );
    }

    #[test]
    fn test_windows_provider_layout_flags_are_consistent() -> Result<(), Box<dyn std::error::Error>>
    {
        let provider = WindowsPartitionProvider::new();
        let layouts = provider.get_disk_layouts()?;
        #[cfg(target_os = "windows")]
        {
            assert!(
                !layouts.is_empty(),
                "expected real fixed-disk layouts on Windows"
            );
            assert!(layouts.iter().any(|layout| !layout.partitions.is_empty()));
        }
        for layout in &layouts {
            if layout.is_estimated {
                assert!(!layout.layout_verified);
                assert!(layout.unallocated_gaps.is_empty());
            }
            for partition in &layout.partitions {
                assert!(partition.length_bytes > 0);
            }
        }
        let report = provider.get_preflight_report()?;
        assert!(report.safe_for_analysis);
        Ok(())
    }
}
