// One connected socket per granted peer. The application never gets a host fd.
use libquartz::{BLOCK, DENIED, INVALID, MATCH_PEER, READ, RESOLVE, SEAL, WOULD_BLOCK, WRITE};
use std::net::{SocketAddr, UdpSocket};

#[derive(Default)]
pub struct Endpoint(Option<UdpSocket>, Peers, Option<UdpSocket>);

impl Endpoint {
    pub fn request(&mut self, peer: SocketAddr, op: u32, data: &mut [u8]) -> i32 {
        match op {
            RESOLVE => {
                return if matches!(data.len(), 7 | 19)
                    && data[0] == MATCH_PEER
                    && address(&data[1..]) == Some(peer)
                {
                    0
                } else {
                    DENIED
                };
            }
            SEAL if data.is_empty() => {
                self.0 = None;
                return 0;
            }
            READ if self.0.is_none() => return WOULD_BLOCK,
            WRITE if self.0.is_none() => {
                let Ok(socket) = UdpSocket::bind(if peer.is_ipv6() {
                    "[::]:0"
                } else {
                    "0.0.0.0:0"
                }) else {
                    return INVALID;
                };
                if socket.set_nonblocking(true).is_err() || socket.connect(peer).is_err() {
                    return INVALID;
                }
                self.0 = Some(socket);
            }
            READ | WRITE => {}
            _ => return INVALID,
        }
        let socket = self.0.as_ref().unwrap();
        let result = if op == WRITE {
            socket.send(data)
        } else {
            // Detect oversized replies instead of silently accepting a prefix.
            let mut packet = [0; BLOCK + 1];
            socket.recv(&mut packet).map(|n| {
                let count = n.min(data.len());
                data[..count].copy_from_slice(&packet[..count]);
                n
            })
        };
        match result {
            Ok(n) if n <= data.len() => n as i32,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => WOULD_BLOCK,
            _ => INVALID,
        }
    }
}

#[test]
fn scoped_replies() {
    let server = UdpSocket::bind("127.0.0.1:0").unwrap();
    server
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let peer = server.local_addr().unwrap();
    let mut endpoint = Endpoint::default();
    let mut key = [MATCH_PEER, 127, 0, 0, 1, 0, 0];
    key[5..].copy_from_slice(&peer.port().to_be_bytes());
    assert_eq!(endpoint.request(peer, RESOLVE, &mut key), 0);
    key[6] ^= 1;
    assert_eq!(endpoint.request(peer, RESOLVE, &mut key), DENIED);
    let mut buf = [0; 8];
    assert_eq!(endpoint.request(peer, READ, &mut buf), WOULD_BLOCK);
    assert_eq!(endpoint.request(peer, WRITE, &mut buf), 8);
    let (_, client) = server.recv_from(&mut buf).unwrap();
    let other = UdpSocket::bind("127.0.0.1:0").unwrap();
    other.send_to(b"wrong", client).unwrap();
    server.send_to(b"ok", client).unwrap();
    server.send_to(&[0; BLOCK + 1], client).unwrap();
    assert_eq!(endpoint.request(peer, READ, &mut buf), 2);
    assert_eq!(&buf[..2], b"ok");
    assert_eq!(endpoint.request(peer, READ, &mut buf), INVALID);
    assert_eq!(endpoint.request(peer, SEAL, &mut []), 0);
    assert!(endpoint.0.is_none());
}

// The trusted launcher supplies the address set. A gem cannot extend it.
use std::collections::BTreeSet;
type Peers = BTreeSet<SocketAddr>;

pub fn peers() -> Peers {
    std::env::var("QUARTZ_UDP_PEERS")
        .unwrap_or_default()
        .split_ascii_whitespace()
        .filter_map(|s| s.parse::<SocketAddr>().ok())
        .filter(|a| {
            a.port() != 0
                && !a.ip().is_multicast()
                && !a.ip().is_unspecified()
                && match a.ip() {
                    std::net::IpAddr::V4(ip) => !ip.is_broadcast(),
                    std::net::IpAddr::V6(ip) => ip.to_ipv4_mapped().is_none(),
                }
        })
        .collect()
}

fn address(data: &[u8]) -> Option<SocketAddr> {
    let n = data.len().checked_sub(2)?;
    let ip = match n {
        4 => std::net::IpAddr::from(<[u8; 4]>::try_from(&data[..n]).ok()?),
        16 => std::net::IpAddr::from(<[u8; 16]>::try_from(&data[..n]).ok()?),
        _ => return None,
    };
    Some(SocketAddr::new(
        ip,
        u16::from_be_bytes([data[n], data[n + 1]]),
    ))
}

impl Endpoint {
    pub fn list(&mut self, allowed: &Peers, op: u32, data: &mut [u8]) -> i32 {
        match op {
            SEAL if data.is_empty() => {
                self.0 = None;
                self.1.clear();
                self.2 = None;
                0
            }
            RESOLVE if matches!(data.len(), 7 | 19) && data[0] == MATCH_PEER => {
                if address(&data[1..]).is_some_and(|p| allowed.contains(&p)) {
                    1
                } else {
                    DENIED
                }
            }
            WRITE if (6..=BLOCK).contains(&data.len()) => {
                let (start, len) = if data.starts_with(&[0; 4]) {
                    (4, 22)
                } else {
                    (0, 6)
                };
                let Some(peer) = data
                    .get(start..len)
                    .and_then(address)
                    .filter(|p| allowed.contains(p))
                else {
                    return DENIED;
                };
                let socket = if peer.is_ipv6() {
                    &mut self.2
                } else {
                    &mut self.0
                };
                if socket.is_none() {
                    let Ok(s) = UdpSocket::bind(if peer.is_ipv6() {
                        "[::]:0"
                    } else {
                        "0.0.0.0:0"
                    }) else {
                        return INVALID;
                    };
                    if s.set_nonblocking(true).is_err() {
                        return INVALID;
                    }
                    *socket = Some(s);
                }
                match socket.as_ref().unwrap().send_to(&data[len..], peer) {
                    Ok(n) => {
                        self.1.insert(peer);
                        (n + len) as i32
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => WOULD_BLOCK,
                    _ => INVALID,
                }
            }
            READ if data.len() >= 6 => {
                let mut packet = [0; BLOCK + 1];
                for s in [&self.0, &self.2].into_iter().flatten() {
                    let Ok((n, p)) = s.recv_from(&mut packet) else {
                        continue;
                    };
                    let len = if p.is_ipv6() { 22 } else { 6 };
                    if !self.1.contains(&p) || n + len > data.len() || n > BLOCK {
                        continue;
                    }
                    match p.ip() {
                        std::net::IpAddr::V4(ip) => data[..4].copy_from_slice(&ip.octets()),
                        std::net::IpAddr::V6(ip) => {
                            data[..4].fill(0);
                            data[4..20].copy_from_slice(&ip.octets());
                        }
                    }
                    data[len - 2..len].copy_from_slice(&p.port().to_be_bytes());
                    data[len..len + n].copy_from_slice(&packet[..n]);
                    return (len + n) as i32;
                }
                WOULD_BLOCK
            }
            _ => INVALID,
        }
    }
}

#[test]
fn scoped_list() {
    let server = UdpSocket::bind("127.0.0.1:0").unwrap();
    server
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let peer = server.local_addr().unwrap();
    let allowed = Peers::from([peer]);
    let mut endpoint = Endpoint::default();
    let mut msg = [127, 0, 0, 1, 0, 0, 42];
    assert_eq!(endpoint.list(&allowed, WRITE, &mut msg), DENIED);
    msg[4..6].copy_from_slice(&peer.port().to_be_bytes());
    assert_eq!(endpoint.list(&allowed, WRITE, &mut msg), 7);
    let mut buf = [0; 7];
    let (n, client) = server.recv_from(&mut buf).unwrap();
    assert_eq!(&buf[..n], &[42]);
    let other = UdpSocket::bind("127.0.0.1:0").unwrap();
    other.send_to(&[1], client).unwrap();
    assert_eq!(endpoint.list(&allowed, READ, &mut buf), WOULD_BLOCK);
    server.send_to(&[42], client).unwrap();
    assert_eq!(endpoint.list(&allowed, READ, &mut buf), 7);
    assert_eq!(buf, msg);
    assert_eq!(endpoint.list(&allowed, SEAL, &mut []), 0);
    assert!(endpoint.1.is_empty());
}

#[test]
fn scoped_ipv6() {
    let server = UdpSocket::bind("[::1]:0").unwrap();
    server
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let peer = server.local_addr().unwrap();
    let allowed = Peers::from([peer]);
    let mut endpoint = Endpoint::default();
    let mut msg = [0; 23];
    msg[19] = 1;
    msg[20..22].copy_from_slice(&peer.port().to_be_bytes());
    msg[22] = 42;
    msg[3] = MATCH_PEER;
    assert_eq!(endpoint.request(peer, RESOLVE, &mut msg[3..22]), 0);
    assert_eq!(endpoint.list(&allowed, RESOLVE, &mut msg[3..22]), 1);
    msg[3] = 0;
    assert_eq!(endpoint.list(&allowed, WRITE, &mut msg), 23);
    let mut buf = [0; 23];
    let (_, client) = server.recv_from(&mut buf).unwrap();
    server.send_to(&[42], client).unwrap();
    assert_eq!(endpoint.list(&allowed, READ, &mut buf), 23);
    assert_eq!(buf, msg);
}
