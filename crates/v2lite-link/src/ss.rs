//! `ss://`：SIP002（`Base64(加密方式:密码)@host:port`）与 legacy（整体 Base64）两种写法。

use super::{
    LinkError, Node, b64_decode, b64_decode_str, err, node_name, parse_port, parse_query, pct,
    split_hostport,
};

pub(super) fn parse(rest: &str) -> Result<Node, LinkError> {
    let (payload, fragment) = match rest.split_once('#') {
        Some((a, b)) => (a, b),
        None => (rest, ""),
    };
    let (payload, query) = match payload.split_once('?') {
        Some((a, b)) => (a, b),
        None => (payload, ""),
    };
    if let Some(plugin) = parse_query(query).get("plugin")
        && !plugin.is_empty()
    {
        return Err(err(format!(
            "暂不支持 SS 插件（{plugin}），请换用无插件节点"
        )));
    }

    // method:password 原文（SIP002 明文或 Base64 解码后），hostport 为原文
    let (method_pass, hostport): (String, String) = if payload.contains('@') {
        let Some((userinfo, hostport)) = payload.rsplit_once('@') else {
            return Err(err("SS 链接格式不正确"));
        };
        // userinfo 可能是 Base64(加密方式:密码)，也可能是明文百分号编码
        let decoded = b64_decode("SS 密码", userinfo)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .filter(|s| s.contains(':'));
        let method_pass = decoded.unwrap_or_else(|| pct(userinfo));
        (method_pass, hostport.to_string())
    } else {
        // legacy：method:password@host:port 整体 Base64
        let raw = b64_decode_str("SS 链接", payload.trim())?;
        match raw.rsplit_once('@') {
            Some((method_pass, hostport)) => (method_pass.to_string(), hostport.to_string()),
            None => return Err(err("SS legacy 链接缺少“@服务器地址”")),
        }
    };

    let (method, password) = method_pass
        .split_once(':')
        .ok_or_else(|| err("SS 链接缺少“加密方式:密码”"))?;
    let (host, port_str) = split_hostport(hostport.trim())?;
    let port = parse_port(port_str)?;
    let name = node_name(fragment, host, port);

    let outbound = serde_json::json!({
        "type": "shadowsocks",
        "tag": "proxy",
        "server": host,
        "server_port": port,
        "method": method.trim(),
        "password": password,
    });

    Ok(Node {
        name,
        server: host.to_string(),
        port,
        outbound,
    })
}

#[cfg(test)]
mod tests {
    use crate::{LinkError, parse_link};

    // SIP002：Base64URL 无填充的 aes-256-gcm:test-pass-123，fragment 为 URL-encoded 中文
    const SS_SIP002: &str =
        "ss://YWVzLTI1Ni1nY206dGVzdC1wYXNzLTEyMw@ss.example.com:8388#%E6%97%A5%E6%9C%AC-SS";

    // legacy：method:password@host:port 整体 Base64（标准、带填充）
    const SS_LEGACY: &str = "ss://Y2hhY2hhMjAtaWV0Zi1wb2x5MTMwNTpwYXNzdzByZEBsZWdhY3kuZXhhbXBsZS5uZXQ6ODM4OQ==#%E6%96%B0%E5%8A%A0%E5%9D%A1";

    // SIP002 明文 userinfo（百分号编码密码），无 fragment
    const SS_PLAIN: &str = "ss://aes-128-gcm:p%40ss%3Aword@plain.example.com:8390";

    #[test]
    fn ss_sip002() -> Result<(), LinkError> {
        let node = parse_link(SS_SIP002)?;
        assert_eq!(node.name, "日本-SS");
        assert_eq!(node.server, "ss.example.com");
        assert_eq!(node.port, 8388);
        assert_eq!(node.outbound["type"].as_str(), Some("shadowsocks"));
        assert_eq!(node.outbound["tag"].as_str(), Some("proxy"));
        assert_eq!(node.outbound["server_port"].as_u64(), Some(8388));
        assert_eq!(node.outbound["method"].as_str(), Some("aes-256-gcm"));
        assert_eq!(node.outbound["password"].as_str(), Some("test-pass-123"));
        Ok(())
    }

    #[test]
    fn ss_legacy_base64() -> Result<(), LinkError> {
        let node = parse_link(SS_LEGACY)?;
        assert_eq!(node.name, "新加坡");
        assert_eq!(node.server, "legacy.example.net");
        assert_eq!(node.port, 8389);
        assert_eq!(node.outbound["type"].as_str(), Some("shadowsocks"));
        assert_eq!(
            node.outbound["method"].as_str(),
            Some("chacha20-ietf-poly1305")
        );
        assert_eq!(node.outbound["password"].as_str(), Some("passw0rd"));
        Ok(())
    }

    #[test]
    fn ss_plain_userinfo() -> Result<(), LinkError> {
        let node = parse_link(SS_PLAIN)?;
        assert_eq!(node.name, "plain.example.com:8390");
        assert_eq!(node.outbound["method"].as_str(), Some("aes-128-gcm"));
        assert_eq!(node.outbound["password"].as_str(), Some("p@ss:word"));
        Ok(())
    }

    #[test]
    fn ss_plugin_rejected() {
        let link =
            "ss://YWVzLTI1Ni1nY206dGVzdC1wYXNzLTEyMw@ss.example.com:8388?plugin=obfs-local#x";
        let Err(err) = parse_link(link) else {
            panic!("应当失败")
        };
        assert!(err.to_string().contains("插件"));
    }
}
