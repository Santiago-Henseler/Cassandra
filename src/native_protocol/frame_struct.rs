use serde::{Deserialize, Serialize};
use serde_encrypt::{
    serialize::impls::BincodeSerializer, shared_key::SharedKey, traits::SerdeEncryptSharedKey,
    EncryptedMessage,
};

use super::{body::Body, nperror_enum::NPError};
use std::io::{Read, Write};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    version: u8,
    flags: u8,
    stream: u16,
    opcode: i8,
    length: i32,
    body: Body,
}

impl Frame {
    /// Crea una instancia de Frame con los elementos pasados por parámetro
    pub fn new(version: u8, flags: u8, stream: u16, opcode: i8, length: i32, body: Body) -> Frame {
        Frame {
            version,
            flags,
            stream,
            opcode,
            length,
            body,
        }
    }

    /// Recibe un frame del protocolo nativo de Cassandra contenido en un buffer
    /// que implementa el trait Write, y crea una instancia de Frame que contiene
    /// los elementos del original
    ///
    /// En caso de que el frame recibido sea inválido o que por algún motivo falle
    /// la lectura del stream, devuelve un error
    pub fn read_from<T: Read>(stream: &mut T) -> Result<Frame, NPError> {
        let mut size_buf = [0; 4];
        stream.read_exact(&mut size_buf)?;
        let size = u32::from_be_bytes(size_buf) as usize;

        let mut buf = vec![0; size];
        stream.read_exact(&mut buf)?;

        let encrypted_message = EncryptedMessage::deserialize(buf.to_vec())
            .map_err(|_| NPError::ConfigError("the message cannot be desencrypted".to_string()))?;
        let shared_key = SharedKey::new([0u8; 32]);
        let frame = Frame::decrypt_owned(&encrypted_message, &shared_key)
            .map_err(|_| NPError::ConfigError("the message cannot be desencrypted".to_string()))?;

        Ok(frame)
    }

    /// Recibe un frame del protocolo nativo contenido en un buffer que implementa Read,
    /// y devuelve una instancia de Frame que contiene los elementos del original,
    /// excepto el body, que se setea en None
    pub fn read_frame_info_from<T: Read>(stream: &mut T) -> Result<Frame, NPError> {
        let mut version_buff = [0u8; 1];
        let mut flags_buff = [0u8; 1];
        let mut strm_buff = [0u8; 2];
        let mut opcode_buff = [0u8; 1];
        let mut length_buff = [0u8; 4];

        stream.read_exact(&mut version_buff)?;
        stream.read_exact(&mut flags_buff)?;
        stream.read_exact(&mut strm_buff)?;
        stream.read_exact(&mut opcode_buff)?;
        stream.read_exact(&mut length_buff)?;

        let length = i32::from_be_bytes(length_buff);

        let version = u8::from_be_bytes(version_buff);
        let flags = u8::from_be_bytes(flags_buff);
        let strm = u16::from_be_bytes(strm_buff);
        let opcode = i8::from_be_bytes(opcode_buff);

        Ok(Frame::new(version, flags, strm, opcode, length, Body::None))
    }

    /// Recibe una instancia de Frame, y devuelve un frame del protocolo nativo de Cassandra,
    /// que contiene los elementos del objeto recibido
    pub fn unparse(mut self) -> Result<Vec<u8>, NPError> {
        let mut unparsed = Vec::new();
        unparsed.push(self.version);
        unparsed.push(self.flags);
        unparsed.extend(self.stream.to_be_bytes());
        unparsed.push(self.opcode as u8);
        unparsed.extend(self.length.to_be_bytes());
        let body = self.body.to_frame()?;
        unparsed.extend(body);
        Ok(unparsed)
    }

    /// Recibe una instancia de Frame y un buffer que implementa Write, y escribe en el buffer
    /// el frame del protocolo nativo de Cassandra que contiene los elementos del objeto recibido
    pub fn write_from(self, stream: &mut dyn Write) -> Result<(), NPError> {
        let shared_key = SharedKey::new([0u8; 32]);

        let encrypt_frame = self
            .encrypt(&shared_key)
            .map_err(|_| NPError::ConfigError("the message cannot be encrypted".to_string()))?;
        let encrypt_data = encrypt_frame.serialize();

        let mut message = Vec::new();

        message.extend((encrypt_data.len() as u32).to_be_bytes());
        message.extend(encrypt_data);

        stream
            .write_all(&message)
            .map_err(|_| NPError::StreamError)?;
        let _ = stream.flush();

        Ok(())
    }

    pub fn get_version(&self) -> u8 {
        self.version
    }

    pub fn get_flags(&self) -> u8 {
        self.flags
    }

    pub fn get_stream(&self) -> u16 {
        self.stream
    }

    pub fn get_opcode(&self) -> i8 {
        self.opcode
    }

    pub fn get_length(&self) -> i32 {
        self.length
    }

    pub fn get_body(&self) -> &Body {
        &self.body
    }

    pub fn set_body(&mut self, b: Body) {
        self.body = b;
    }
}

impl SerdeEncryptSharedKey for Frame {
    type S = BincodeSerializer<Self>;
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn test_parse_query_frame() {
        let version: u8 = 0x83;
        let flags: u8 = 0x01;
        let stream = 143 as u16;
        let opcode: i8 = 0x07;

        let mut body = Body::Query {
            query: "SELECT * FROM table".to_string(),
            consistency: 3,
            flags: 0,
        };
        let frame = Frame {
            version,
            flags,
            stream,
            opcode,
            length: body.to_frame().unwrap().len() as i32,
            body: body.clone(),
        };
        let mut buff: Vec<u8> = Vec::new();
        let _ = frame.write_from(&mut buff);
        let frame_rta = Frame::read_from(&mut Cursor::new(buff)).unwrap();

        assert_eq!(
            frame_rta,
            Frame {
                version,
                flags,
                stream,
                opcode,
                length: body.to_frame().unwrap().len() as i32,
                body,
            }
        )
    }

    #[test]
    fn test_unparse_query_frame() {
        let query = "SELECT * FROM table";
        let query_len = query.len() as i32;
        let consistency: u16 = 3;
        let mut body: Vec<u8> = Vec::new();
        body.extend(query_len.to_be_bytes());
        body.extend(query.as_bytes());
        body.extend(consistency.to_be_bytes());
        body.push(0);
        let length = body.len() as i32;
        let frame = Frame {
            version: 0x03,
            flags: 0x00,
            stream: 143 as u16,
            opcode: 0x07,
            length,
            body: Body::Query {
                query: query.to_string(),
                consistency: 3,
                flags: 0,
            },
        };
        let mut expected_result: Vec<u8> = Vec::new();
        expected_result.push(0x03);
        expected_result.push(0x00);
        expected_result.extend((143 as u16).to_be_bytes());
        expected_result.push(0x07);
        expected_result.extend(length.to_be_bytes());
        expected_result.extend(body);
        assert_eq!(frame.unparse(), Ok(expected_result));
    }
}
