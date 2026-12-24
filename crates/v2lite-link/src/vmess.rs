//! `vmess://`：Base64 编码的 JSON（v2rayN 格式）。

use serde_json::Value;

use super::{
    LinkError, Node, b64_decode_str, build_tls, err, first_nonempty, grpc_transport, node_name,
    parse_port, ws_transport,
};

pub(super) fn parse(rest: &str) -> Result<Node, LinkError> {
    let (payload, fragment) = match rest.split_once('#') {
        Some((a, b)) => (a, b),
        None => (rest, ""),
    };
    let raw = b64_decode_str("vmess 链接", payload.trim())?;
    let cfg: Value =
        serde_json::from_str(&raw).map_err(|_| err("vmess 链接解码后不是有效的 JSON"))?;

    let server = str_field(&cfg, "add").ok_or_else(|| err("vmess 链接缺少服务器地址(add)"))?;
    let port = port_field(&cfg)?;
    let uuid = str_field(&cfg, "id").ok_or_else(|| err("vmess 链接缺少 UUID(id)"))?;
    let ps = first_nonempty(str_field(&cfg, "ps"), None, "");
    let name = if ps.is_empty() {
        node_name(fragment, server, port)
    } else {
        ps.to_string()
    };

    let mut outbound = serde_json::json!({
        "type": "vmess",
        "tag": "proxy",
        "server": server,
        "server_port": port,
        "uuid": uuid,
        "alter_id": aid_field(&cfg),
        "security": first_nonempty(str_field(&cfg, "scy"), None, "auto"),
    });

    let net = first_nonempty(str_field(&cfg, "net"), None, "tcp")
        .trim()
        .to_ascii_lowercase();
    match net.as_str() {
        "" | "tcp" => {}
        "ws" => {
            let host = first_nonempty(str_field(&cfg, "host"), None, "");
            let path = first_nonempty(str_field(&cfg, "path"), None, "");
            outbound["transport"] = ws_transport(path, host);
        }
        "grpc" => {
            let service = first_nonempty(str_field(&cfg, "path"), None, "");
            outbound["transport"] = grpc_transport(service);
        }
        other => {
            return Err(err(format!(
                "暂不支持的传输方式：{other}，请换用 TCP / WS / gRPC 节点"
            )));
        }
    }

    let tls_flag = first_nonempty(str_field(&cfg, "tls"), None, "").trim();
    if tls_flag == "tls" || tls_flag == "1" || tls_flag.eq_ignore_ascii_case("true") {
        let sni = first_nonempty(str_field(&cfg, "sni"), str_field(&cfg, "host"), server);
        let fp = str_field(&cfg, "fp").filter(|s| !s.trim().is_empty());
        outbound["tls"] = build_tls(sni, fp, None);
    }

    Ok(Node {
        name,
        server: server.to_string(),
        port,
        outbound,
    })
}

fn str_field<'a>(cfg: &'a Value, key: &str) -> Option<&'a str> {
    cfg.get(key).and_then(Value::as_str)
}

fn port_field(cfg: &Value) -> Result<u16, LinkError> {
    match cfg.get("port") {
        Some(Value::String(s)) => parse_port(s.trim()),
        Some(Value::Number(n)) => n
            .as_u64()
            .and_then(|v| u16::try_from(v).ok())
            .ok_or_else(|| err("vmess 端口(port)无效")),
        _ => Err(err("vmess 链接缺少端口(port)")),
    }
}

fn aid_field(cfg: &Value) -> u16 {
    match cfg.get("aid") {
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        Some(Value::Number(n)) => n.as_u64().and_then(|v| u16::try_from(v).ok()).unwrap_or(0),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use crate::{LinkError, parse_link};

    // v2rayN 导出的 vmess 链接，ws + tls，ps 含中文
    const VMESS_WS_TLS: &str = "vmess://eyJ2IjoiMiIsInBzIjoi6aaZ5rivLUlFUEwg5Lit6L2sIiwiYWRkIjoiaGsxLmV4YW1wbGUuY29tIiwicG9ydCI6IjQ0MyIsImlkIjoiYjgzMTM4MWQtNjMyNC00ZDUzLWFkNGYtOGNkYTQ4YjMwODExIiwiYWlkIjoiMCIsInNjeSI6ImF1dG8iLCJuZXQiOiJ3cyIsInR5cGUiOiJub25lIiwiaG9zdCI6ImhrMS5leGFtcGxlLmNvbSIsInBhdGgiOiIvcmF5IiwidGxzIjoidGxzIiwic25pIjoiaGsxLmV4YW1wbGUuY29tIiwiZnAiOiJjaHJvbWUifQ==";

    // TCP 直连、无 TLS，端口为数字型
    const VMESS_TCP: &str = "vmess://eyJ2IjoiMiIsInBzIjoi5pel5pysLeebtOi/niIsImFkZCI6ImpwLmV4YW1wbGUub3JnIiwicG9ydCI6IjgwODAiLCJpZCI6IjNkMGQ5ZWM1LTk3ZjQtNGU0Yy05ZDFhLTJmMmI4YTRjN2UxMCIsImFpZCI6IjAiLCJzY3kiOiJhdXRvIiwibmV0IjoidGNwIiwidHlwZSI6Im5vbmUiLCJ0bHMiOiIifQ==";

    // gRPC + tls
    const VMESS_GRPC: &str = "vmess://eyJ2IjoiMiIsInBzIjoi576O5Zu9LWdSUEMiLCJhZGQiOiJ1cy5leGFtcGxlLm5ldCIsInBvcnQiOiI0NDMiLCJpZCI6IjllMGExYjJjLTNkNGUtNWY2MC03MTgyLTkzYTRiNWM2ZDdlOCIsImFpZCI6IjAiLCJzY3kiOiJhdXRvIiwibmV0IjoiZ3JwYyIsInR5cGUiOiJub25lIiwicGF0aCI6InZtZXNzLWdycGMiLCJ0bHMiOiJ0bHMiLCJzbmkiOiJ1cy5leGFtcGxlLm5ldCIsImZwIjoiY2hyb21lIn0=";

    #[test]
    fn vmess_ws_tls() -> Result<(), LinkError> {
        let node = parse_link(VMESS_WS_TLS)?;
        assert_eq!(node.name, "香港-IEPL 中转");
        assert_eq!(node.server, "hk1.example.com");
        assert_eq!(node.port, 443);
        assert_eq!(node.outbound["type"].as_str(), Some("vmess"));
        assert_eq!(node.outbound["tag"].as_str(), Some("proxy"));
        assert_eq!(node.outbound["server_port"].as_u64(), Some(443));
        assert_eq!(
            node.outbound["uuid"].as_str(),
            Some("b831381d-6324-4d53-ad4f-8cda48b30811")
        );
        assert_eq!(node.outbound["alter_id"].as_u64(), Some(0));
        assert_eq!(node.outbound["security"].as_str(), Some("auto"));
        assert_eq!(node.outbound["transport"]["path"].as_str(), Some("/ray"));
        assert_eq!(
            node.outbound["transport"]["headers"]["Host"].as_str(),
            Some("hk1.example.com")
        );
        assert_eq!(node.outbound["tls"]["enabled"].as_bool(), Some(true));
        assert_eq!(
            node.outbound["tls"]["server_name"].as_str(),
            Some("hk1.example.com")
        );
        assert_eq!(
            node.outbound["tls"]["utls"]["fingerprint"].as_str(),
            Some("chrome")
        );
        Ok(())
    }

    #[test]
    fn vmess_tcp_no_tls() -> Result<(), LinkError> {
        let node = parse_link(VMESS_TCP)?;
        assert_eq!(node.name, "日本-直连");
        assert_eq!(node.server, "jp.example.org");
        assert_eq!(node.port, 8080);
        assert_eq!(node.outbound["type"].as_str(), Some("vmess"));
        assert_eq!(node.outbound["server_port"].as_u64(), Some(8080));
        assert!(node.outbound.get("tls").is_none());
        assert!(node.outbound.get("transport").is_none());
        assert!(node.outbound.get("transport").is_none());
        Ok(())
    }

    #[test]
    fn vmess_grpc_tls() -> Result<(), LinkError> {
        let node = parse_link(VMESS_GRPC)?;
        assert_eq!(node.name, "美国-gRPC");
        assert_eq!(node.outbound["type"].as_str(), Some("vmess"));
        assert_eq!(
            node.outbound["transport"]["service_name"].as_str(),
            Some("vmess-grpc")
        );
        assert_eq!(
            node.outbound["tls"]["server_name"].as_str(),
            Some("us.example.net")
        );
        Ok(())
    }

    #[test]
    fn vmess_bad_base64() {
        let Err(err) = parse_link("vmess://not-base64!!!") else {
            panic!("应当失败")
        };
        assert!(err.to_string().contains("Base64"));
    }
}
