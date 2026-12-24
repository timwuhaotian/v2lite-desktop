//! 生成 sing-box 全局 TUN 配置（写入配置目录 `config.json`）。

use serde_json::{json, Value};

use crate::error::RuntimeError;

/// 生成完整 sing-box 配置 JSON（pretty，便于排查）。
///
/// 单个 TUN 入口接管全局流量，出口 = 节点（tag `proxy`）+ `direct`，
/// 路由 `final: proxy` 即默认全部走代理。
pub(crate) fn build_config(node: &v2lite_link::Node) -> Result<String, RuntimeError> {
    let config = build_config_value(node)?;
    serde_json::to_string_pretty(&config)
        .map_err(|e| RuntimeError::Config(format!("配置序列化失败：{e}")))
}

/// 配置的 JSON 结构（快照断言用）。
pub(crate) fn build_config_value(node: &v2lite_link::Node) -> Result<Value, RuntimeError> {
    let mut proxy = node_to_outbound(node)?;
    proxy["tag"] = json!("proxy");

    let mut tun = json!({
        "type": "tun",
        "tag": "tun-in",
        "address": ["198.18.0.1/30"],
        "auto_route": true,
        "strict_route": true,
        "stack": "system"
    });
    if !cfg!(target_os = "macos") {
        tun["interface_name"] = json!("v2lite-tun");
    }

    Ok(json!({
        "inbounds": [tun],
        "outbounds": [proxy, {"type": "direct", "tag": "direct"}],
        "route": {
            "auto_detect_interface": true,
            "final": "proxy"
        }
    }))
}

/// 节点 → sing-box outbound（最终打上 tag `proxy`）。
fn node_to_outbound(node: &v2lite_link::Node) -> Result<Value, RuntimeError> {
    let mut outbound = node.outbound.clone();
    if !outbound.is_object() {
        return Err(RuntimeError::Config("节点配置格式不正确".to_string()));
    }
    outbound["tag"] = json!("proxy");
    Ok(outbound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use v2lite_link::Node;

    fn node_with(outbound: Value) -> Node {
        Node {
            name: "测试节点".to_string(),
            server: "example.com".to_string(),
            port: 443,
            outbound,
        }
    }

    #[test]
    fn config_snapshot() {
        let node = node_with(json!({
            "type": "trojan",
            "server": "example.com",
            "server_port": 443,
            "password": "pw"
        }));

        let config = build_config_value(&node).unwrap_or(Value::Null);
        let mut expected = json!({
            "inbounds": [{
                "type": "tun",
                "tag": "tun-in",
                "address": ["198.18.0.1/30"],
                "auto_route": true,
                "strict_route": true,
                "stack": "system"
            }],
            "outbounds": [
                {
                    "type": "trojan",
                    "server": "example.com",
                    "server_port": 443,
                    "password": "pw",
                    "tag": "proxy"
                },
                {"type": "direct", "tag": "direct"}
            ],
            "route": {
                "auto_detect_interface": true,
                "final": "proxy"
            }
        });
        if !cfg!(target_os = "macos") {
            expected["inbounds"][0]["interface_name"] = json!("v2lite-tun");
        }
        assert_eq!(config, expected);
    }

    #[test]
    fn config_from_parsed_link_has_global_tun_shape() {
        let node = match v2lite_link::parse_link("trojan://secret@1.2.3.4:443?sni=example.com#测试节点") {
            Ok(node) => node,
            Err(e) => panic!("解析链接失败：{e}"),
        };
        let text = build_config(&node).unwrap_or_default();
        let config: Value = serde_json::from_str(&text).unwrap_or(Value::Null);

        let inbound = &config["inbounds"][0];
        assert_eq!(inbound["type"], json!("tun"));
        #[cfg(target_os = "macos")]
        assert!(inbound.get("interface_name").is_none());
        #[cfg(not(target_os = "macos"))]
        assert_eq!(inbound["interface_name"], json!("v2lite-tun"));
        assert_eq!(inbound["address"], json!(["198.18.0.1/30"]));
        assert_eq!(inbound["auto_route"], json!(true));
        assert_eq!(inbound["strict_route"], json!(true));
        assert_eq!(inbound["stack"], json!("system"));

        assert_eq!(config["outbounds"][0]["tag"], json!("proxy"));
        assert_eq!(config["outbounds"][0]["type"], json!("trojan"));
        assert_eq!(config["outbounds"][0]["server"], json!("1.2.3.4"));
        assert_eq!(config["outbounds"][1], json!({"type": "direct", "tag": "direct"}));

        assert_eq!(config["route"]["auto_detect_interface"], json!(true));
        assert_eq!(config["route"]["final"], json!("proxy"));
    }

    #[test]
    fn non_object_outbound_is_rejected() {
        let node = node_with(json!("oops"));
        assert!(build_config_value(&node).is_err());
    }
}
