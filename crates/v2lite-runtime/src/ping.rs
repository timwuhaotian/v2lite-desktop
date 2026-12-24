//! 真 PING：对节点服务器做 TCP 连接延迟测试（v2rayN 的「真连接延迟」）。

use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// 一次真 PING 的结果。成功时 `rtt` 为连接建立耗时；失败时 `error` 为人话原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingOutcome {
    pub rtt: Option<Duration>,
    pub error: Option<String>,
}

impl PingOutcome {
    fn failed(reason: impl Into<String>) -> Self {
        Self {
            rtt: None,
            error: Some(reason.into()),
        }
    }
}

/// 对 `host:port` 建立 TCP 连接并测量真实延迟。
///
/// 只测 TCP 握手（不含 DNS 解析耗时），对每个解析到的地址依次尝试，
/// `timeout` 作用于单次连接。失败时返回人话错误，绝不 panic。
#[must_use]
pub fn tcp_ping(host: &str, port: u16, timeout: Duration) -> PingOutcome {
    let addrs = match (host, port).to_socket_addrs() {
        Ok(addrs) => addrs,
        Err(e) => return PingOutcome::failed(format!("无法解析服务器地址：{e}")),
    };

    let mut last_error: Option<String> = None;
    let mut resolved_any = false;
    for addr in addrs {
        resolved_any = true;
        let begin = Instant::now();
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(_) => {
                return PingOutcome {
                    rtt: Some(begin.elapsed()),
                    error: None,
                };
            }
            Err(e) => last_error = Some(describe_connect_error(&e)),
        }
    }

    if !resolved_any {
        return PingOutcome::failed("无法解析服务器地址");
    }
    PingOutcome::failed(last_error.unwrap_or_else(|| "连接失败".to_string()))
}

fn describe_connect_error(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::TimedOut => "连接超时".to_string(),
        std::io::ErrorKind::ConnectionRefused => "连接被拒绝".to_string(),
        std::io::ErrorKind::ConnectionReset => "连接被重置".to_string(),
        _ => format!("连接失败：{e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn refused_port_reports_failure() {
        // 127.0.0.1:1 没有服务在监听，连接会被立刻拒绝。
        let outcome = tcp_ping("127.0.0.1", 1, Duration::from_millis(500));
        assert!(outcome.rtt.is_none());
        let error = outcome.error.unwrap_or_default();
        assert_ne!(error, "");
    }

    #[test]
    fn timeout_path_reports_failure() {
        // 192.0.2.1 是 TEST-NET-1 保留地址，通常不可达：要么超时要么报网络错误。
        let outcome = tcp_ping("192.0.2.1", 81, Duration::from_millis(300));
        assert!(outcome.rtt.is_none());
        let error = outcome.error.unwrap_or_default();
        assert_ne!(error, "");
    }

    #[test]
    fn unresolvable_host_reports_failure() {
        let outcome = tcp_ping("this-host-does-not-exist.invalid", 443, Duration::from_millis(300));
        assert!(outcome.rtt.is_none());
        let error = outcome.error.unwrap_or_default();
        assert!(error.contains("无法解析"));
    }

    #[test]
    fn listening_port_measures_rtt() {
        let listener = match TcpListener::bind("127.0.0.1:0") {
            Ok(l) => l,
            Err(e) => panic!("bind 失败：{e}"),
        };
        let port = listener.local_addr().map_or(0, |a| a.port());
        assert_ne!(port, 0);

        let outcome = tcp_ping("127.0.0.1", port, Duration::from_secs(2));
        assert!(outcome.error.is_none());
        assert!(outcome.rtt.is_some());
    }
}
