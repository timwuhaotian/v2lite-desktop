//! `vless://uuid@server:port?参数#备注`，支持 Reality 与 ws / gRPC 传输。

use serde_json::Value;

use super::{
    LinkError, Node, build_tls, err, first_nonempty, grpc_transport, node_name, parse_port,
    parse_query,
    pct, split_parts, ws_transport,
};

pub(super) fn parse(rest: &str) -> Result<Node, LinkError> {
    let parts = split_parts(rest)?;
    if parts.userinfo.is_empty() {
        return Err(err("vless 链接缺少 UUID"));
    }
    let uuid = pct(parts.userinfo);
    let server = parts.host;
    let port = parse_port(parts.port)?;
    let name = node_name(parts.fragment, server, port);
    let query = parse_query(parts.query);

    let mut outbound = serde_json::json!({
        "type": "vless",
        "tag": "proxy",
        "server": server,
        "server_port": port,
        "uuid": uuid,
    });

    if let Some(flow) = query
        .get("flow")
        .map(String::as_str)
        .filter(|f| !f.trim().is_empty())
    {
        outbound["flow"] = Value::String(flow.trim().to_string());
    }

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

    let security = query.get("security").map_or("", String::as_str);
    match security.trim() {
        "" | "none" => {}
        "tls" => {
            let sni = first_nonempty(query.get("sni").map(String::as_str), None, server);
            let fp = query
                .get("fp")
                .map(String::as_str)
                .filter(|s| !s.trim().is_empty());
            outbound["tls"] = build_tls(sni, fp, None);
        }
        "reality" => {
            let pbk = query
                .get("pbk")
                .map(String::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| err("Reality 节点缺少 pbk（公钥）"))?;
            let sid = query.get("sid").map_or("", String::as_str);
            let sni = first_nonempty(query.get("sni").map(String::as_str), None, server);
            let fp = query
                .get("fp")
                .map(String::as_str)
                .filter(|s| !s.trim().is_empty());
            outbound["tls"] = build_tls(sni, fp, Some((pbk, sid)));
        }
        other => {
            return Err(err(format!(
                "无法识别的 security 参数：{other}，请换用 TLS / Reality 节点"
            )));
        }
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

    // Reality + TCP + xtls-rprx-vision，fragment 为 URL-encoded 中文
    const VLESS_REALITY: &str = "vless://b831381d-6324-4d53-ad4f-8cda48b30811@reality.example.com:443?encryption=none&flow=xtls-rprx-vision&security=reality&sni=www.apple.com&fp=chrome&pbk=9QUZ6M2mSJmSfb9AY2LL4wQG69_yl5FhAFxQPCtZK3s&sid=abcd1234#%E5%8F%B0%E6%B9%BE-Reality";

    // ws + tls，fragment 为 URL-encoded 中文
    const VLESS_WS: &str = "vless://b831381d-6324-4d53-ad4f-8cda48b30811@ws.example.com:8443?encryption=none&security=tls&sni=ws.example.com&type=ws&path=%2Fvless&host=cdn.example.com#%E9%A6%99%E6%B8%AF-WS";

    // Reality + gRPC
    const VLESS_GRPC: &str = "vless://3d0d9ec5-97f4-4e4c-9d1a-2f2b8a4c7e10@gr.example.com:443?encryption=none&security=reality&sni=gr.example.com&fp=chrome&pbk=PUBLIC_KEY&sid=1a2b3c4d&type=grpc&serviceName=grpc-svc#grpc";

    #[test]
    fn vless_reality_tcp() -> Result<(), LinkError> {
        let node = parse_link(VLESS_REALITY)?;
        assert_eq!(node.name, "台湾-Reality");
        assert_eq!(node.server, "reality.example.com");
        assert_eq!(node.port, 443);
        assert_eq!(node.outbound["type"].as_str(), Some("vless"));
        assert_eq!(node.outbound["tag"].as_str(), Some("proxy"));
        assert_eq!(
            node.outbound["uuid"].as_str(),
            Some("b831381d-6324-4d53-ad4f-8cda48b30811")
        );
        assert_eq!(node.outbound["flow"].as_str(), Some("xtls-rprx-vision"));
        assert_eq!(node.outbound["tls"]["enabled"].as_bool(), Some(true));
        assert_eq!(
            node.outbound["tls"]["server_name"].as_str(),
            Some("www.apple.com")
        );
        assert_eq!(
            node.outbound["tls"]["reality"]["enabled"].as_bool(),
            Some(true)
        );
        assert_eq!(
            node.outbound["tls"]["reality"]["public_key"].as_str(),
            Some("9QUZ6M2mSJmSfb9AY2LL4wQG69_yl5FhAFxQPCtZK3s")
        );
        assert_eq!(
            node.outbound["tls"]["reality"]["short_id"].as_str(),
            Some("abcd1234")
        );
        assert_eq!(
            node.outbound["tls"]["utls"]["fingerprint"].as_str(),
            Some("chrome")
        );
        assert!(node.outbound.get("transport").is_none());
        Ok(())
    }

    #[test]
    fn vless_ws_tls() -> Result<(), LinkError> {
        let node = parse_link(VLESS_WS)?;
        assert_eq!(node.name, "香港-WS");
        assert_eq!(node.server, "ws.example.com");
        assert_eq!(node.port, 8443);
        assert_eq!(node.outbound["type"].as_str(), Some("vless"));
        assert_eq!(node.outbound["transport"]["path"].as_str(), Some("/vless"));
        assert_eq!(
            node.outbound["transport"]["headers"]["Host"].as_str(),
            Some("cdn.example.com")
        );
        assert_eq!(node.outbound["tls"]["enabled"].as_bool(), Some(true));
        assert_eq!(
            node.outbound["tls"]["server_name"].as_str(),
            Some("ws.example.com")
        );
        Ok(())
    }

    #[test]
    fn vless_grpc_reality() -> Result<(), LinkError> {
        let node = parse_link(VLESS_GRPC)?;
        assert_eq!(node.name, "grpc");
        assert_eq!(node.outbound["type"].as_str(), Some("vless"));
        assert_eq!(
            node.outbound["transport"]["service_name"].as_str(),
            Some("grpc-svc")
        );
        assert_eq!(
            node.outbound["tls"]["reality"]["public_key"].as_str(),
            Some("PUBLIC_KEY")
        );
        assert_eq!(
            node.outbound["tls"]["reality"]["short_id"].as_str(),
            Some("1a2b3c4d")
        );
        Ok(())
    }

    #[test]
    fn vless_reality_missing_pbk() {
        let link = "vless://uuid@example.com:443?security=reality&sni=example.com#x";
        let Err(err) = parse_link(link) else {
            panic!("应当失败")
        };
        assert!(err.to_string().contains("缺少 pbk"));
    }
}
