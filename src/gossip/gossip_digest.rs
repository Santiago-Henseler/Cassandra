use std::net::SocketAddr;

use crate::nodos::end_point_state::{EndpointState, Heartbeat};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct GossipDigest {
    address: SocketAddr,
    hearbeat: Heartbeat,
}

impl GossipDigest {
    pub fn new(address: SocketAddr, hearbeat: Heartbeat) -> Self {
        Self { address, hearbeat }
    }

    pub fn new_from_endpoint_state(endpoint_state: EndpointState) -> Self {
        endpoint_state.to_gossip_digest()
    }

    pub fn is_from_same_endpoint(&self, other: &Self) -> bool {
        self.address == other.address
    }

    pub fn is_greater_than(&self, other: &Self) -> bool {
        self.hearbeat.is_greater_than(&other.hearbeat)
    }

    pub fn is_lower_than(&self, other: &Self) -> bool {
        self.hearbeat.is_lower_than(&other.hearbeat)
    }

    pub fn is_outdated(&self, endpoint_states: Vec<EndpointState>) -> Option<EndpointState> {
        for endpoint_state in endpoint_states {
            let en_gossip_digest = GossipDigest::new_from_endpoint_state(endpoint_state);
            if self.is_from_same_endpoint(&en_gossip_digest)
                && self.is_lower_than(&en_gossip_digest)
            {
                return Some(endpoint_state);
            }
        }
        None
    }

    pub fn is_latest(&self, endpoint_states: Vec<EndpointState>) -> bool {
        for endpoint_state in endpoint_states {
            let en_gossip_digest = GossipDigest::new_from_endpoint_state(endpoint_state);
            if self.is_from_same_endpoint(&en_gossip_digest) {
                return self.is_greater_than(&en_gossip_digest);
            }
        }
        false
    }
}

impl PartialEq for GossipDigest {
    fn eq(&self, other: &Self) -> bool {
        self.address == other.address && self.hearbeat == other.hearbeat
    }
}

#[cfg(test)]
mod test {
    use std::net::{IpAddr, Ipv4Addr};

    use super::*;

    #[test]
    fn two_gossip_digests_are_from_same_endpoint() {
        let add1 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb1 = Heartbeat::new(0, 0);
        let gd1 = GossipDigest::new(add1, hb1);

        let add2 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb2 = Heartbeat::new(10, 0);
        let gd2 = GossipDigest::new(add2, hb2);

        assert!(gd1.is_from_same_endpoint(&gd2));
    }

    #[test]
    fn two_gossip_digests_are_from_different_endpoint() {
        let add1 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb1 = Heartbeat::new(0, 0);
        let gd1 = GossipDigest::new(add1, hb1);

        let add2 = SocketAddr::from(([127, 0, 0, 1], 9091));
        let hb2 = Heartbeat::new(0, 0);
        let gd2 = GossipDigest::new(add2, hb2);

        assert!(!gd1.is_from_same_endpoint(&gd2));
    }

    #[test]
    fn two_gossip_digests_are_equal() {
        let add1 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb1 = Heartbeat::new(0, 0);
        let gd1 = GossipDigest::new(add1, hb1);

        let add2 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb2 = Heartbeat::new(0, 0);
        let gd2 = GossipDigest::new(add2, hb2);

        assert!(gd1 == gd2);
    }

    #[test]
    fn two_gossip_digests_are_not_equal() {
        let add1 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb1 = Heartbeat::new(0, 0);
        let gd1 = GossipDigest::new(add1, hb1);

        let add2 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb2 = Heartbeat::new(0, 1);
        let gd2 = GossipDigest::new(add2, hb2);

        assert!(gd1 != gd2);
    }

    #[test]
    fn a_gossip_digests_is_greater() {
        let add1 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb1 = Heartbeat::new(0, 0);
        let gd1 = GossipDigest::new(add1, hb1);

        let add2 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb2 = Heartbeat::new(0, 1);
        let gd2 = GossipDigest::new(add2, hb2);

        assert!(gd2.is_greater_than(&gd1));
    }

    #[test]
    fn a_gossip_digests_is_not_greater() {
        let add1 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb1 = Heartbeat::new(0, 0);
        let gd1 = GossipDigest::new(add1, hb1);

        let add2 = SocketAddr::from(([127, 0, 0, 1], 9090));
        let hb2 = Heartbeat::new(0, 1);
        let gd2 = GossipDigest::new(add2, hb2);

        assert!(!gd1.is_greater_than(&gd2));
    }

    #[test]
    fn create_gossip_digest_from_endpoint_state() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
        let endpoint_state = EndpointState::new(addr);
        let gossip_digest = GossipDigest::new(addr, Heartbeat::new(0, 0));

        assert_eq!(
            gossip_digest,
            GossipDigest::new_from_endpoint_state(endpoint_state)
        );
    }
}
