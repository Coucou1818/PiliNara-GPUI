use md5::{Digest, Md5};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

const MIXIN_KEY_ENC_TAB: [usize; 32] = [
    46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19, 29,
    28, 14, 39, 12, 38, 41, 13,
];

pub fn extract_key_from_url(url: &str) -> String {
    let fname = url.rsplit('/').next().unwrap_or(url);
    fname.split('.').next().unwrap_or(fname).to_string()
}

pub fn get_mixin_key(img_key: &str, sub_key: &str) -> String {
    let combined: Vec<u8> = img_key.bytes().chain(sub_key.bytes()).collect();
    let mut out = String::with_capacity(32);
    for &idx in &MIXIN_KEY_ENC_TAB {
        if let Some(&b) = combined.get(idx) {
            out.push(b as char);
        }
    }
    out
}

/// RFC 3986 percent-encoding matching Bilibili's WBI `encodeURIComponent` behavior.
fn encode_wbi_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for &b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{:02X}", b));
            }
        }
    }
    out
}

/// Signs query params with `wts` and `w_rid`, returning the exact encoded query string.
pub fn sign_wbi_query(params: &[(String, String)], mixin_key: &str) -> String {
    let wts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        .to_string();

    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for (k, v) in params {
        let filtered: String = v
            .chars()
            .filter(|c| !matches!(c, '!' | '\'' | '(' | ')' | '*'))
            .collect();
        map.insert(k.clone(), filtered);
    }
    map.insert("wts".to_string(), wts);

    let query = map
        .iter()
        .map(|(k, v)| format!("{}={}", encode_wbi_component(k), encode_wbi_component(v)))
        .collect::<Vec<_>>()
        .join("&");

    let mut hasher = Md5::new();
    hasher.update(query.as_bytes());
    hasher.update(mixin_key.as_bytes());
    let digest = hasher.finalize();
    let w_rid = format!("{:x}", digest);

    format!("{query}&w_rid={w_rid}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mixin_key_derivation() {
        let img = "7cd084941338484aae1ad9425b84077c";
        let sub = "4932caff0ff746eab6f01bf08b70ac45";
        assert_eq!(get_mixin_key(img, sub), "ea1db124af3c7062474693fa704f4ff8");
    }

    #[test]
    fn test_sign_wbi_contains_rid_and_wts() {
        let q = sign_wbi_query(
            &[("bvid".into(), "BV1xx411c7mD".into()), ("cid".into(), "12345".into())],
            "ea1db124af3c7062474693fa704f4ff8",
        );
        assert!(q.contains("bvid=BV1xx411c7mD"));
        assert!(q.contains("&wts="));
        assert!(q.contains("&w_rid="));
    }
}
