// theme-lint: 0
//! Per-user DPAPI for the Windows desktop package. No application-managed key.
#[cfg(windows)]
const MAGIC: &[u8] = b"ZCN2\x00";

#[cfg(windows)]
fn transform(input: &[u8], seal: bool) -> Result<Vec<u8>, ()> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    };
    let src = CRYPT_INTEGER_BLOB {
        cbData: input.len().try_into().map_err(|_| ())?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // SAFETY: DPAPI borrows the read-only input for this call. It allocates the
    // output through LocalAlloc. Copy it before releasing it, including on error.
    unsafe {
        let ok = if seal {
            CryptProtectData(
                &src,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &src,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if out.pbData.is_null() {
            return Err(());
        }
        let result = if ok != 0 && out.cbData <= 48 * 1024 * 1024 {
            Ok(std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec())
        } else {
            Err(())
        };
        LocalFree(out.pbData.cast());
        result
    }
}

pub(super) fn seal(data: &[u8]) -> Result<Vec<u8>, ()> {
    #[cfg(windows)]
    {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(transform(data, true)?);
        Ok(bytes)
    }
    #[cfg(not(windows))]
    {
        Ok(data.to_vec())
    }
}

pub(super) fn open(data: &[u8]) -> Result<Vec<u8>, ()> {
    #[cfg(windows)]
    if let Some(ciphertext) = data.strip_prefix(MAGIC) {
        return transform(ciphertext, false);
    }
    // v1 JSON is validated by the archive before atomic migration.
    Ok(data.to_vec())
}

#[cfg(all(test, windows))]
#[test]
fn windows_history_is_protected_and_detects_tampering() {
    let data = b"the user's private selection";
    let mut blob = seal(data).unwrap();
    assert!(!blob.windows(data.len()).any(|s| s == data));
    assert_eq!(open(&blob).unwrap(), data);
    *blob.last_mut().unwrap() ^= 1;
    assert!(open(&blob).is_err());
    assert_eq!(open(b"[]").unwrap(), b"[]");
}
