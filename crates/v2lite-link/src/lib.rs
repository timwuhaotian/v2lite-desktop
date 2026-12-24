//! v2lite-link：把 v2rayN 分享链接解析成 sing-box outbound JSON。
//!
//! 支持四种协议：
//! - `vmess://`：Base64 编码的 JSON（v2rayN 格式）
//! - `vless://`：支持 Reality（pbk/fp/sni）与 ws / gRPC 传输
//! - `ss://`：SIP002 与 legacy Base64 两种写法
//! - `trojan://`
//!
//! 节点名取链接的 remark / fragment（URL 解码），缺省为 `server:port`；
//! outbound 的 `tag` 固定为 `"proxy"`。

use std::collections::HashMap;

use serde_json::Value;

mod ss;
mod trojan;
mod vless;
mod vmess;
/// 从分享链接解析出的节点。
#[derive(Clone, Debug)]
pub struct Node {
    /// 节点名（remark / fragment，URL 解码），缺省为 `server:port`。
    pub name: String,
    /// 服务器地址。
    pub server: String,
    /// 服务器端口。
    pub port: u16,
    /// sing-box outbound JSON，`tag` 固定为 `"proxy"`。
    pub outbound: Value,
}

/// 解析错误，`Display` 是面向小白的中文说明。
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    /// 多行文本中某一行无法解析。
    #[error("第 {line} 行无法识别：{detail}")]
    InvalidLine {
        /// 出错的行号（从 1 开始）。
        line: usize,
        /// 具体原因。
        detail: String,
    },
    /// 协议不是 vmess / vless / ss / trojan。
    #[error("不支持的协议：{scheme}，目前支持 vmess / vless / ss / trojan")]
    UnsupportedScheme {
        /// 链接里的协议名。
        scheme: String,
    },
    /// 链接内容无法解码。
    #[error("{detail}")]
    Decode {
        /// 具体原因。
        detail: String,
    },
}

/// 解析单条分享链接。
///
/// # Errors
/// 返回 [`LinkError`]：协议不支持、内容解码失败或缺少必要字段。
pub fn parse_link(link: &str) -> Result<Node, LinkError> {
    let link = link.trim();
    let (scheme, rest) = link
        .split_once("://")
        .ok_or_else(|| err("链接里找不到“://”，不是有效的分享链接"))?;
    let scheme = scheme.trim();
    let rest = rest.trim();
    if scheme.eq_ignore_ascii_case("vmess") {
        vmess::parse(rest)
    } else if scheme.eq_ignore_ascii_case("vless") {
        vless::parse(rest)
    } else if scheme.eq_ignore_ascii_case("ss") {
        ss::parse(rest)
    } else if scheme.eq_ignore_ascii_case("trojan") {
        trojan::parse(rest)
    } else {
        Err(LinkError::UnsupportedScheme {
            scheme: scheme.to_string(),
        })
    }
}

/// 解析多行分享链接文本：空行与 `#` 开头的注释行跳过。
///
/// # Errors
/// 任一行解析失败时返回 [`LinkError::InvalidLine`]，行号为该行在原文中的位置。
pub fn parse_links(text: &str) -> Result<Vec<Node>, LinkError> {
    let mut nodes = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match parse_link(line) {
            Ok(node) => nodes.push(node),
            Err(e) => {
                return Err(LinkError::InvalidLine {
                    line: idx + 1,
                    detail: e.to_string(),
                });
            }
        }
    }
    Ok(nodes)
}

// ---------- 内部工具 ----------

pub(crate) fn err(detail: impl Into<String>) -> LinkError {
    LinkError::Decode {
        detail: detail.into(),
    }
}

/// 百分号解码（fragment / query / userinfo 用）。
pub(crate) fn pct(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .into_owned()
}

/// 容错的 Base64 解码：忽略空白与填充，标准与 URL-safe 字母表都接受。
pub(crate) fn b64_decode(label: &str, input: &str) -> Result<Vec<u8>, LinkError> {
    use base64::Engine as _;
    use base64::alphabet;
    use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() {
        return Err(err(format!("{label}的 Base64 内容为空")));
    }
    let config = || {
        GeneralPurposeConfig::new()
            .with_encode_padding(false)
            .with_decode_padding_mode(DecodePaddingMode::Indifferent)
            .with_decode_allow_trailing_bits(true)
    };
    let std_engine = GeneralPurpose::new(&alphabet::STANDARD, config());
    let url_engine = GeneralPurpose::new(&alphabet::URL_SAFE, config());
    std_engine
        .decode(&cleaned)
        .or_else(|_| url_engine.decode(&cleaned))
        .map_err(|_| err(format!("{label}的 Base64 解码失败，请检查链接是否完整")))
}

/// 容错 Base64 解码并按 UTF-8 文本返回。
pub(crate) fn b64_decode_str(label: &str, input: &str) -> Result<String, LinkError> {
    let bytes = b64_decode(label, input)?;
    String::from_utf8(bytes).map_err(|_| err(format!("{label}解码后不是有效文本")))
}

/// 解析 query 串（`a=1&b=2`），键值都做百分号解码。
pub(crate) fn parse_query(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        map.insert(pct(k), pct(v));
    }
    map
}

/// `userinfo@host:port?query#fragment` 拆分结果（均为未解码原文）。
pub(crate) struct Parts<'a> {
    pub userinfo: &'a str,
    pub host: &'a str,
    pub port: &'a str,
    pub query: &'a str,
    pub fragment: &'a str,
}

pub(crate) fn split_parts(rest: &str) -> Result<Parts<'_>, LinkError> {
    let (rest, fragment) = match rest.split_once('#') {
        Some((a, b)) => (a, b),
        None => (rest, ""),
    };
    let (rest, query) = match rest.split_once('?') {
        Some((a, b)) => (a, b),
        None => (rest, ""),
    };
    let (userinfo, hostport) = match rest.rsplit_once('@') {
        Some((a, b)) => (a, b),
        None => ("", rest),
    };
    let (host, port) = split_hostport(hostport)?;
    Ok(Parts {
        userinfo,
        host,
        port,
        query,
        fragment,
    })
}

/// 拆 `host:port`，支持 `[IPv6]:port`。
pub(crate) fn split_hostport(hostport: &str) -> Result<(&str, &str), LinkError> {
    if let Some(rest) = hostport.strip_prefix('[') {
        let (host, tail) = rest
            .split_once(']')
            .ok_or_else(|| err("IPv6 地址缺少右括号“]”"))?;
        if host.is_empty() {
            return Err(err("缺少服务器地址"));
        }
        Ok((host, tail.strip_prefix(':').unwrap_or("")))
    } else {
        match hostport.rsplit_once(':') {
            Some((host, port)) if !host.is_empty() => Ok((host, port)),
            Some(_) => Err(err("缺少服务器地址")),
            None => Err(err("缺少“:端口”，无法识别服务器地址")),
        }
    }
}

pub(crate) fn parse_port(port: &str) -> Result<u16, LinkError> {
    if port.is_empty() {
        return Err(err("缺少端口号"));
    }
    port.parse::<u16>()
        .map_err(|_| err(format!("端口号“{port}”无效")))
}

/// 节点名：fragment（URL 解码），缺省 `host:port`。
pub(crate) fn node_name(fragment: &str, host: &str, port: u16) -> String {
    let name = pct(fragment).trim().to_string();
    if name.is_empty() {
        format!("{host}:{port}")
    } else {
        name
    }
}

/// 取第一个非空白值，否则 fallback。
pub(crate) fn first_nonempty<'a>(
    a: Option<&'a str>,
    b: Option<&'a str>,
    fallback: &'a str,
) -> &'a str {
    for s in [a, b].into_iter().flatten() {
        if !s.trim().is_empty() {
            return s.trim();
        }
    }
    fallback
}

/// ws 传输（sing-box 的 `transport` 字段）。
pub(crate) fn ws_transport(path: &str, host: &str) -> Value {
    let mut opts = serde_json::Map::new();
    opts.insert("type".to_string(), Value::String("ws".to_string()));
    let path = path.trim();
    opts.insert(
        "path".to_string(),
        Value::String(if path.is_empty() {
            "/".to_string()
        } else {
            path.to_string()
        }),
    );
    let host = host.trim();
    if !host.is_empty() {
        let host = host.split(',').next().unwrap_or(host);
        opts.insert("headers".to_string(), serde_json::json!({ "Host": host }));
    }
    Value::Object(opts)
}

/// gRPC 传输（sing-box 的 `transport` 字段）。
pub(crate) fn grpc_transport(service: &str) -> Value {
    serde_json::json!({ "type": "grpc", "service_name": service.trim() })
}

/// TLS 选项（可带 utls 指纹与 reality 公钥/短 ID）。
pub(crate) fn build_tls(
    server_name: &str,
    fingerprint: Option<&str>,
    reality: Option<(&str, &str)>,
) -> Value {
    let mut tls = serde_json::Map::new();
    tls.insert("enabled".to_string(), Value::Bool(true));
    if !server_name.is_empty() {
        tls.insert(
            "server_name".to_string(),
            Value::String(server_name.to_string()),
        );
    }
    if let Some(fp) = fingerprint.filter(|fp| !fp.trim().is_empty()) {
        tls.insert(
            "utls".to_string(),
            serde_json::json!({ "enabled": true, "fingerprint": fp.trim() }),
        );
    }
    if let Some((public_key, short_id)) = reality {
        tls.insert(
            "reality".to_string(),
            serde_json::json!({
                "enabled": true,
                "public_key": public_key,
                "short_id": short_id,
            }),
        );
    }
    Value::Object(tls)
}

#[cfg(test)]
mod tests {
    use super::{LinkError, parse_link, parse_links};

    #[test]
    fn parse_links_skips_blank_and_comment() -> Result<(), LinkError> {
        let text = "\
# 我的订阅
ss://YWVzLTI1Ni1nY206dGVzdC1wYXNzLTEyMw@ss.example.com:8388#%E6%97%A5%E6%9C%AC-SS

  # 缩进注释
trojan://password123@tw.example.com:2053?sni=tw.example.com#%E5%8F%B0%E6%B9%BE
";
        let nodes = parse_links(text)?;
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].name, "日本-SS");
        assert_eq!(nodes[1].name, "台湾");
        Ok(())
    }

    #[test]
    fn parse_links_reports_error_line() {
        let text = "trojan://pw@a.example.com:443#ok\n\n# 注释\nftp://example.com:21";
        let err = match parse_links(text) {
            Err(e) => e,
            Ok(nodes) => panic!("应当失败，实际解析出 {} 个节点", nodes.len()),
        };
        let msg = err.to_string();
        assert!(msg.starts_with("第 4 行"), "实际错误：{msg}");
        assert!(msg.contains("不支持的协议"), "实际错误：{msg}");
    }

    #[test]
    fn name_defaults_to_server_port() -> Result<(), LinkError> {
        let node = parse_link("ss://YWVzLTI1Ni1nY206dGVzdC1wYXNzLTEyMw@ss.example.com:8388")?;
        assert_eq!(node.name, "ss.example.com:8388");
        Ok(())
    }

    #[test]
    fn missing_scheme_is_rejected() {
        let Err(err) = parse_link("就是一段普通文字") else {
            panic!("应当失败")
        };
        assert!(err.to_string().contains("找不到“://”"));
    }

    #[test]
    fn unsupported_scheme_is_rejected() {
        let Err(err) = parse_link("http://example.com:80") else {
            panic!("应当失败")
        };
        match &err {
            LinkError::UnsupportedScheme { scheme } => assert_eq!(scheme, "http"),
            other => panic!("错误类型不对：{other:?}"),
        }
        assert!(err.to_string().contains("不支持的协议"));
    }
}
