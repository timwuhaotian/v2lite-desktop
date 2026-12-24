//! `trojan://password@server:port?参数#备注`，默认 TLS，支持 ws / gRPC 传输。

use super::{
    LinkError, Node, build_tls, err, first_nonempty, grpc_transport, node_name, parse_port,
    parse_query, pct, split_parts, ws_transport,
};

pub(super) fn parse(rest: &str) -> Result<Node, LinkError> {
    let parts = split_parts(rest)?;
    if parts.userinfo.is_empty() {
        return Err(err("trojan 链接缺少密码"));
    }
    let password = pct(parts.userinfo);
    let server = parts.host;
    let port = parse_port(parts.port)?;
    let name = node_name(parts.fragment, server, port);
    let query = parse_query(parts.query);

    let mut outbound = serde_json::json!({
        "type": "trojan",
        "tag": "proxy",
        "server": server,
        "server_port": port,
        "password": password,
    });

    let net = query.get("type").map_or("tcp", String::as_str);
    match net.trim() {
        "" | "tcp" => {}
        "ws" => {
            let path = query.get("path").map_or("", String::as_str);
            let host = query.get("host").map_or("", String::as_str);
            outbound["transport"] = ws_transport(path, host);
        }
        "grpc" => {
            let service = query
                .get("serviceName")
                .or_else(|| query.get("service_name"))
                .or_else(|| query.get("path"))
                .map_or("", String::as_str);
            outbound["transport"] = grpc_transport(service);
        }
        other => {
            return Err(err(format!(
                "暂不支持的传输方式：{other}，请换用 TCP / WS / gRPC 节点"
            )));
        }
    }

    // trojan 默认走 TLS，security=none 可关闭
    let security = query.get("security").map_or("tls", String::as_str);
    if security.trim() != "none" {
        let sni = first_nonempty(
            query.get("sni").map(String::as_str),
            query.get("peer").map(String::as_str),
            server,
        );
        let fp = query
            .get("fp")
            .map(String::as_str)
            .filter(|s| !s.trim().is_empty());
        outbound["tls"] = build_tls(sni, fp, None);
    }

    Ok(Node {
        name,
        server: server.to_string(),
        port,
        outbound,
    })
}

#[cfg(test)]
mod tests {
    use crate::{LinkError, parse_link};

    // 密码含百分号编码的 @，fragment 为 URL-encoded 中文
    const TROJAN_TLS: &str = "trojan://tr0jan-p%40ssw0rd@tro.example.com:443?sni=tro.example.com&security=tls#%E9%9F%A9%E5%9B%BD-Trojan";

    // ws + tls，fragment 为 URL-encoded 中文
    const TROJAN_WS: &str = "trojan://password123@tw.example.com:2053?sni=tw.example.com&type=ws&path=%2Ftrojan-ws&host=img.example.com#%E5%8F%B0%E6%B9%BE-Trojan-WS";

    #[test]
    fn trojan_tls() -> Result<(), LinkError> {
        let node = parse_link(TROJAN_TLS)?;
        assert_eq!(node.name, "韩国-Trojan");
        assert_eq!(node.server, "tro.example.com");
        assert_eq!(node.port, 443);
        assert_eq!(node.outbound["type"].as_str(), Some("trojan"));
        assert_eq!(node.outbound["tag"].as_str(), Some("proxy"));
        assert_eq!(node.outbound["server_port"].as_u64(), Some(443));
        assert_eq!(node.outbound["password"].as_str(), Some("tr0jan-p@ssw0rd"));
        assert_eq!(node.outbound["tls"]["enabled"].as_bool(), Some(true));
        assert_eq!(
            node.outbound["tls"]["server_name"].as_str(),
            Some("tro.example.com")
        );
        Ok(())
    }

    #[test]
    fn trojan_ws() -> Result<(), LinkError> {
        let node = parse_link(TROJAN_WS)?;
        assert_eq!(node.name, "台湾-Trojan-WS");
        assert_eq!(node.outbound["type"].as_str(), Some("trojan"));
        assert_eq!(
            node.outbound["transport"]["path"].as_str(),
            Some("/trojan-ws")
        );
        assert_eq!(
            node.outbound["transport"]["headers"]["Host"].as_str(),
            Some("img.example.com")
        );
        assert_eq!(
            node.outbound["tls"]["server_name"].as_str(),
            Some("tw.example.com")
        );
        Ok(())
    }

    #[test]
    fn trojan_no_tls() -> Result<(), LinkError> {
        let node = parse_link("trojan://pw@plain.example.com:8080?security=none")?;
        assert_eq!(node.name, "plain.example.com:8080");
        assert!(node.outbound.get("tls").is_none());
        Ok(())
    }
}
