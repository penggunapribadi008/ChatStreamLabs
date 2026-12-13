//! Personal Windows builds only. Never enumerate credentials or write credentials from the web UI.
#[cfg(any(windows, test))]
fn decode(blob: &[u8]) -> Option<String> {
    // Windows generic passwords use UTF-16LE. Accept only the Desktop secret format.
    if blob.len() % 2 != 0 || blob.len() > 272 {
        return None;
    }
    let mut pairs = blob.chunks_exact(2);
    if !pairs
        .clone()
        .all(|p| p[1] == 0 && (p[0].is_ascii_alphanumeric() || matches!(p[0], b'-' | b'_')))
    {
        return None;
    }
    let value: String = pairs.by_ref().map(|p| char::from(p[0])).collect();
    if !(16..=128).contains(&value.strip_prefix("GOCSPX-")?.len()) {
        return None;
    }
    Some(value)
}

#[cfg(windows)]
pub(super) fn read(client: &str) -> Option<String> {
    use windows_sys::Win32::Security::Credentials::{CredFree, CredReadW, CRED_TYPE_GENERIC};
    let target: Vec<u16> = "ChatStreamLabs.YouTube".encode_utf16().chain([0]).collect();
    let mut ptr = std::ptr::null_mut();
    // SAFETY: CredReadW returns a single owned allocation including the terminated
    // username and byte-counted blob. Copy the result before freeing it once.
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 || ptr.is_null() {
            return None;
        }
        let c = &*ptr;
        let result = if c.UserName.is_null()
            || c.CredentialBlob.is_null()
            || !client
                .encode_utf16()
                .chain([0])
                .enumerate()
                .all(|(i, expected)| *c.UserName.add(i) == expected)
        {
            None
        } else {
            decode(std::slice::from_raw_parts(
                c.CredentialBlob,
                c.CredentialBlobSize as usize,
            ))
        };
        CredFree(ptr.cast());
        result
    }
}

#[cfg(not(windows))]
pub(super) fn read(_: &str) -> Option<String> {
    None
}

#[test]
fn accepts_only_desktop_passwords() {
    let encode = |s: &str| {
        s.encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>()
    };
    let sample = format!("GOCSPX-{}", "a_1-".repeat(6));
    assert_eq!(decode(&encode(&sample)), Some(sample));
    for invalid in [
        "",
        "GOCSPX-short",
        "invalid-1234567890123456",
        "GOCSPX-1234567890123456 ",
    ] {
        assert!(decode(&encode(invalid)).is_none());
    }
    assert!(decode(&[1]).is_none());
}
