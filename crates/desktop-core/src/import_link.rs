//! Unwrap only explicit, unprotected links. Never forward a wrapper to a resolver.
const PROTECTED: &str =
    "Ссылка зашифрована. Запросите у провайдера обычную HTTPS-ссылку на подписку.";
const INVALID: &str = "Нужна открытая ссылка подписки или конфигурации сервера.";

pub(crate) fn unwrap(raw: String) -> Result<String, String> {
    let Some((scheme, rest)) = raw.trim().split_once("://") else {
        return Ok(raw);
    };
    if !matches!(
        scheme.to_ascii_lowercase().as_str(),
        "happ" | "incy" | "v2raytun"
    ) {
        return Ok(raw);
    }
    let lower = rest.to_ascii_lowercase();
    if lower.starts_with("crypt") {
        return Err(PROTECTED.into());
    }
    let inner = ["add/", "import/", "add?url=", "import?url="]
        .iter()
        .find_map(|prefix| lower.starts_with(prefix).then(|| &rest[prefix.len()..]))
        .ok_or(INVALID)?;
    // Preserve query signatures, plus signs and percent escapes on already-plain URLs.
    let value = if inner.split_once("://").is_some_and(|(s, _)| {
        s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-'))
    }) {
        inner.to_owned()
    } else {
        percent_encoding::percent_decode_str(inner)
            .decode_utf8()
            .map_err(|_| INVALID)?
            .into_owned()
    };
    if value.chars().any(|c| c.is_control()) {
        return Err(INVALID.into());
    }
    let url = url::Url::parse(&value).map_err(|_| INVALID)?;
    match url.scheme() {
        "http" | "https"
            if url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none() =>
        {
            Ok(value)
        }
        "vless" | "vmess" | "ss" | "trojan" | "hy2" | "hysteria2" | "wg" | "wireguard" | "awg"
        | "amneziawg" | "tt" | "naive" | "naive+https" | "naive+quic" => Ok(value),
        _ => Err(INVALID.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_preserves_signature_and_encoded_decodes_once() {
        let url = "https://example.org/a+b?q=2%2B1#ok";
        assert_eq!(unwrap(format!("happ://add/{url}")).unwrap(), url);
        assert_eq!(
            unwrap("incy://add/https%3A%2F%2Fexample.org%2Fa+b%3Fq%3D2%252B1%23ok".into()).unwrap(),
            url
        );
        assert_eq!(
            unwrap("v2raytun://import/vless://abc@host:443#Name".into()).unwrap(),
            "vless://abc@host:443#Name"
        );
        assert_eq!(
            unwrap("vless://a\nvless://b".into()).unwrap(),
            "vless://a\nvless://b"
        );
    }
    #[test]
    fn protected_and_invalid_links_are_rejected_without_payload() {
        for value in [
            "incy://crypt1/private",
            "happ://crypt5/private",
            "happ://add/file:///private",
            "incy://add/https%3A%2F%2Fx%0Aprivate",
            "incy://add/happ://add/private",
        ] {
            assert!(!unwrap(value.into()).unwrap_err().contains("private"));
        }
    }
}
