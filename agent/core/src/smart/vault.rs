//! T80.0: the sign-in is kept only in the Windows Credential Manager. One credential holds 2560 bytes at most, so a longer
//! record is kept in parts.

#[cfg(windows)]
mod windows_vault {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Security::Credentials::{CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC};

    const PART: usize = 2500;
    const MOST_PARTS: usize = 8;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn read_one(target: &str) -> Option<Vec<u8>> {
        let name = wide(target);
        let mut found: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: the name ends with a zero; what is given back is copied and freed.
        unsafe {
            CredReadW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None, &mut found).ok()?;
            let c = &*found;
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
            CredFree(found.cast_const().cast());
            Some(bytes)
        }
    }

    fn delete_one(target: &str) -> bool {
        let name = wide(target);
        // SAFETY: the name ends with a zero.
        unsafe { CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None).is_ok() }
    }

    pub fn read(name: &str) -> Option<String> {
        let mut all = Vec::new();
        for n in 0..MOST_PARTS {
            match read_one(&format!("{name}/{n}")) {
                Some(part) => all.extend(part),
                None => break,
            }
        }
        String::from_utf8(all).ok().filter(|s| !s.is_empty())
    }

    pub fn write(name: &str, value: &str) -> Result<(), String> {
        if value.len() > PART * MOST_PARTS {
            return Err("the sign-in record is too long to keep".into());
        }
        delete(name);
        for (n, part) in value.as_bytes().chunks(PART).enumerate() {
            let (mut target, mut user, mut blob) = (wide(&format!("{name}/{n}")), wide("Aisana"), part.to_vec());
            let credential = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: PWSTR(target.as_mut_ptr()),
                CredentialBlobSize: blob.len() as u32,
                CredentialBlob: blob.as_mut_ptr(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                UserName: PWSTR(user.as_mut_ptr()),
                ..Default::default()
            };
            // SAFETY: every pointer of the record lives through the call.
            unsafe { CredWriteW(&credential, 0) }.map_err(|e| format!("Windows did not keep the sign-in: {e}"))?;
        }
        Ok(())
    }

    pub fn delete(name: &str) {
        for n in 0..MOST_PARTS {
            delete_one(&format!("{name}/{n}"));
        }
    }
}

#[cfg(windows)]
pub use windows_vault::{delete, read, write};

#[cfg(not(windows))]
pub fn read(_: &str) -> Option<String> {
    None
}
#[cfg(not(windows))]
pub fn write(_: &str, _: &str) -> Result<(), String> {
    Err("not on this system".into())
}
#[cfg(not(windows))]
pub fn delete(_: &str) {}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn a_long_record_comes_back_whole() {
        let name = format!("Aisana-test-{}", rand::random::<u32>());
        let value = "токен-".repeat(800);
        super::write(&name, &value).unwrap();
        let back = super::read(&name);
        super::delete(&name);
        assert_eq!(back.as_deref(), Some(value.as_str()));
        assert_eq!(super::read(&name), None);
    }
}
