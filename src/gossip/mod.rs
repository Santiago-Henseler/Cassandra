use message::{Message, MessageType};
use murmurhash64::murmur_hash64a;
use rand::{seq::SliceRandom, thread_rng};
use std::{
    io::{self, Read},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        mpsc::{self, Sender},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

pub mod gossip_digest;
pub mod message;
use crate::nodos::{end_point_state::EndpointState, locks::Locks, nodo::Nodo};
use crate::{
    keyspace::SEED,
    logger::{LoggerMessage, Severity},
    native_protocol::{body::Body, frame_struct::Frame, utils_native_protocol::STARTREBALANCE},
};

const FREQUENCY: u64 = 5;

#[derive(Debug)]
pub struct Gossip {
    endpoint_states: Arc<Mutex<Vec<EndpointState>>>,
    listener_addr: SocketAddr,
    _handles: Vec<thread::JoinHandle<io::Result<()>>>,
    port_offset: u16,
}

impl Gossip {
    pub fn new(
        endpoint_states: Vec<EndpointState>,
        listener_addr: SocketAddr,
        port_offset: u16,
    ) -> Result<Self, String> {
        let handles: Vec<thread::JoinHandle<io::Result<()>>> = Vec::new();
        let arc_endpoint_states = Arc::new(Mutex::new(endpoint_states));

        Ok(Self {
            endpoint_states: arc_endpoint_states,
            listener_addr,
            _handles: handles,
            port_offset,
        })
    }

    pub fn initiate(
        &mut self,
        locks: Arc<Locks>,
        tx_logger: Sender<LoggerMessage>,
    ) -> Result<thread::JoinHandle<io::Result<()>>, std::io::Error> {
        let _ = tx_logger.send(LoggerMessage {
            severity: Severity::Info,
            message: format!("endpoint_states: {:?}", &self.endpoint_states),
        });
        let endpoint_states = Arc::clone(&self.endpoint_states);
        let listener_addr_sender = self.listener_addr;

        let listener_addr: SocketAddr = self.listener_addr;
        let listener = match TcpListener::bind(listener_addr) {
            Ok(l) => l,
            Err(e) => return Err(io::Error::new(io::ErrorKind::Other, e)),
        };
        let endpoint_states_listener = Arc::clone(&self.endpoint_states);
        let port_offset = self.port_offset();

        let gossip_handle = thread::spawn(move || -> io::Result<()> {
            Self::start_gossiping(
                endpoint_states_listener,
                endpoint_states,
                (listener_addr, listener_addr_sender),
                port_offset,
                listener,
                locks,
                tx_logger,
            )?;
            Ok(())
        });

        Ok(gossip_handle)
    }

    fn start_gossiping(
        endpoint_states_listener: Arc<Mutex<Vec<EndpointState>>>,
        endpoint_states: Arc<Mutex<Vec<EndpointState>>>,
        addrs: (SocketAddr, SocketAddr),
        port_offset: u16,
        listener: TcpListener,
        locks: Arc<Locks>,
        tx_logger: Sender<LoggerMessage>,
    ) -> io::Result<()> {
        let (listener_addr, listener_addr_sender) = addrs;
        let mut handles: Vec<thread::JoinHandle<io::Result<()>>> = Vec::new();
        let tx_logger_cloned = mpsc::Sender::clone(&tx_logger);
        let sender_handle = thread::spawn(move || -> io::Result<()> {
            Self::initiate_sender(
                Arc::clone(&endpoint_states),
                listener_addr_sender,
                port_offset,
                listener_addr,
                tx_logger_cloned,
            )
        });

        handles.push(sender_handle);

        Self::initiate_listener(
            listener,
            port_offset,
            Arc::clone(&endpoint_states_listener),
            listener_addr,
            &mut handles,
            locks,
            &tx_logger,
        )?;

        for handle in handles {
            match handle.join() {
                Ok(_) => (),
                Err(_) => {
                    let _ = tx_logger.send(LoggerMessage {
                        severity: Severity::Error,
                        message: "No se pudo hacer lock de endpoint_states".to_string(),
                    });
                    return Err(io::Error::new(
                        io::ErrorKind::Other,
                        "No se pudo hacer join del hilo\n",
                    ));
                }
            }
        }

        Ok(())
    }

    fn initiate_sender(
        endpoint_states: Arc<Mutex<Vec<EndpointState>>>,
        listener_addr_sender: SocketAddr,
        port_offset: u16,
        listener_addr: SocketAddr,
        tx_logger: Sender<LoggerMessage>,
    ) -> io::Result<()> {
        loop {
            let mut endpoint_states_locked = match endpoint_states.lock() {
                Ok(edsl) => edsl,
                Err(_) => {
                    let _ = tx_logger.send(LoggerMessage {
                        severity: Severity::Error,
                        message: "No se pudo hacer lock de endpoint_states".to_string(),
                    });
                    return Err(io::Error::new(
                        io::ErrorKind::Other,
                        "No se pudo hacer lock de endpoint_states\n",
                    ));
                }
            };

            Self::send_syn_to_random_node(
                &mut endpoint_states_locked,
                listener_addr_sender,
                port_offset,
                listener_addr,
            );

            drop(endpoint_states_locked);
            thread::sleep(Duration::from_secs(FREQUENCY));
        }
    }

    fn initiate_listener(
        listener: TcpListener,
        port_offset: u16,
        endpoint_states_listener: Arc<Mutex<Vec<EndpointState>>>,
        listener_addr: SocketAddr,
        handles: &mut Vec<thread::JoinHandle<io::Result<()>>>,
        locks: Arc<Locks>,
        tx_logger: &Sender<LoggerMessage>,
    ) -> io::Result<()> {
        for client_stream in listener.incoming() {
            if client_stream.is_err() {
                continue;
            }
            let locks_thread = Arc::clone(&locks);
            let endpoint_states = Arc::clone(&endpoint_states_listener);
            if let Ok(ref cs) = client_stream {
                if let Ok(peer_addr) = cs.peer_addr() {
                    let mut self_addr = listener.local_addr()?;
                    self_addr.set_port(self_addr.port() - port_offset);
                    let addr = SocketAddr::new(peer_addr.ip(), 8080);

                    if let Ok(x) = locks.nodes_lock_contains_key(&addr) {
                        if !x {
                            Self::add_wakeup_node(
                                self_addr,
                                addr,
                                Arc::clone(&locks_thread),
                                tx_logger,
                            )?;
                        }
                    }
                }
            }
            let tx_logger_cloned = mpsc::Sender::clone(tx_logger);
            let listener_handle = thread::spawn(move || -> io::Result<()> {
                let mut stream = match client_stream {
                    Ok(s) => s,
                    Err(_) => {
                        let _ = tx_logger_cloned.send(LoggerMessage {
                            severity: Severity::Error,
                            message: "No se pudo conectar con cliente".to_string(),
                        });
                        return Err(io::Error::new(
                            io::ErrorKind::NotFound,
                            "No se pudo conectar con cliente\n",
                        ));
                    }
                };
                let _ = Self::handle_received_message(
                    &mut stream,
                    endpoint_states,
                    listener_addr,
                    locks_thread,
                );

                Ok(())
            });

            handles.push(listener_handle);
        }
        Ok(())
    }

    fn handle_received_message(
        stream: &mut dyn Read,
        endpoint_states: Arc<Mutex<Vec<EndpointState>>>,
        listener_addr: SocketAddr,
        locks: Arc<Locks>,
    ) -> Result<(), String> {
        let message = match Message::read_from(stream) {
            Some(m) => m,
            None => return Err("No se pudo desencriptar el mensaje".to_string()),
        };

        match message.get_type() {
            MessageType::Syn => Self::handle_syn_msg(
                message,
                Arc::clone(&endpoint_states),
                listener_addr,
                Arc::clone(&locks),
            ),
            MessageType::Ack => {
                Self::handle_ack_msg(message, Arc::clone(&endpoint_states), listener_addr)
            }
            MessageType::Ack2 => Self::handle_ack2_msg(message, Arc::clone(&endpoint_states)),
        }
    }

    fn add_wakeup_node(
        selfaddr: SocketAddr,
        addr: SocketAddr,
        locks: Arc<Locks>,
        tx_logger: &Sender<LoggerMessage>,
    ) -> io::Result<()> {
        let key = murmur_hash64a(addr.to_string().as_bytes(), SEED);
        if let Ok(None) = locks.nodes_lock_insert(addr, key) {
            if !Nodo::check_if_self_is_new() {
                Nodo::send_schema_changers(&addr);
                let mut stream = TcpStream::connect(selfaddr)?;

                let mut b = Body::StartRebalance { key };

                let frame_active = Frame::new(
                    0x03,
                    0x00,
                    0x00,
                    STARTREBALANCE,
                    b.to_frame()
                        .map_err(|_| io::ErrorKind::ConnectionRefused)?
                        .len() as i32,
                    b,
                );

                let _ = tx_logger.send(LoggerMessage {
                    severity: Severity::Info,
                    message: "Se inicia el rebalanceo".to_string(),
                });

                frame_active
                    .write_from(&mut stream)
                    .map_err(|_| io::ErrorKind::ConnectionRefused)?;
            }
        }
        Ok(())
    }

    fn handle_syn_msg(
        message: Message,
        endpoint_states: Arc<Mutex<Vec<EndpointState>>>,
        listener_addr: SocketAddr,
        locks: Arc<Locks>,
    ) -> Result<(), String> {
        let mut socket = match TcpStream::connect(message.get_port()) {
            Ok(s) => s,
            Err(_) => {
                return Err(format!(
                    "No se pudo conectar con el nodo {}",
                    message.get_port()
                ));
            }
        };

        let endpoint_states_locked = match endpoint_states.lock() {
            Ok(edsl) => edsl,
            Err(_) => return Err("No se pudo hacer lock de endpoint_states".to_string()),
        };
        let ack_message = Message::create_ack_message(
            message,
            &endpoint_states_locked,
            listener_addr,
            Arc::clone(&locks),
        );

        let _ = ack_message.to_writer(&mut socket);
        Ok(())
    }

    fn handle_ack_msg(
        message: Message,
        endpoint_states: Arc<Mutex<Vec<EndpointState>>>,
        listener_addr: SocketAddr,
    ) -> Result<(), String> {
        let mut socket = match TcpStream::connect(message.get_port()) {
            Ok(s) => s,
            Err(_) => {
                return Err(format!(
                    "No se pudo conectar con el nodo {}",
                    message.get_port()
                ));
            }
        };
        let mut endpoint_states_locked = match endpoint_states.lock() {
            Ok(edsl) => edsl,
            Err(_) => return Err("No se pudo hacer lock de endpoint_states".to_string()),
        };
        let ack2_message =
            Message::create_ack2_message(message, &mut endpoint_states_locked, listener_addr);

        let _ = ack2_message.to_writer(&mut socket);

        Ok(())
    }

    pub fn handle_ack2_msg(
        message: Message,
        endpoint_states: Arc<Mutex<Vec<EndpointState>>>,
    ) -> Result<(), String> {
        let mut endpoint_states_locked = match endpoint_states.lock() {
            Ok(edsl) => edsl,
            Err(_) => return Err("No se pudo hacer lock de endpoint_states".to_string()),
        };
        for received_eps in message.statuses_to_update_locally {
            if let Some(index) = endpoint_states_locked
                .iter()
                .position(|eps| eps.has_same_address(&received_eps))
            {
                endpoint_states_locked[index] = received_eps;
            }
        }
        Ok(())
    }

    fn choose_random_node(
        endpoint_states: &[EndpointState],
        source_address: &SocketAddr,
        offset: &u16,
    ) -> Option<EndpointState> {
        loop {
            let mut rng = thread_rng();
            if let Some(&random_item) = endpoint_states.choose(&mut rng) {
                if random_item.get_port_with_offset(offset) != *source_address {
                    return Some(random_item);
                }
            }
        }
    }

    fn port_offset(&self) -> u16 {
        self.port_offset
    }

    fn update_heartbeat_version(
        endpoint_states: &mut Vec<EndpointState>,
        source_address: &SocketAddr,
        offset: &u16,
    ) {
        for eps in endpoint_states {
            if eps.get_port_with_offset(offset) == *source_address {
                eps.update_heartbeat_version();
            }
        }
    }

    fn update_endpoint_state_to_offline(
        endpoint_states: &mut Vec<EndpointState>,
        endpoint_state: &EndpointState,
    ) {
        for eps in endpoint_states {
            if eps == endpoint_state && eps.is_online() {
                eps.set_status_offline();
            }
        }
    }

    fn update_endpoint_state_to_online(
        endpoint_states: &mut Vec<EndpointState>,
        endpoint_state: &EndpointState,
    ) {
        for eps in endpoint_states {
            if eps == endpoint_state && eps.is_offline() {
                eps.set_status_online();
                eps.update_heartbeat_generation();
            }
        }
    }

    fn send_syn_to_random_node(
        endpoint_states_locked: &mut std::sync::MutexGuard<'_, Vec<EndpointState>>,
        listener_addr_sender: SocketAddr,
        port_offset: u16,
        listener_addr: SocketAddr,
    ) {
        let endpoint_state = match Self::choose_random_node(
            &*endpoint_states_locked,
            &listener_addr_sender,
            &port_offset,
        ) {
            Some(eps) => eps,
            None => return,
        };

        let mut socket = match TcpStream::connect(endpoint_state.get_port_with_offset(&port_offset))
        {
            Ok(s) => s,
            Err(_) => {
                Self::update_endpoint_state_to_offline(endpoint_states_locked, &endpoint_state);
                return;
            }
        };
        Self::update_endpoint_state_to_online(endpoint_states_locked, &endpoint_state);
        Self::update_heartbeat_version(endpoint_states_locked, &listener_addr, &port_offset);
        let message_syn =
            Message::create_syn_message(listener_addr_sender, endpoint_states_locked.to_vec());
        let _ = message_syn.to_writer(&mut socket);
    }
}
