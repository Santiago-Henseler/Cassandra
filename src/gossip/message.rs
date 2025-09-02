use super::gossip_digest::GossipDigest;
use crate::keyspace::SEED;
use crate::native_protocol::utils_native_protocol::send_hints;
use crate::nodos::{end_point_state::EndpointState, locks::Locks, nodo::GOSSIP_PORT_OFFSET};
use murmurhash64::murmur_hash64a;
use serde::{Deserialize, Serialize};
use serde_encrypt::serialize::impls::BincodeSerializer;
use serde_encrypt::shared_key::SharedKey;
use serde_encrypt::traits::SerdeEncryptSharedKey;
use serde_encrypt::{self, EncryptedMessage};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::thread;

#[derive(Debug, Serialize, Deserialize)]
pub struct Message {
    pub message_type: MessageType,
    address: SocketAddr,
    gossip_digest: Vec<GossipDigest>,
    pub statuses_to_update_locally: Vec<EndpointState>,
    statuses_to_update_remotely: Vec<GossipDigest>,
}

impl Message {
    pub fn create_syn_message(
        source_address: SocketAddr,
        endpoint_states: Vec<EndpointState>,
    ) -> Self {
        let mut gossip_digests: Vec<GossipDigest> = Vec::new();
        for endpoint_state in endpoint_states {
            gossip_digests.push(GossipDigest::new_from_endpoint_state(endpoint_state));
        }
        Message {
            message_type: MessageType::Syn,
            address: source_address,
            gossip_digest: gossip_digests,
            statuses_to_update_locally: [].to_vec(),
            statuses_to_update_remotely: [].to_vec(),
        }
    }

    pub fn get_type(&self) -> &MessageType {
        &self.message_type
    }

    pub fn get_port(&self) -> SocketAddr {
        self.address
    }

    pub fn create_ack_message(
        message: Message,
        endpoint_states: &[EndpointState],
        listener_addr: SocketAddr,
        locks: Arc<Locks>,
    ) -> Self {
        let mut remote_outdated_endpoints: Vec<EndpointState> = Vec::new();
        let mut latest_endpoints: Vec<GossipDigest> = Vec::new();
        for received_gd in message.gossip_digest {
            let locks_thread = Arc::clone(&locks);
            if let Some(ep) = received_gd.is_outdated(endpoint_states.to_vec()) {
                let listener_key = get_original_addr(&listener_addr);
                let sender_addr = ep.get_port().to_string();
                thread::spawn(move || {
                    let _ = send_hints(listener_key, sender_addr.clone().as_str(), locks_thread);
                });
                remote_outdated_endpoints.push(ep);
            } else if received_gd.is_latest(endpoint_states.to_vec()) {
                latest_endpoints.push(received_gd);
            }
        }
        let mut en_gossip_digest: Vec<GossipDigest> = Vec::new();
        for eps in latest_endpoints {
            en_gossip_digest.push(eps);
        }

        Message {
            address: listener_addr,
            message_type: MessageType::Ack,
            gossip_digest: en_gossip_digest,
            statuses_to_update_locally: remote_outdated_endpoints,
            statuses_to_update_remotely: [].to_vec(),
        }
    }

    pub fn create_ack2_message(
        message: Message,
        endpoint_states: &mut [EndpointState],
        listener_addr: SocketAddr,
    ) -> Self {
        let mut endpoint_states_to_update_remotely: Vec<EndpointState> = Vec::new();
        for received_gd in message.gossip_digest {
            for eps in endpoint_states.iter().copied() {
                let en_gossip_digest = GossipDigest::new_from_endpoint_state(eps);
                if received_gd == en_gossip_digest {
                    endpoint_states_to_update_remotely.push(eps);
                }
            }
        }

        for received_eps in message.statuses_to_update_locally {
            if let Some(index) = endpoint_states
                .iter()
                .position(|eps| eps.has_same_address(&received_eps))
            {
                endpoint_states[index] = received_eps;
            }
        }

        Message {
            address: listener_addr,
            message_type: MessageType::Ack2,
            gossip_digest: [].to_vec(),
            statuses_to_update_locally: endpoint_states_to_update_remotely,
            statuses_to_update_remotely: [].to_vec(),
        }
    }

    pub fn update_endpoint_states(
        endpoint_states: &mut Vec<EndpointState>,
        updated_ep: EndpointState,
    ) {
        for endpoint_state in endpoint_states {
            if *endpoint_state == updated_ep {
                *endpoint_state = updated_ep;
            }
        }
    }

    pub fn to_writer(&self, socket: &mut TcpStream) -> Result<(), String> {
        let shared_key = SharedKey::new([0u8; 32]);
        let encrypted_message = self
            .encrypt(&shared_key)
            .map_err(|_| "the message cannot be encrypted".to_string())?;
        let encrypt_data = encrypted_message.serialize();
        let _ = socket.write(&encrypt_data);
        let _ = socket.flush();
        Ok(())
    }

    pub fn read_from(stream: &mut dyn Read) -> Option<Message> {
        let mut buffer = Vec::new();
        let _ = stream.read_to_end(&mut buffer);
        let shared_key = SharedKey::new([0u8; 32]);
        let encrypted_message = match EncryptedMessage::deserialize(buffer) {
            Ok(em) => em,
            Err(_) => return None,
        };
        if let Ok(message) = Message::decrypt_owned(&encrypted_message, &shared_key) {
            Some(message)
        } else {
            None
        }
    }
}

impl SerdeEncryptSharedKey for Message {
    type S = BincodeSerializer<Self>;
}

fn get_original_addr(addr: &SocketAddr) -> u64 {
    let original_port = addr.port() - GOSSIP_PORT_OFFSET;
    let original_ip = addr.ip().to_string();
    let original_addr: String = original_ip + ":" + &original_port.to_string();
    murmur_hash64a(original_addr.as_bytes(), SEED)
}

#[derive(Debug, Serialize, Deserialize)]
pub enum MessageType {
    Syn,
    Ack,
    Ack2,
}
