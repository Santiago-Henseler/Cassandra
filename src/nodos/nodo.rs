use super::end_point_state::EndpointState;
use crate::cql::query::{cql_handler, Query};
use crate::cql::r#use::Use;
use crate::gossip::Gossip;
use crate::keyspace::Keyspace;
use crate::keyspace::SEED;
use crate::logger::{Logger, LoggerMessage, Severity};
use crate::native_protocol::body::Body;
use crate::native_protocol::frame_struct::Frame;
use crate::native_protocol::nperror_enum::NPError;
use crate::native_protocol::responses::{
    response_auth, response_create_table, response_error, response_query, response_set_keyspace,
    response_startup,
};

use crate::native_protocol::utils_native_protocol::{
    dispatch_response, AUTH_RESPONSE, BALANCEQUERY, ERROR, NODEQUERY, ONE, QUERY, STARTUP,
};
use crate::nodos::{locks::Locks, threadpool_node::threadpool_node_struct::ThreadPoolNode};
use murmurhash64::murmur_hash64a;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, prelude::*, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;

pub const QUERY_PORT: u16 = 8080;
pub const GOSSIP_PORT_OFFSET: u16 = 10;
pub const COOLDOWN_REBALANCE: u16 = 300; // SECS
pub const LOGGER_FILENAME: &str = "log.txt";

pub struct Nodo {
    listener: TcpListener,
    threadpool: ThreadPoolNode,
    keyspace: Option<Keyspace>,
    gossiper: Gossip,
    locks: Arc<Locks>,
}

impl Nodo {
    pub fn new(addrs: &[SocketAddr], capacity: usize) -> Result<Self, NPError> {
        let listener = TcpListener::bind(addrs)?;
        let keyspace: Option<Keyspace> = None;

        // logger
        let mut logger = Logger::new();
        let tx_logger: Sender<LoggerMessage> = logger.get_sender();

        let _ = tx_logger.send(LoggerMessage {
            severity: Severity::Info,
            message: format!("New node in port: {:?}", listener.local_addr()),
        });

        add_outputs_to_logger(&mut logger);

        let _ = logger.start();

        let mut gossip_addr = listener.local_addr()?;

        let self_key = murmur_hash64a(gossip_addr.to_string().as_bytes(), SEED);
        let locks = Locks::new(gossip_addr, self_key);

        gossip_addr.set_port(gossip_addr.port() + GOSSIP_PORT_OFFSET);
        let mut ips: Vec<SocketAddr> = Vec::new();
        for i in 2..10 {
            ips.push(SocketAddr::new(
                std::net::IpAddr::V4(std::net::Ipv4Addr::new(172, 20, 10, i)),
                8080,
            ));
        }

        let gossiper = match Gossip::new(
            get_nodes_endpointstate(&ips),
            gossip_addr,
            GOSSIP_PORT_OFFSET,
        ) {
            Ok(g) => g,
            Err(_) => {
                let _ = tx_logger.send(LoggerMessage {
                    severity: Severity::Error,
                    message: "Error al crear el gossiper".to_string(),
                });
                return Err(NPError::ServerError(
                    "Error al crear el gossiper".to_string(),
                ));
            }
        };

        let _ = tx_logger.send(LoggerMessage {
            severity: Severity::Info,
            message: "Nodo new: gossiper ok".to_string(),
        });

        let mut nodo: Nodo = Self {
            listener,
            threadpool: ThreadPoolNode::new(capacity)?,
            keyspace,
            gossiper,
            locks: Arc::new(locks),
        };

        nodo.run(tx_logger)?;

        Ok(nodo)
    }

    fn handle_set_ks_coordinator(
        &mut self,
        query_parsed_and_unparsed: (&str, &Use),
        consistency: u16,
        mut stream: TcpStream,
        req: &Frame,
        sent_ks: &mut Arc<Option<Keyspace>>,
    ) {
        let (query, use_query) = query_parsed_and_unparsed;
        self.handle_set_ks(use_query, &mut stream, req.clone(), sent_ks);
        if let Err(e) = self.alert_schema_change(query, consistency, req, use_query.ks_name.clone())
        {
            response_error(&mut stream, req, e);
        };
    }

    fn handle_create_table_coordinator(
        &mut self,
        query: &str,
        consistency: u16,
        mut stream: TcpStream,
        req: &Frame,
        sent_ks: &mut Arc<Option<Keyspace>>,
    ) {
        if let Some(ks) = &self.keyspace {
            match self.alert_schema_change(query, consistency, req, ks.get_name().to_string()) {
                Ok(_) => {}
                Err(e) => {
                    response_error(&mut stream, req, e);
                }
            }
            response_create_table(req.clone(), &mut stream, &mut self.keyspace);
            *sent_ks = Arc::new(self.keyspace.clone());
        } else {
            response_error(
                &mut stream,
                req,
                NPError::ServerError("Keyspace not set".to_string()),
            );
        }
    }

    fn handle_rebalance_merge(
        &self,
        keyspace: String,
        table: String,
        payload: String,
        locks: Arc<Locks>,
    ) -> Result<(), NPError> {
        let ks = Keyspace::get_keyspace(&keyspace)?;
        ks.rebalance_merge(table, payload, locks)?;
        Ok(())
    }

    /// Ejecuta rebalanceo en cada keyspace dentro del directorio KEYSPACES/
    fn rebalance(&self, new_node_key: u64) -> Result<(), NPError> {
        for entry in std::fs::read_dir("KEYSPACES")? {
            let entry = entry.map_err(|_| NPError::Invalid("path not found".to_string()))?;

            if let Some(ks_name) = entry.path().to_str() {
                if let Ok(keyspace) = Keyspace::get_keyspace(ks_name) {
                    if let Some(key_segment) = keyspace
                        .return_segment_for_rebalance(&new_node_key, Arc::clone(&self.locks))
                    {
                        keyspace.rebalance_filescan(&key_segment, Arc::clone(&self.locks))?;
                        // Envio las tablas al nuevo nodo
                        self.send_rebalance_tables(
                            &keyspace,
                            new_node_key,
                            Arc::clone(&self.locks),
                        )?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Ejecuta rebalanceo en cada ks
    fn send_rebalance_tables(
        &self,
        keyspace: &Keyspace,
        key: u64,
        locks: Arc<Locks>,
    ) -> Result<(), NPError> {
        for table in keyspace.tables.values() {
            let addr = locks.nodes_lock_get_addr(key)?;
            let path = table.get_path_for_rebalance_tmp(&table.get_name(), true);
            let file = match std::fs::OpenOptions::new().read(true).open(&path) {
                Ok(f) => f,
                Err(_) => continue, // esa tabla no tiene informacion para ese nodo
            };
            let lines = BufReader::new(file);
            let mut size = 0;
            let mut payload = String::new();

            for rline in lines.lines() {
                let line = rline?;
                payload.push_str(&line);
                payload.push('\n');
                size += 1;
                if size >= 6 {
                    let mut stream = TcpStream::connect(addr)?;
                    let mut b = Body::BalanceQuery {
                        keyspace: keyspace.name.to_string(),
                        table: table.get_name(),
                        payload: payload.to_string(),
                    };
                    let unparsed_body = b.to_frame()?;
                    let frame = Frame::new(
                        0x03,
                        0x00,
                        0x00,
                        BALANCEQUERY,
                        unparsed_body.len() as i32,
                        b,
                    );
                    frame.write_from(&mut stream)?;
                    size = 0;
                    payload.clear();
                }
            }

            if !payload.is_empty() {
                let mut stream = TcpStream::connect(addr)?;
                let mut b = Body::BalanceQuery {
                    keyspace: keyspace.name.to_string(),
                    table: table.get_name(),
                    payload,
                };
                let unparsed_body = b.to_frame()?;
                let frame = Frame::new(
                    0x03,
                    0x00,
                    0x00,
                    BALANCEQUERY,
                    unparsed_body.len() as i32,
                    b,
                );

                frame.write_from(&mut stream)?;
            }
            std::fs::remove_file(&path)?;
        }
        Ok(())
    }

    fn handle_set_ks(
        &mut self,
        use_query: &Use,
        stream: &mut TcpStream,
        req: Frame,
        sent_ks: &mut Arc<Option<Keyspace>>,
    ) {
        let ks_name = &use_query.ks_name;
        match Keyspace::get_keyspace(format!("KEYSPACES/{}", ks_name).as_str()) {
            Ok(keyspace) => {
                self.keyspace = Some(keyspace);
                if let Some(ks) = &mut self.keyspace {
                    match self.listener.local_addr() {
                        Ok(addr) => {
                            ks.self_node = addr.to_string();
                            response_set_keyspace(req, stream, ks.get_name());
                        }
                        Err(e) => response_error(stream, &req, e.into()),
                    }
                }
                *sent_ks = Arc::new(self.keyspace.clone());
            }
            Err(e) => response_error(stream, &req, e),
        }
    }

    fn handle_query(
        &mut self,
        query: &str,
        consistency: u16,
        mut stream: TcpStream,
        req: Frame,
        sent_ks: &mut Arc<Option<Keyspace>>,
    ) {
        match cql_handler(query) {
            Ok(Query::SetKeyspace(use_query)) => {
                self.handle_set_ks_coordinator(
                    (query, &use_query),
                    consistency,
                    stream,
                    &req,
                    sent_ks,
                );
            }
            Ok(Query::CREATEKEYSPACE(create_ks_query)) => {
                if let Err(e) = Keyspace::create(create_ks_query) {
                    response_error(&mut stream, &req, e);
                } else {
                    let _ = self.alert_schema_change(query, consistency, &req, "".to_string());
                }
            }
            Ok(Query::CREATETABLE(_)) => {
                self.handle_create_table_coordinator(query, consistency, stream, &req, sent_ks)
            }
            _ => self.threadpool.node_execute(
                request_handler,
                stream,
                req,
                Arc::clone(sent_ks),
                Arc::clone(&self.locks),
            ),
        }
    }

    fn handle_node_query(
        &mut self,
        query: &str,
        mut stream: TcpStream,
        req: Frame,
        sent_ks: &mut Arc<Option<Keyspace>>,
    ) {
        match cql_handler(query) {
            Ok(Query::SetKeyspace(use_query)) => {
                if let Err(e) = Self::add_query_to_schema_changers(query, Arc::clone(&self.locks)) {
                    return response_error(&mut stream, &req, e);
                }
                self.handle_set_ks(&use_query, &mut stream, req, sent_ks);
            }
            Ok(Query::CREATETABLE(_)) => {
                if let Err(e) = Self::add_query_to_schema_changers(query, Arc::clone(&self.locks)) {
                    return response_error(&mut stream, &req, e);
                }
                response_create_table(req, &mut stream, &mut self.keyspace);
                *sent_ks = Arc::new(self.keyspace.clone());
            }
            Ok(Query::CREATEKEYSPACE(create_ks_query)) => {
                if let Err(e) = Self::add_query_to_schema_changers(query, Arc::clone(&self.locks)) {
                    return response_error(&mut stream, &req, e);
                }
                if let Err(e) = Keyspace::create(create_ks_query) {
                    response_error(&mut stream, &req, e);
                }
            }
            _ => self.threadpool.node_execute(
                request_handler,
                stream,
                req,
                Arc::clone(sent_ks),
                Arc::clone(&self.locks),
            ),
        }
    }

    fn run(&mut self, tx_logger: Sender<LoggerMessage>) -> Result<(), NPError> {
        let _ = tx_logger.send(LoggerMessage {
            severity: Severity::Info,
            message: "Nodo run".to_string(),
        });
        let mut sent_ks = Arc::new(self.keyspace.clone());
        let listener_clone = self.listener.try_clone()?;
        let tx_logger_cloned = mpsc::Sender::clone(&tx_logger);
        let _ = match self
            .gossiper
            .initiate(Arc::clone(&self.locks), tx_logger_cloned)
        {
            Ok(h) => h,
            Err(_) => {
                return Err(NPError::ServerError(
                    "Error al iniciar el gossiper".to_string(),
                ));
            }
        };
        for mut stream in listener_clone.incoming().flatten() {
            let req_res = Frame::read_from(&mut stream);
            if let Err(e) = req_res {
                response_error(
                    &mut stream,
                    &Frame::new(0x03, 0x00, 0, ERROR, 0, Body::None),
                    e,
                );
                continue;
            }
            let req: Frame = req_res?;
            let req_body = req.get_body().clone();
            match req_body {
                Body::StartRebalance { key } => {
                    let _ = tx_logger.send(LoggerMessage {
                        severity: Severity::Info,
                        message: "Comenzando el rebalanceo".to_string(),
                    });
                    let _ = self.rebalance(key);
                }
                Body::Query {
                    query, consistency, ..
                } => {
                    let _ = tx_logger.send(LoggerMessage {
                        severity: Severity::Info,
                        message: format!("{}: {}", "Query recibida", query),
                    });
                    self.handle_query(&query, consistency, stream, req, &mut sent_ks);
                }
                Body::BalanceQuery {
                    keyspace,
                    table,
                    payload,
                } => {
                    let _ = tx_logger.send(LoggerMessage {
                        severity: Severity::Info,
                        message: format!(
                            "{} {} {} {}",
                            "Rebalanciando keyspace ", keyspace, " en tabla ", table
                        ),
                    });
                    let _ = self.handle_rebalance_merge(
                        keyspace,
                        table,
                        payload,
                        Arc::clone(&self.locks),
                    );
                }
                Body::NodeQuery { query, .. } => {
                    let _ = tx_logger.send(LoggerMessage {
                        severity: Severity::Info,
                        message: format!("{}: {}", "Query de nodo recibida", query),
                    });
                    self.handle_node_query(&query, stream, req, &mut sent_ks);
                }

                _ => self.threadpool.node_execute(
                    request_handler,
                    stream,
                    req,
                    Arc::clone(&sent_ks),
                    Arc::clone(&self.locks),
                ),
            };
        }
        Ok(())
    }

    ///
    ///  Avisa al resto de nodos de la creacion de una nueva tabla o cambio de keyspaces
    ///
    fn alert_schema_change(
        &self,
        query: &str,
        consistency: u16,
        request: &Frame,
        ks_name: String,
    ) -> Result<(), NPError> {
        Self::add_query_to_schema_changers(query, Arc::clone(&self.locks))?;
        let self_node = self.listener.local_addr()?;
        let self_node_str = self_node.to_string();

        let key = murmur_hash64a(self_node_str.as_bytes(), SEED);

        if let Ok(nodes_lock) = self.locks.get_nodes_rwlock().read() {
            for nodo in nodes_lock.keys() {
                if nodo.to_string() != self_node_str {
                    let _ = dispatch_response(
                        nodo,
                        query,
                        consistency,
                        request,
                        key,
                        Some(Arc::clone(&self.locks)),
                        &ks_name,
                    );
                }
            }
        }

        Ok(())
    }

    fn add_if_not_exists(query: &str) -> String {
        let mut final_query = String::from(query);
        if !query.to_uppercase().contains("IF NOT EXISTS")
            && query.to_uppercase().contains("CREATE")
        {
            if query.ends_with(';') {
                let _ = final_query.pop();
            }
            final_query.push_str(" IF NOT EXISTS;");
        }
        final_query
    }

    fn add_query_to_schema_changers(query: &str, locks: Arc<Locks>) -> Result<(), NPError> {
        let query_to_add = Self::add_if_not_exists(query);
        let _lock = locks.get_sch_mutex().lock().unwrap();
        match OpenOptions::new()
            .create(true)
            .append(true)
            .open("/cassandra/schema_changers")
        {
            Ok(mut f) => {
                if !std::fs::read_to_string("/cassandra/schema_changers")
                    .expect("File not exist")
                    .contains(&format!("{query_to_add}\n"))
                {
                    let _ = f.write_all(format!("{query_to_add}\n").as_bytes());
                }
            }
            Err(_) => {
                return Err(NPError::ServerError(
                    "System failure, try again".to_string(),
                ))
            }
        };

        Ok(())
    }

    pub fn send_schema_changers(addr: &SocketAddr) {
        let file = match OpenOptions::new()
            .read(true)
            .open("/cassandra/schema_changers")
        {
            Ok(f) => f,
            _ => return,
        };
        let reader = BufReader::new(file);
        for line in reader.lines().map_while(Result::ok) {
            let mut body = Body::NodeQuery {
                query: line,
                consistency: ONE,
            };
            match body.to_frame() {
                Ok(unparsed_body) => {
                    let response = Frame::new(
                        0x03,
                        0x00,
                        0x00,
                        NODEQUERY,
                        unparsed_body.len() as i32,
                        body,
                    );
                    if let Ok(mut stream) = TcpStream::connect(addr) {
                        let _ = response.write_from(&mut stream);
                        let _ = stream.shutdown(std::net::Shutdown::Write);
                    }
                }
                Err(_) => {
                    continue;
                }
            };
        }
    }

    /// Chequea si el nodo es nuevo. Ante la duda devuelve falso
    /// NOTA: Ambiente Linux/Unix
    pub fn check_if_self_is_new() -> bool {
        if let Ok(uptime) = std::process::Command::new("ps")
            .arg("-p")
            .arg("1")
            .arg("-o")
            .arg("etime")
            .output()
        {
            match String::from_utf8(uptime.stdout) {
                Err(_) => return false,
                Ok(uptime) => {
                    let uptime = uptime.split('\n').collect::<Vec<&str>>();
                    if uptime[0].eq("ELAPSED") && uptime.len() == 2 {
                        let uptime = uptime[1].split(':').collect::<Vec<&str>>();
                        if uptime.len() == 2 {
                            match uptime[0].parse::<u16>() {
                                Err(_) => return false,
                                Ok(mins) => return mins * 60 < COOLDOWN_REBALANCE,
                            }
                        } else {
                            return false;
                        }
                    } else {
                        return false;
                    }
                }
            }
        }
        false
    }

    /// Funcion auxiliar. Consigue ip del servidor
    /// NOTA: Solo ambiente Unix/Linux
    pub fn get_host_ip() -> Result<std::net::IpAddr, NPError> {
        let ip = std::process::Command::new("hostname").arg("-i").output()?;
        let ip = String::from_utf8(ip.stdout)?;
        let ip = ip.replace("\n", "");
        let ip = ip.split(".").collect::<Vec<&str>>();

        Ok(std::net::IpAddr::V4(std::net::Ipv4Addr::new(
            ip[0].parse::<u8>()?,
            ip[1].parse::<u8>()?,
            ip[2].parse::<u8>()?,
            ip[3].parse::<u8>()?,
        )))
    }
}

fn add_outputs_to_logger(logger: &mut Logger) {
    logger.add_output(Box::new(io::stdout()));
    let file = match File::create(LOGGER_FILENAME) {
        Ok(f) => f,
        Err(_) => return,
    };
    logger.add_output(Box::new(file));
}

fn get_nodes_endpointstate(addrs: &[SocketAddr]) -> Vec<EndpointState> {
    let mut vec = Vec::<EndpointState>::new();

    for addr in addrs {
        vec.push(EndpointState::new(*addr));
    }
    vec
}

pub fn request_handler(
    mut stream: TcpStream,
    request: Frame,
    ks: Arc<Option<Keyspace>>,
    locks: Arc<Locks>,
) {
    let mut users = HashMap::<&str, &[u8]>::new();
    users.insert("usr", "psw".as_bytes());

    match request.get_opcode() {
        STARTUP => response_startup(request, &mut stream), // respuesta al STARTUP
        AUTH_RESPONSE => response_auth(request, &mut stream), // respuesta al AUTH_RESPONSE
        QUERY | NODEQUERY => response_query(request, &mut stream, ks, locks), // respuesta a QUERY
        _ => response_error(
            &mut stream,
            &request,
            NPError::ProtocolError("Invalid opcode".to_string()),
        ),
    };
}
