use std::net::TcpStream;

use crate::native_protocol::{
    body::Body,
    frame_struct::Frame,
    nperror_enum::NPError,
    utils_native_protocol::{ONE, QUERY},
};

pub const REDUCETIME: f32 = 10000.0;

pub struct Vuelo {
    pub numero: u32,
    pub origen: (f32, f32),
    pub destino: (f32, f32),
    pub velocidad: f32,
}

pub fn norm(x: f32, y: f32) -> f32 {
    ((x * x) + (y * y)).sqrt()
}

pub fn send_query(query: String) -> Result<Frame, NPError> {
    let mut stream = connect()?;

    let mut body = Body::Query {
        query,
        consistency: ONE,
        flags: 0x0,
    };

    let unparsed_body = body.to_frame()?;
    let frame = Frame::new(0x03, 0, 0x3, QUERY, unparsed_body.len() as i32, body);

    frame.write_from(&mut stream)?;

    Frame::read_from(&mut stream)
}

pub fn connect() -> Result<TcpStream, NPError> {
    for ip in [
        "172.20.10.2".to_string(),
        "172.20.10.3".to_string(),
        "172.20.10.4".to_string(),
        "172.20.10.5".to_string(),
        "172.20.10.6".to_string(),
        "172.20.10.7".to_string(),
        "172.20.10.8".to_string(),
        "172.20.10.9".to_string(),
    ] {
        if let Ok(s) = TcpStream::connect(format!("{ip}:8080")) {
            return Ok(s);
        }
    }
    Err(NPError::ServerError(
        "No connection could be established".to_string(),
    ))
}
