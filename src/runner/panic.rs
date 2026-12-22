use sha2::{Digest, Sha256};

// The native default hook emits one of two headers. Reject ambiguous logs.
pub(super) fn fingerprint(stderr: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(stderr).ok()?;
    let mut headers = text
        .lines()
        .filter(|l| l.starts_with("panicked at ") || l.starts_with("panicked: "));
    let header = headers.next()?;
    if headers.next().is_some() || header.len() > 4096 {
        return None;
    }
    if let Some(site) = header.strip_prefix("panicked at ") {
        let site = site.strip_suffix(':')?;
        let mut parts = site.rsplitn(3, ':');
        for _ in 0..2 {
            if parts.next()?.parse::<u32>().ok()? == 0 {
                return None;
            }
        }
        return (!parts.next()?.trim().is_empty()).then(|| format!("location:{site}"));
    }

    let message = header.strip_prefix("panicked: ")?.trim();
    if message == "Box<dyn Any>" || message.chars().filter(|c| c.is_alphabetic()).count() < 6 {
        return None;
    }
    // Avoid persisting the panic payload. Mask runs of digits, including
    // changing index values, while retaining the surrounding text.
    let mut normalized = String::new();
    let mut number = false;
    for c in message.chars() {
        if c.is_ascii_digit() {
            if !number {
                normalized.push('#');
            }
            number = true;
        } else {
            normalized.push(c);
            number = false;
        }
    }
    Some(format!("message:{:x}", Sha256::digest(normalized)))
}
