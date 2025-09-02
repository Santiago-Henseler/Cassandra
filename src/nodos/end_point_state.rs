use std::net::SocketAddr;

use crate::gossip::gossip_digest::GossipDigest;
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
pub enum Status {
    Online,
    Boostrap,
    Offline,
}

#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
pub struct Heartbeat {
    generation: usize,
    version: usize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct EndpointState {
    port: SocketAddr,
    pub rang_keys: (usize, usize),
    status: Status,
    hearbeat: Heartbeat,
}

impl EndpointState {
    pub fn new(addr: SocketAddr) -> EndpointState {
        let status = Status::Offline;

        EndpointState {
            port: addr,
            rang_keys: (0, 10),
            status,
            hearbeat: Heartbeat {
                generation: 0,
                version: 0,
            },
        }
    }

    pub fn new_with_heartbeat(addr: SocketAddr, heartbeat: Heartbeat) -> EndpointState {
        let status = Status::Offline;

        EndpointState {
            port: addr,
            rang_keys: (0, 10),
            status,
            hearbeat: heartbeat,
        }
    }

    pub fn is_version_greater_than(&self, endpoint_state: &EndpointState) -> bool {
        self.hearbeat.is_greater_than(&endpoint_state.hearbeat)
    }

    pub fn is_version_lower_than(&self, endpoint_state: &EndpointState) -> bool {
        self.hearbeat.is_lower_than(&endpoint_state.hearbeat)
    }

    pub fn get_port(&self) -> &SocketAddr {
        &self.port
    }

    pub fn get_port_with_offset(&self, offset: &u16) -> SocketAddr {
        let port = self.port;
        SocketAddr::new(port.ip(), port.port() + offset)
    }

    pub fn to_gossip_digest(&self) -> GossipDigest {
        GossipDigest::new(self.port, self.hearbeat)
    }

    pub fn has_same_address(&self, other: &EndpointState) -> bool {
        self.port == other.port
    }

    pub fn update_heartbeat_version(&mut self) {
        self.hearbeat.increase_version();
    }

    pub fn update_heartbeat_generation(&mut self) {
        self.hearbeat.increase_generation();
    }

    fn set_status(&mut self, status: Status) {
        self.status = status;
    }

    pub fn set_status_offline(&mut self) {
        self.set_status(Status::Offline);
    }

    pub fn set_status_online(&mut self) {
        self.set_status(Status::Online);
    }

    pub fn is_offline(&self) -> bool {
        self.status == Status::Offline
    }

    pub fn is_online(&self) -> bool {
        self.status == Status::Online
    }
}

impl PartialEq for EndpointState {
    fn eq(&self, other: &Self) -> bool {
        self.port == other.port
            && self.rang_keys == other.rang_keys
            && self.status == other.status
            && self.hearbeat == other.hearbeat
    }
}

impl Heartbeat {
    pub fn new(generation: usize, version: usize) -> Self {
        Self {
            generation,
            version,
        }
    }

    pub fn is_greater_than(&self, other: &Self) -> bool {
        self.generation > other.generation
            || (self.generation == other.generation && self.version > other.version)
    }

    pub fn is_lower_than(&self, other: &Self) -> bool {
        self.generation < other.generation
            || (self.generation == other.generation && self.version < other.version)
    }

    pub fn serialize(&self) -> ([u8; 8], [u8; 8]) {
        (self.generation.to_be_bytes(), self.version.to_be_bytes())
    }

    pub fn increase_version(&mut self) {
        self.version += 1;
    }

    pub fn increase_generation(&mut self) {
        self.generation += 1;
        self.version = 0;
    }
}

#[cfg(test)]
mod test {
    use std::net::{IpAddr, Ipv4Addr};

    use super::*;

    #[test]
    fn test_heartbeats_are_equal() {
        let h1 = Heartbeat {
            generation: 1,
            version: 1,
        };
        let h2 = Heartbeat {
            generation: 1,
            version: 1,
        };
        assert!(h1 == h2);
    }

    #[test]
    fn test_heartbeats_are_not_equal() {
        let h1 = Heartbeat {
            generation: 1,
            version: 1,
        };
        let h2 = Heartbeat {
            generation: 1,
            version: 2,
        };
        assert!(h1 != h2);
    }

    #[test]
    fn test_endpoint_state_are_equal() {
        let es1 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 1,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        let es2 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 1,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        assert!(es1 == es2);
    }

    #[test]
    fn test_endpoint_state_are_not_equal() {
        let es1 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 1,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        let es2 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 1,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Offline,
        };
        assert!(es1 != es2);
    }

    #[test]
    fn test_endpoint_state_version_is_greater() {
        let es1 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 2,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        let es2 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 1,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        assert!(es1.is_version_greater_than(&es2));
    }

    #[test]
    fn test_endpoint_state_version_is_not_greater() {
        let es1 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 1,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        let es2: EndpointState = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 2,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        assert!(!es1.is_version_greater_than(&es2));
    }

    #[test]
    fn test_endpoint_state_version_is_lower() {
        let es1 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 2,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        let es2 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 5,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        assert!(es1.is_version_lower_than(&es2));
    }

    #[test]
    fn test_endpoint_state_version_is_not_lower() {
        let es1 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 2,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        let es2 = EndpointState {
            hearbeat: Heartbeat {
                generation: 1,
                version: 2,
            },
            port: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            rang_keys: (0, 10),
            status: Status::Online,
        };
        assert!(!es1.is_version_lower_than(&es2));
    }
}
