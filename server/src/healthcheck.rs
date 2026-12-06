//! `legejo healthcheck`: asks the running server for /api/health and exits
//! 0 or 1. It is the container's HEALTHCHECK, so the image needs no curl.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;
use tokio_listener::ListenerAddress;

const TIMEOUT: Duration = Duration::from_secs(3);

/// Where the healthcheck connects to reach the server.
#[derive(Debug, PartialEq)]
pub enum Target {
    Tcp(SocketAddr),
    Unix(PathBuf),
    /// An abstract unix socket (Linux only), by name without the leading `@`.
    Abstract(String),
}

/// Where to reach the server from inside its own container, given
/// `LEGEJO_ADDR`: the port it listens on, on the loopback address when it
/// listens on all interfaces, or its unix socket. A socket handed over by
/// systemd has no address to connect to, so that is an error.
pub fn target(listen: &str) -> Result<Target, String> {
    match listen.parse::<ListenerAddress>().map_err(|e| format!("LEGEJO_ADDR: {e}"))? {
        ListenerAddress::Tcp(addr) if addr.ip().is_unspecified() => {
            let loopback: std::net::IpAddr = if addr.is_ipv4() { [127, 0, 0, 1].into() } else { std::net::Ipv6Addr::LOCALHOST.into() };
            Ok(Target::Tcp(SocketAddr::new(loopback, addr.port())))
        }
        ListenerAddress::Tcp(addr) => Ok(Target::Tcp(addr)),
        ListenerAddress::Path(path) => Ok(Target::Unix(path)),
        ListenerAddress::Abstract(name) => Ok(Target::Abstract(name)),
        _ => Err(format!("the healthcheck cannot reach a server listening on {listen}; check /api/health another way")),
    }
}

pub fn healthy(target: &Target) -> bool {
    match target {
        Target::Tcp(addr) => TcpStream::connect_timeout(addr, TIMEOUT).is_ok_and(|s| ask(s, &addr.to_string())),
        Target::Unix(path) => std::os::unix::net::UnixStream::connect(path).is_ok_and(|s| ask(s, "localhost")),
        Target::Abstract(name) => connect_abstract(name).is_ok_and(|s| ask(s, "localhost")),
    }
}

#[cfg(target_os = "linux")]
fn connect_abstract(name: &str) -> std::io::Result<std::os::unix::net::UnixStream> {
    use std::os::linux::net::SocketAddrExt;
    let addr = std::os::unix::net::SocketAddr::from_abstract_name(name)?;
    std::os::unix::net::UnixStream::connect_addr(&addr)
}

#[cfg(not(target_os = "linux"))]
fn connect_abstract(_: &str) -> std::io::Result<std::os::unix::net::UnixStream> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "abstract unix sockets exist only on Linux"))
}

/// Sends GET /api/health over `stream` and tells whether the answer is 200.
fn ask<S: Read + Write + Timeouts>(mut stream: S, host: &str) -> bool {
    let mut request = || -> std::io::Result<String> {
        stream.timeouts(TIMEOUT)?;
        // One write: a request split over several segments can be answered
        // and closed before the rest arrives, which resets the connection.
        stream.write_all(format!("GET /api/health HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes())?;
        let mut response = String::new();
        (&mut stream).take(4096).read_to_string(&mut response)?;
        Ok(response)
    };
    request().is_ok_and(|response| response.starts_with("HTTP/1.") && response.split_whitespace().nth(1) == Some("200"))
}

trait Timeouts {
    fn timeouts(&self, timeout: Duration) -> std::io::Result<()>;
}

impl Timeouts for TcpStream {
    fn timeouts(&self, timeout: Duration) -> std::io::Result<()> {
        self.set_read_timeout(Some(timeout))?;
        self.set_write_timeout(Some(timeout))
    }
}

impl Timeouts for std::os::unix::net::UnixStream {
    fn timeouts(&self, timeout: Duration) -> std::io::Result<()> {
        self.set_read_timeout(Some(timeout))?;
        self.set_write_timeout(Some(timeout))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn serve_once(status_line: &'static str) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut seen = Vec::new();
                let mut buf = [0u8; 512];
                while !seen.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut buf) {
                        Ok(n) if n > 0 => seen.extend_from_slice(&buf[..n]),
                        _ => break,
                    }
                }
                let _ = stream.write_all(format!("{status_line}\r\ncontent-length: 2\r\n\r\nok").as_bytes());
            }
        });
        addr
    }

    #[test]
    fn reports_the_servers_health() {
        let tcp = |addr| Target::Tcp(addr);
        assert!(healthy(&tcp(serve_once("HTTP/1.1 200 OK"))));
        assert!(!healthy(&tcp(serve_once("HTTP/1.1 503 Service Unavailable"))));
        // Nothing listens here.
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(!healthy(&tcp(free)));
    }

    #[test]
    fn reports_the_health_over_a_unix_socket() {
        // Short: a socket path has a length limit (104 bytes on macOS).
        let id = crate::books::new_uuid();
        let path = std::env::temp_dir().join(format!("lhc-{}.sock", &id[..8]));
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok");
            }
        });
        let target = target(path.to_str().unwrap()).unwrap();
        assert_eq!(target, Target::Unix(path.clone()));
        assert!(healthy(&target));
        // Nothing listens on a socket that is gone.
        std::fs::remove_file(&path).unwrap();
        assert!(!healthy(&target));
    }

    #[test]
    fn finds_where_to_connect() {
        assert_eq!(target("0.0.0.0:3000"), Ok(Target::Tcp("127.0.0.1:3000".parse().unwrap())));
        assert_eq!(target("[::]:8080"), Ok(Target::Tcp("[::1]:8080".parse().unwrap())));
        assert_eq!(target("192.0.2.7:3000"), Ok(Target::Tcp("192.0.2.7:3000".parse().unwrap())));
        assert_eq!(target("/run/legejo/legejo.sock"), Ok(Target::Unix("/run/legejo/legejo.sock".into())));
        assert_eq!(target("@legejo"), Ok(Target::Abstract("legejo".into())));
        assert!(target("sd-listen").is_err());
        assert!(target("not an address").is_err());
    }
}
