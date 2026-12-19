use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use mtg_bot::infer::config::{defaults, ConfigError, PrivateAddr};

fn addr(ip: IpAddr) -> SocketAddr {
    SocketAddr::new(ip, defaults::PORT)
}

#[test]
fn loopback_and_private_addresses_are_accepted() {
    let private = [
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V4(Ipv4Addr::new(10, 0, 3, 17)),
        IpAddr::V4(Ipv4Addr::new(172, 31, 0, 5)),
        IpAddr::V4(Ipv4Addr::new(192, 168, 1, 2)),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::new(0xfd00, 0, 0, 0, 0, 0, 0, 1)),
    ];
    for ip in private {
        assert_eq!(
            PrivateAddr::new(addr(ip)).map(PrivateAddr::get),
            Ok(addr(ip))
        );
    }
}

#[test]
fn unspecified_and_public_addresses_are_rejected() {
    let public = [
        IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        IpAddr::V6(Ipv6Addr::UNSPECIFIED),
        IpAddr::V4(Ipv4Addr::new(3, 14, 15, 92)),
        IpAddr::V4(Ipv4Addr::new(172, 32, 0, 1)),
        IpAddr::V6(Ipv6Addr::new(0x2600, 0x1f18, 0, 0, 0, 0, 0, 1)),
    ];
    for ip in public {
        assert_eq!(
            PrivateAddr::new(addr(ip)),
            Err(ConfigError::PublicBind(addr(ip)))
        );
    }
}
