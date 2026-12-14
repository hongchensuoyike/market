//! AWS Signature Version 4: what R2's S3 endpoint checks on every request.
//!
//! Everything here is deterministic and clock-free — the caller passes the moment it signs —
//! so a published signing vector is a test, not a fixture.

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

/// One request to sign. `headers` are extra *signed* headers (lowercase names, in any order);
/// the caller's own headers that are not listed here are sent unsigned.
pub struct Request<'a> {
    pub method: &'a str,
    /// The path as the request sends it; `sign` encodes it the way the canonical request wants.
    pub path: &'a str,
    pub payload: &'a [u8],
    /// The endpoint's host, without a scheme or port.
    pub host: &'a str,
    /// `auto` for R2, `us-east-1` for AWS.
    pub region: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub access_key: &'a str,
    pub secret: &'a str,
    /// Unix milliseconds: the moment `x-amz-date` carries.
    pub at_ms: u64,
}

/// The headers a signed request carries.
pub struct Signed {
    /// `x-amz-date`, `YYYYMMDDTHHMMSSZ`.
    pub amz_date: String,
    /// `x-amz-content-sha256`: the lowercase hex digest of the body.
    pub payload_hash: String,
    /// The `Authorization` header's value.
    pub authorization: String,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub fn sign(request: &Request<'_>) -> Signed {
    let amz_date = amz_date(request.at_ms);
    let date = &amz_date[..8];
    let payload_hash = sha256_hex(request.payload);

    // The canonical request lists every signed header, lowercased and sorted by name, with its
    // value trimmed and each line ending in a newline.
    let mut headers: Vec<(&str, &str)> = Vec::with_capacity(request.headers.len() + 3);
    headers.push(("host", request.host));
    headers.push(("x-amz-content-sha256", &payload_hash));
    headers.push(("x-amz-date", &amz_date));
    headers.extend_from_slice(request.headers);
    headers.sort_by(|a, b| a.0.cmp(b.0));

    let mut canonical_headers = String::new();
    for (name, value) in &headers {
        canonical_headers.push_str(name);
        canonical_headers.push(':');
        canonical_headers.push_str(value.trim());
        canonical_headers.push('\n');
    }
    let signed_headers = headers
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(";");

    let canonical_request = format!(
        "{}\n{}\n\n{}\n{}\n{}",
        request.method,
        encode_path(request.path),
        canonical_headers,
        signed_headers,
        payload_hash
    );
    let scope = format!("{date}/{}/s3/aws4_request", request.region);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );

    // The signing key: the secret wrapped by the date, then the region, the service and the
    // terminator, one HMAC each.
    let mut key = format!("AWS4{}", request.secret).into_bytes();
    for part in [date, request.region, "s3", "aws4_request"] {
        key = hmac(&key, part.as_bytes()).to_vec();
    }
    let signature = hex(&hmac(&key, string_to_sign.as_bytes()));
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
        request.access_key
    );

    Signed {
        amz_date,
        payload_hash,
        authorization,
    }
}

/// `YYYYMMDDTHHMMSSZ` for a Unix millisecond count, UTC.
pub fn amz_date(at_ms: u64) -> String {
    let seconds = at_ms / 1000;
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// Days since 1970-01-01 to a calendar date (Howard Hinnant's civil_from_days).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = (z - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// One path for the canonical request: every byte outside the unreserved set becomes `%XX`,
/// and the separators stay as they are.
fn encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn hmac(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(data);
    let bytes = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    out
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The GET example from AWS's published SigV4 test suite: one signed header beside the
    /// host, the empty payload and the date, and the signature the docs print for it.
    #[test]
    fn the_published_s3_get_example_signs_the_same_way() {
        let signed = sign(&Request {
            method: "GET",
            path: "/test.txt",
            payload: b"",
            host: "examplebucket.s3.amazonaws.com",
            region: "us-east-1",
            headers: &[("range", "bytes=0-9")],
            access_key: "AKIAIOSFODNN7EXAMPLE",
            secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            at_ms: 1_369_353_600_000,
        });
        assert_eq!(signed.amz_date, "20130524T000000Z");
        assert_eq!(
            signed.payload_hash,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert!(signed
            .authorization
            .ends_with("Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"));
        assert!(signed.authorization.contains(
            "Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request"
        ));
        assert!(signed
            .authorization
            .contains("SignedHeaders=host;range;x-amz-content-sha256;x-amz-date"));
    }

    #[test]
    fn the_date_is_utc_and_the_digest_is_lowercase_hex() {
        assert_eq!(amz_date(0), "19700101T000000Z");
        assert_eq!(amz_date(1_700_000_000_000), "20231114T221320Z");
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_path_is_encoded_per_segment_and_keeps_its_slashes() {
        assert_eq!(encode_path("/market/watchlist.json"), "/market/watchlist.json");
        assert_eq!(encode_path("/a b/c d.json"), "/a%20b/c%20d.json");
    }
}
