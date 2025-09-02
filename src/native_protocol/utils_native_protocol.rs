use crate::config::config_struct::Config;
use crate::nodos::locks::Locks;

use super::{
    body::Body,
    frame_struct::Frame,
    nperror_enum::{get_error_with_code, NPError},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Write},
    net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs},
    sync::Arc,
};

// Operation codes
pub const ERROR: i8 = 0x00;
pub const STARTUP: i8 = 0x01;
pub const READY: i8 = 0x02;
pub const AUTHENTICATE: i8 = 0x03;
pub const QUERY: i8 = 0x07;
pub const RESULT: i8 = 0x08;
pub const NODEQUERY: i8 = -1;
pub const STARTREBALANCE: i8 = -2;
pub const BALANCEQUERY: i8 = -3;

pub const AUTH_RESPONSE: i8 = 0x0F;
pub const AUTH_SUCCESS: i8 = 0x10;
pub const AUTH_CHALLENGE: i8 = 0x0E;

// Error codes
pub const SYNTAXERROR: i32 = 0x2000;
pub const ALREADYEXIST: i32 = 0x2400;
pub const SERVERERROR: i32 = 0x0000;
pub const PROTOCOLERROR: i32 = 0x000A;
pub const AUTHENTICATIONERROR: i32 = 0x0100;
pub const INVALIDERROR: i32 = 0x2200;
pub const UNAUTHORIZED: i32 = 0x2100;
pub const CONFIGERROR: i32 = 0x2300;
pub const UNPREPARED: i32 = 0x2500;
pub const READTIMEOUT: i32 = 0x1200;
pub const WRITETIMEOUT: i32 = 0x1100;

// Consistency level codes
pub const ONE: u16 = 0x0001;
pub const QUORUM: u16 = 0x0004;
pub const ALL: u16 = 0x0005;

pub fn get_int_from_unparsed(frame_iter: &mut std::vec::IntoIter<u8>) -> Result<i32, NPError> {
    Ok(i32::from_be_bytes([
        frame_iter
            .next()
            .ok_or(NPError::SyntaxError("Size body is invalid".to_string()))?,
        frame_iter
            .next()
            .ok_or(NPError::SyntaxError("Size body is invalid".to_string()))?,
        frame_iter
            .next()
            .ok_or(NPError::SyntaxError("Size body is invalid".to_string()))?,
        frame_iter
            .next()
            .ok_or(NPError::SyntaxError("Size body is invalid".to_string()))?,
    ]))
}

fn dispatch_query_and_get_response(
    query: &str,
    consistency: u16,
    request: &Frame,
    stream: &mut TcpStream,
) -> Result<Option<Frame>, NPError> {
    let mut body = Body::NodeQuery {
        query: query.to_string(),
        consistency,
    };
    let body_unparse = body.to_frame()?;
    let to_dispatch = Frame::new(
        request.get_version(),
        request.get_flags(),
        request.get_stream(),
        NODEQUERY,
        body_unparse.len() as i32,
        body,
    );

    to_dispatch.write_from(stream)?;

    stream.shutdown(Shutdown::Write)?;

    if query.to_uppercase().starts_with("CREATE KEYSPACE") {
        return Ok(None);
    }

    let response = Frame::read_from(stream)?;
    Ok(Some(response))
}
///
/// Envia la query como mensaje interno al nodo que escucha en addr
/// Y espera que el nodo le devuelva la respuesta a esa consulta
///
pub fn dispatch_response<A: ToSocketAddrs>(
    addr: A,
    query: &str,
    consistency: u16,
    request: &Frame,
    self_node_key: u64,
    locks: Option<Arc<Locks>>,
    ks_name: &str,
) -> Result<Body, NPError> {
    let mut addr_str = String::new();
    if let Ok(socket_addrs) = addr.to_socket_addrs() {
        if let Some(socket_addr) = socket_addrs.into_iter().next() {
            addr_str = socket_addr.to_string();
        }
    }
    if let Ok(mut stream) = TcpStream::connect(addr) {
        let response =
            match dispatch_query_and_get_response(query, consistency, request, &mut stream)? {
                Some(r) => r,
                None => {
                    return Ok(Body::None);
                }
            };
        let body = response.get_body();

        match body {
            Body::RowsResult { flags, size, rows } => Ok(Body::RowsResult {
                flags: *flags,
                size: *size,
                rows: rows.to_vec(),
            }),
            Body::VoidResult() => Ok(Body::VoidResult()),
            Body::Error { err_code, err_type } => {
                Err(get_error_with_code(*err_code, err_type.as_str())
                    .unwrap_or(NPError::ServerError("Unknown error".to_string())))
            }
            _ => Err(NPError::ServerError("Unknown error".to_string())),
        }
    } else if self_node_key > 0 && !query.to_uppercase().starts_with("SELECT ") {
        if let Some(l) = locks {
            add_new_hint(addr_str, query, self_node_key, l, ks_name);
        }
        Ok(Body::VoidResult())
    } else {
        Ok(Body::VoidResult())
    }
}

fn add_new_hint(addr: String, query: &str, self_node_key: u64, locks: Arc<Locks>, ks_name: &str) {
    {
        let _lock = locks.get_hints_mutex().lock().unwrap();
        let file_name = format!("hints/{}", self_node_key);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(file_name.clone());
        if let Ok(mut f) = file {
            let ks_name_hint = match ks_name {
                "" => "_",
                _ => ks_name,
            };
            let _ = f.write_all(format!("{} {} {}\n", addr, ks_name_hint, query).as_bytes());
        }
    }
}

fn get_hint_parts(hint: &str) -> (&str, &str, &str) {
    let parts = hint.split_once(' ').unwrap_or_default();
    let addr = parts.0;
    let query_and_ks_name = parts.1.split_once(' ').unwrap_or_default();
    let ks_name = query_and_ks_name.0;
    let ks_name_without_folder = ks_name.split_once('/').unwrap_or(("", "_")).1;
    let query = query_and_ks_name.1;
    (addr, ks_name_without_folder, query)
}

fn send_use_query(
    peer_addr: &str,
    ks_name_without_folder: &str,
    line: &str,
    last_ks_set: &mut String,
    tmp: &mut File,
) -> Result<bool, NPError> {
    if let Ok(mut s) = TcpStream::connect(peer_addr) {
        if ks_name_without_folder == "_" {
            return Ok(true);
        }
        *last_ks_set = ks_name_without_folder.to_string();
        let use_query = format!("USE {}", ks_name_without_folder);
        let mut body = Body::NodeQuery {
            query: use_query.clone(),
            consistency: ONE,
        };
        if let Ok(unparsed_body) = body.to_frame() {
            let sent_hint = Frame::new(0, 0, 0, NODEQUERY, unparsed_body.len() as i32, body);
            sent_hint.write_from(&mut s)?;
            Frame::read_from(&mut s)?;
        }
    } else {
        tmp.write_all(format!("{}\n", line).as_bytes())?;
        return Ok(false);
    }
    Ok(true)
}

fn setup_files(my_key: u64) -> Result<(String, String, File, File), NPError> {
    let path = format!("hints/{}", my_key);
    let tmp_path = format!("hints/{}_tmp", my_key);
    let file = fs::File::open(path.clone())
        .map_err(|_| NPError::Unprepared("Nodo sin hinted handoff".to_string()))?;
    let tmp = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(tmp_path.clone())?;
    Ok((path, tmp_path, file, tmp))
}

fn send_current_hint(
    peer_addr: &str,
    query: &str,
    tmp: &mut File,
    line: &str,
) -> Result<(), NPError> {
    if let Ok(mut s) = TcpStream::connect(peer_addr) {
        let mut body = Body::NodeQuery {
            query: query.to_string(),
            consistency: ONE,
        };
        if let Ok(unparsed_body) = body.to_frame() {
            let sent_hint = Frame::new(0, 0, 0, NODEQUERY, unparsed_body.len() as i32, body);
            sent_hint.write_from(&mut s)?;
            Frame::read_from(&mut s)?;
        }
    } else {
        tmp.write_all(format!("{}\n", line).as_bytes())?;
    }
    Ok(())
}

pub fn send_hints(my_key: u64, peer_addr: &str, locks: Arc<Locks>) -> Result<(), NPError> {
    let _lock = locks.get_hints_mutex().lock().unwrap();
    let (path, tmp_path, file, mut tmp) = setup_files(my_key)?;
    let mut lines = BufReader::new(file).lines();
    let mut last_ks_set = String::new();
    while let Some(Ok(line)) = lines.next() {
        let (addr, ks_name_without_folder, query) = get_hint_parts(&line);
        if addr == peer_addr {
            if ks_name_without_folder != last_ks_set {
                match send_use_query(
                    peer_addr,
                    ks_name_without_folder,
                    &line,
                    &mut last_ks_set,
                    &mut tmp,
                ) {
                    Ok(false) => {
                        continue;
                    }
                    Err(e) => return Err(e),
                    _ => {}
                }
            }
            send_current_hint(peer_addr, query, &mut tmp, &line)?;
        } else {
            tmp.write_all(format!("{}\n", line).as_bytes())?;
        }
    }
    std::fs::rename(tmp_path, path)?;

    Ok(())
}

///
/// Recorre todos los puertos abiertos y devuelve una lista con los que se pudo conectar (Nodos activos)
///
pub fn get_nodes() -> Result<Vec<SocketAddr>, NPError> {
    let mut socketaddrs = Vec::<SocketAddr>::new();

    let config = Config::new()?;

    for i in 2..config.get_node_capacity() {
        let ip = IpAddr::V4(Ipv4Addr::new(172, 20, 10, i as u8));
        let addr = SocketAddr::new(ip, 8080);

        if TcpStream::connect(addr).is_ok() {
            socketaddrs.push(addr);
        }
    }

    Ok(socketaddrs)
}
