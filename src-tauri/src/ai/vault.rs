//! Windows adapter. Never return the secret over IPC.
use windows_sys::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub(super) fn read(name: &str) -> Result<Option<String>, String> {
    let mut ptr = std::ptr::null_mut();
    let target = wide(name);
    // CredReadW owns the returned allocation until CredFree; copy the blob before freeing it.
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
            return match std::io::Error::last_os_error().raw_os_error() {
                Some(1168) => Ok(None),
                _ => Err("vault".into()),
            };
        }
        let entry = &*ptr;
        let key = if entry.CredentialBlob.is_null() || entry.CredentialBlobSize == 0 {
            None
        } else {
            let bytes =
                std::slice::from_raw_parts(entry.CredentialBlob, entry.CredentialBlobSize as usize);
            std::str::from_utf8(bytes).ok().map(str::to_owned)
        };
        CredFree(ptr.cast());
        key.map(Some).ok_or_else(|| "vault".into())
    }
}

pub(super) fn set(name: &str, key: &str) -> Result<(), String> {
    let mut target = wide(name);
    // The pointed-to strings and key are valid for the duration of the synchronous call.
    unsafe {
        if key.is_empty() {
            if CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) == 0
                && std::io::Error::last_os_error().raw_os_error() != Some(1168)
            {
                return Err("vault".into());
            }
        } else {
            let mut credential: CREDENTIALW = std::mem::zeroed();
            credential.Type = CRED_TYPE_GENERIC;
            credential.TargetName = target.as_mut_ptr();
            credential.Persist = CRED_PERSIST_LOCAL_MACHINE;
            credential.CredentialBlob = key.as_ptr().cast_mut();
            credential.CredentialBlobSize = key.len() as u32;
            if CredWriteW(&credential, 0) == 0 {
                return Err("vault".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn disposable_credential() {
        let name = format!("Refine-test-{}", uuid::Uuid::new_v4());
        super::set(&name, "synthetic-test-only").unwrap();
        let read = super::read(&name);
        super::set(&name, "").unwrap();
        assert_eq!(read.unwrap().as_deref(), Some("synthetic-test-only"));
        assert_eq!(super::read(&name).unwrap(), None);
    }
}
