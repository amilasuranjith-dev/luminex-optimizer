use crate::{PlatformError, PlatformResult};
#[cfg(any(test, feature = "test-fakes"))]
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
#[cfg(any(test, feature = "test-fakes"))]
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/AdapterClass.ts")]
pub enum AdapterClass {
    Physical,
    VpnTunnel,
    HostVirtual,
    Loopback,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/RawAdapterSample.ts")]
pub struct RawAdapterSample {
    pub guid: String,
    pub name: String,
    pub description: String,
    pub adapter_class: AdapterClass,
    pub if_type: u32,
    pub oper_status: u32,
    #[ts(type = "number")]
    pub in_octets: u64,
    #[ts(type = "number")]
    pub out_octets: u64,
    #[ts(type = "number")]
    pub speed_bps: u64,
}

pub fn classify_adapter(
    if_type: u32,
    hardware_if: bool,
    description: &str,
    alias: &str,
) -> AdapterClass {
    // 24 = MIB_IF_TYPE_LOOPBACK
    if if_type == 24 {
        return AdapterClass::Loopback;
    }

    let desc_lower = description.to_lowercase();
    let alias_lower = alias.to_lowercase();
    let combined = format!("{} {}", desc_lower, alias_lower);

    // Hyper-V, WSL, Docker, VM
    if combined.contains("hyper-v")
        || combined.contains("vethernet")
        || combined.contains("wsl")
        || combined.contains("docker")
        || combined.contains("vmware")
        || combined.contains("virtualbox")
        || combined.contains("host-only")
    {
        return AdapterClass::HostVirtual;
    }

    // VPN Tunnel: NetMod, WireGuard, Wintun, OpenVPN, TAP, Cloudflare WARP, Tailscale, ZeroTier, etc.
    let is_vpn = combined.contains("wintun")
        || combined.contains("wireguard")
        || combined.contains("tap-windows")
        || combined.contains("openvpn")
        || combined.contains("cloudflare warp")
        || combined.contains("netmod")
        || combined.contains("tailscale")
        || combined.contains("vpn")
        || combined.contains("tunnel")
        || combined.contains("zerotier")
        || if_type == 131 // IF_TYPE_TUNNEL
        || if_type == 53; // IF_TYPE_PROP_VIRTUAL

    if is_vpn {
        return AdapterClass::VpnTunnel;
    }

    // Physical: Hardware interface flag set AND (6 = Ethernet or 71 = Wi-Fi)
    if hardware_if && (if_type == 6 || if_type == 71) {
        return AdapterClass::Physical;
    }

    AdapterClass::Unknown
}

#[async_trait::async_trait]
pub trait NetworkProbe: Send + Sync {
    async fn sample_adapters(&self) -> PlatformResult<Vec<RawAdapterSample>>;
}

// ---------------------------------------------------------------------------
// Fake Implementation for Testing
// ---------------------------------------------------------------------------

#[cfg(any(test, feature = "test-fakes"))]
pub struct FakeNetworkProbe {
    adapters: Arc<Mutex<Vec<RawAdapterSample>>>,
}

#[cfg(any(test, feature = "test-fakes"))]
impl FakeNetworkProbe {
    pub fn new() -> Self {
        Self {
            adapters: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn with_adapters(adapters: Vec<RawAdapterSample>) -> Self {
        Self {
            adapters: Arc::new(Mutex::new(adapters)),
        }
    }

    pub fn update_adapter_octets(&self, guid: &str, in_bytes: u64, out_bytes: u64) {
        let mut list = self.adapters.lock();
        if let Some(ad) = list.iter_mut().find(|a| a.guid == guid) {
            ad.in_octets = in_bytes;
            ad.out_octets = out_bytes;
        }
    }
}

#[cfg(any(test, feature = "test-fakes"))]
impl Default for FakeNetworkProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(any(test, feature = "test-fakes"))]
#[async_trait::async_trait]
impl NetworkProbe for FakeNetworkProbe {
    async fn sample_adapters(&self) -> PlatformResult<Vec<RawAdapterSample>> {
        let guard = self.adapters.lock();
        Ok(guard.clone())
    }
}

// ---------------------------------------------------------------------------
// Windows Real Implementation
// ---------------------------------------------------------------------------

pub struct WindowsNetworkProbe;

impl WindowsNetworkProbe {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WindowsNetworkProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl NetworkProbe for WindowsNetworkProbe {
    async fn sample_adapters(&self) -> PlatformResult<Vec<RawAdapterSample>> {
        #[cfg(target_os = "windows")]
        {
            tokio::task::spawn_blocking(|| {
                use windows::Win32::NetworkManagement::IpHelper::{
                    FreeMibTable, GetIfTable2, MIB_IF_TABLE2,
                };

                let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
                // SAFETY: GetIfTable2 allocates and returns a table pointer which is freed by FreeMibTable.
                let status = unsafe { GetIfTable2(&mut table_ptr) };

                if status.is_err() || table_ptr.is_null() {
                    return Err(PlatformError::Win32 {
                        code: 1,
                        message: "GetIfTable2 failed to query network table".to_string(),
                    });
                }

                struct TableGuard(*mut MIB_IF_TABLE2);
                impl Drop for TableGuard {
                    fn drop(&mut self) {
                        if !self.0.is_null() {
                            // SAFETY: FreeMibTable frees memory returned by GetIfTable2.
                            unsafe {
                                FreeMibTable(self.0 as *const _ as *const std::ffi::c_void);
                            }
                        }
                    }
                }
                let _guard = TableGuard(table_ptr);

                let mut results = Vec::new();
                // SAFETY: FFI call with plain-old-data arguments; the return value is checked by the caller and no pointer outlives this call.
                let num_entries = unsafe { (*table_ptr).NumEntries } as usize;

                for i in 0..num_entries {
                    // SAFETY: FFI call with plain-old-data arguments; the return value is checked by the caller and no pointer outlives this call.
                    let row = unsafe { (*table_ptr).Table.as_ptr().add(i).read() };

                    // Parse Alias (WCHAR slice)
                    let alias_len = row
                        .Alias
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(row.Alias.len());
                    let alias = if let Some(slice) = row.Alias.get(..alias_len) {
                        String::from_utf16_lossy(slice)
                    } else {
                        String::new()
                    };

                    // Parse Description (WCHAR slice)
                    let desc_len = row
                        .Description
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(row.Description.len());
                    let description = if let Some(slice) = row.Description.get(..desc_len) {
                        String::from_utf16_lossy(slice)
                    } else {
                        String::new()
                    };

                    let guid_str = format!("{:?}", row.InterfaceGuid);
                    let if_type = row.Type;
                    // HardwareInterface is bit 0 of InterfaceAndOperStatusFlags._bitfield
                    let hardware_if = (row.InterfaceAndOperStatusFlags._bitfield & 1) != 0;
                    let oper_status = row.OperStatus.0 as u32;

                    let adapter_class =
                        classify_adapter(if_type, hardware_if, &description, &alias);

                    results.push(RawAdapterSample {
                        guid: guid_str,
                        name: if alias.is_empty() {
                            description.clone()
                        } else {
                            alias
                        },
                        description,
                        adapter_class,
                        if_type,
                        oper_status,
                        in_octets: row.InOctets,
                        out_octets: row.OutOctets,
                        speed_bps: row.TransmitLinkSpeed,
                    });
                }

                Ok(results)
            })
            .await
            .map_err(std::io::Error::other)?
        }

        #[cfg(not(target_os = "windows"))]
        {
            Ok(Vec::new())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_adapter_heuristics() {
        // Physical Ethernet
        assert_eq!(
            classify_adapter(6, true, "Intel Ethernet Controller", "Ethernet"),
            AdapterClass::Physical
        );
        // Physical Wi-Fi
        assert_eq!(
            classify_adapter(71, true, "Realtek 8821CE Wireless LAN", "Wi-Fi"),
            AdapterClass::Physical
        );
        // NetMod / Wintun VPN tunnel
        assert_eq!(
            classify_adapter(53, false, "Wintun Userspace Tunnel", "NetMod-VPN"),
            AdapterClass::VpnTunnel
        );
        // WireGuard
        assert_eq!(
            classify_adapter(131, false, "WireGuard Tunnel", "wg0"),
            AdapterClass::VpnTunnel
        );
        // WSL / Hyper-V
        assert_eq!(
            classify_adapter(
                6,
                false,
                "Hyper-V Virtual Ethernet Adapter",
                "vEthernet (WSL)"
            ),
            AdapterClass::HostVirtual
        );
        // Loopback
        assert_eq!(
            classify_adapter(24, false, "Software Loopback Interface", "Loopback"),
            AdapterClass::Loopback
        );
    }

    #[tokio::test]
    async fn test_fake_network_probe() {
        let probe = FakeNetworkProbe::new();
        let samples = probe.sample_adapters().await;
        assert!(samples.is_ok());
    }

    #[tokio::test]
    async fn test_windows_network_probe_non_crashing() {
        let probe = WindowsNetworkProbe::new();
        let samples = probe.sample_adapters().await;
        assert!(samples.is_ok());
    }
}
