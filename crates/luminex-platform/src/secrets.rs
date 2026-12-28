//! Windows DPAPI secret protection helpers.
//!
//! Secrets are stored as `dpapi:v1:<hex>` using `CryptProtectData` with the current user's
//! DPAPI key. Legacy plaintext values (without the prefix) are returned unchanged so existing
//! databases keep working and are encrypted on their next write.

use crate::{PlatformError, PlatformResult};

const DPAPI_V1_PREFIX: &str = "dpapi:v1:";

/// Encrypts `plaintext` with the current user's Windows DPAPI key.
///
/// Returns `dpapi:v1:<hex-encoded ciphertext>`. An empty plaintext is preserved as an empty
/// string (there is no secret to protect).
pub fn protect_secret(plaintext: &str) -> PlatformResult<String> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }
    let encrypted = protect_bytes_windows(plaintext.as_bytes())?;
    let mut encoded = String::with_capacity(DPAPI_V1_PREFIX.len() + encrypted.len() * 2);
    encoded.push_str(DPAPI_V1_PREFIX);
    encoded.push_str(&hex_encode(&encrypted));
    Ok(encoded)
}

/// Decrypts a `dpapi:v1:<hex>` value. Legacy plaintext values are passed through unchanged.
pub fn unprotect_secret(stored: &str) -> PlatformResult<String> {
    let Some(encoded) = stored.strip_prefix(DPAPI_V1_PREFIX) else {
        return Ok(stored.to_string());
    };
    let ciphertext = hex_decode(encoded)?;
    let plaintext = unprotect_bytes_windows(&ciphertext)?;
    String::from_utf8(plaintext)
        .map_err(|_| PlatformError::InvalidInput("Decrypted secret is not valid UTF-8".into()))
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        if let Some(hi) = HEX.get(usize::from(byte >> 4)) {
            out.push(char::from(*hi));
        }
        if let Some(lo) = HEX.get(usize::from(byte & 0x0f)) {
            out.push(char::from(*lo));
        }
    }
    out
}

fn hex_decode(input: &str) -> PlatformResult<Vec<u8>> {
    let bytes = input.as_bytes();
    if bytes.len() % 2 != 0 {
        return Err(PlatformError::InvalidInput(
            "Encrypted secret has invalid hex length".into(),
        ));
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut idx = 0usize;
    while idx < bytes.len() {
        let hi = bytes
            .get(idx)
            .copied()
            .and_then(hex_nibble)
            .ok_or_else(|| {
                PlatformError::InvalidInput("Encrypted secret has invalid hex".into())
            })?;
        let lo = bytes
            .get(idx + 1)
            .copied()
            .and_then(hex_nibble)
            .ok_or_else(|| {
                PlatformError::InvalidInput("Encrypted secret has invalid hex".into())
            })?;
        out.push((hi << 4) | lo);
        idx += 2;
    }
    Ok(out)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
fn protect_bytes_windows(plaintext: &[u8]) -> PlatformResult<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let len = u32::try_from(plaintext.len())
        .map_err(|_| PlatformError::InvalidInput("Secret is too large to protect".into()))?;
    let data_in = CRYPT_INTEGER_BLOB {
        cbData: len,
        pbData: plaintext.as_ptr() as *mut u8,
    };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    // SAFETY: `data_in` points at `plaintext` for exactly `cbData` bytes for the duration of the
    // call. `data_out` is a valid writable out-parameter. On success DPAPI allocates `pbData` with
    // LocalAlloc; every path below frees it with LocalFree exactly once when non-null.
    let status = unsafe {
        CryptProtectData(
            &data_in,
            windows::core::PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
    };
    if let Err(err) = status {
        if !data_out.pbData.is_null() {
            // SAFETY: `pbData` is non-null and was allocated by DPAPI above; free it once.
            let _ = unsafe { LocalFree(HLOCAL(data_out.pbData.cast())) };
        }
        return Err(PlatformError::Win32 {
            code: err.code().0 as u32,
            message: format!("CryptProtectData failed: {}", err),
        });
    }

    let output = if data_out.pbData.is_null() {
        Vec::new()
    } else {
        let out_len = usize::try_from(data_out.cbData).unwrap_or(0);
        // SAFETY: DPAPI wrote `cbData` bytes into the non-null `pbData` buffer allocated above.
        let slice = unsafe { std::slice::from_raw_parts(data_out.pbData, out_len) };
        slice.to_vec()
    };

    if !data_out.pbData.is_null() {
        // SAFETY: `pbData` was allocated by CryptProtectData with LocalAlloc and has been copied;
        // free it exactly once here.
        let _ = unsafe { LocalFree(HLOCAL(data_out.pbData.cast())) };
    }
    Ok(output)
}

#[cfg(target_os = "windows")]
fn unprotect_bytes_windows(ciphertext: &[u8]) -> PlatformResult<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let len = u32::try_from(ciphertext.len())
        .map_err(|_| PlatformError::InvalidInput("Encrypted secret is too large".into()))?;
    let data_in = CRYPT_INTEGER_BLOB {
        cbData: len,
        pbData: ciphertext.as_ptr() as *mut u8,
    };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    // SAFETY: `data_in` points at `ciphertext` for exactly `cbData` bytes for the duration of the
    // call. `data_out` is a valid writable out-parameter. On success DPAPI allocates `pbData` with
    // LocalAlloc; every path below frees it with LocalFree exactly once when non-null.
    let status = unsafe {
        CryptUnprotectData(
            &data_in,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
    };
    if let Err(err) = status {
        if !data_out.pbData.is_null() {
            // SAFETY: `pbData` is non-null and was allocated by DPAPI above; free it once.
            let _ = unsafe { LocalFree(HLOCAL(data_out.pbData.cast())) };
        }
        return Err(PlatformError::Win32 {
            code: err.code().0 as u32,
            message: format!("CryptUnprotectData failed: {}", err),
        });
    }

    let output = if data_out.pbData.is_null() {
        Vec::new()
    } else {
        let out_len = usize::try_from(data_out.cbData).unwrap_or(0);
        // SAFETY: DPAPI wrote `cbData` bytes into the non-null `pbData` buffer allocated above.
        let slice = unsafe { std::slice::from_raw_parts(data_out.pbData, out_len) };
        slice.to_vec()
    };

    if !data_out.pbData.is_null() {
        // SAFETY: `pbData` was allocated by CryptUnprotectData with LocalAlloc and has been copied;
        // free it exactly once here.
        let _ = unsafe { LocalFree(HLOCAL(data_out.pbData.cast())) };
    }
    Ok(output)
}

#[cfg(not(target_os = "windows"))]
fn protect_bytes_windows(_plaintext: &[u8]) -> PlatformResult<Vec<u8>> {
    Err(PlatformError::Win32 {
        code: 1,
        message: "Windows DPAPI is not available on this platform".into(),
    })
}

#[cfg(not(target_os = "windows"))]
fn unprotect_bytes_windows(_ciphertext: &[u8]) -> PlatformResult<Vec<u8>> {
    Err(PlatformError::Win32 {
        code: 1,
        message: "Windows DPAPI is not available on this platform".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "windows")]
    #[test]
    fn dpapi_round_trip_encrypts_and_decrypts() -> PlatformResult<()> {
        let plaintext = "sk-ant-test-secret-1234567890";
        let stored = protect_secret(plaintext)?;
        assert!(stored.starts_with(DPAPI_V1_PREFIX));
        assert!(!stored.contains(plaintext));
        assert_eq!(unprotect_secret(&stored)?, plaintext);
        Ok(())
    }

    #[test]
    fn legacy_plaintext_is_passed_through_unchanged() -> PlatformResult<()> {
        assert_eq!(unprotect_secret("legacy-plain-key")?, "legacy-plain-key");
        assert_eq!(unprotect_secret("")?, "");
        Ok(())
    }

    #[test]
    fn corrupted_ciphertext_returns_error() {
        assert!(unprotect_secret("dpapi:v1:not-hex!").is_err());
        assert!(unprotect_secret("dpapi:v1:abc").is_err());
        assert!(unprotect_secret("dpapi:v1:00112233445566778899aabbccddeeff").is_err());
    }
}
