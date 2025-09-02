use crate::cql::query::{cql_handler, Query};
use crate::native_protocol::nperror_enum::get_error_with_code;
use crate::native_protocol::nperror_enum::NPError;
use crate::native_protocol::utils_native_protocol::{
    AUTHENTICATE, AUTH_RESPONSE, ERROR, QUERY, READY, RESULT,
};
use crate::native_protocol::{body::Body, frame_struct::Frame};
use sasl::client::mechanisms::{Plain as ClientPlain, Scram as ClientScram};
use sasl::client::Mechanism as ClientMechanism;
use sasl::common::scram::{Sha1, Sha256};
use sasl::common::Credentials;
use serde_encrypt::shared_key::SharedKey;
use serde_encrypt::traits::SerdeEncryptSharedKey;
use std::collections::HashMap;
use std::io::Write;
use std::net::TcpStream;

#[derive(Clone)]
pub struct User {
    credentials: Option<Credentials>,
    ips: Vec<String>,
}

impl User {
    // Inicia la conexión con el servidor, enviando un StartUp
    // Si la respuesta es Authenticate, comienza el proceso de autenticación
    // Si la respuesta es un error, devuelve ese error
    // Finalmente, devuelve un User con los puertos recibidos por parámetro
    pub fn start_up(ips: Vec<String>, credentials: Option<Credentials>) -> Result<User, NPError> {
        let mut fields = HashMap::new();
        fields.insert("CQL_VERSION".to_string(), "3.0.0".to_string());
        let mut body = Body::StartUp(fields);
        let unparsed_body = body.to_frame()?;
        let frame = Frame::new(0x03, 0x00, 0, 0x01, unparsed_body.len() as i32, body);
        let mut stream = User::establish_connection(&ips)?;
        frame.write_from(&mut stream)?;
        let response = Frame::read_from(&mut stream)?;
        let user = User { ips, credentials };
        user.handle_response(&response)?;
        Ok(user)
    }

    // Envia una query al servidor y devuelve la respuesta
    pub fn send_query(&self, query: &str, stream: u16, consistency: u16) -> Result<Frame, NPError> {
        let mut body = Body::Query {
            query: query.to_string(),
            consistency,
            flags: 0,
        };
        let mut is_create_ks = false;
        if let Body::Query { ref query, .. } = body {
            if let Query::CREATEKEYSPACE(_) = cql_handler(query)? {
                is_create_ks = true;
            }
        }

        let unparsed_body = body.to_frame()?;
        let frame = Frame::new(0x03, 0, stream, QUERY, unparsed_body.len() as i32, body);
        let mut stream = User::establish_connection(&self.ips)?;
        frame.write_from(&mut stream)?;

        if is_create_ks {
            return Ok(Frame::new(0x03, 0, 0, RESULT, 0, Body::VoidResult()));
        }

        let response = Frame::read_from(&mut stream)?;

        self.handle_response(&response)?;

        Ok(response)
    }

    // Intenta conectarse a todas las ips recibidos por parámetro
    // hasta que logra establecer una conexión, en cuyo caso devuelve el stream
    // Si no logra establecer una conexión, devuelve un error de servidor
    fn establish_connection(ips: &Vec<String>) -> Result<TcpStream, NPError> {
        for ip in ips {
            if let Ok(s) = TcpStream::connect(format!("{ip}:8080")) {
                return Ok(s);
            }
        }
        Err(NPError::ServerError(
            "No connection could be established".to_string(),
        ))
    }

    fn create_client_mechs(
        creds: &Credentials,
    ) -> Result<(ClientScram<Sha1>, ClientScram<Sha256>, ClientPlain), NPError> {
        let client_mech_sha1 = ClientScram::<Sha1>::from_credentials(creds.clone())
            .map_err(|e| NPError::SASLError(e.to_string()))?;
        let client_mech_sha256 = ClientScram::<Sha256>::from_credentials(creds.clone())
            .map_err(|e| NPError::SASLError(e.to_string()))?;
        let client_mech_plain = ClientPlain::from_credentials(creds.clone())
            .map_err(|e| NPError::SASLError(e.to_string()))?;
        Ok((client_mech_sha1, client_mech_sha256, client_mech_plain))
    }

    // Envia la primer respuesta de autenticación al servidor
    // según el mecanismo propuesto por el mismo
    fn initial_auth_response(
        mech: &str,
        client_mech_sha1: &mut ClientScram<Sha1>,
        client_mech_sha256: &mut ClientScram<Sha256>,
        client_mech_plain: &mut ClientPlain,
        stream: &mut TcpStream,
    ) -> Result<(), NPError> {
        let init = match mech {
            "SCRAM-SHA-1" => client_mech_sha1.initial(),
            "SCRAM-SHA-256" => client_mech_sha256.initial(),
            "PLAIN" => client_mech_plain.initial(),
            _ => return Err(NPError::SASLError("Unknown mechanism".to_string())),
        };
        let mut body = Body::AuthResponse(init.clone());
        let unparsed_body = body.to_frame()?;
        let frame = Frame::new(0x03, 0, 0, AUTH_RESPONSE, unparsed_body.len() as i32, body);
        frame.write_from(stream)?;

        Ok(())
    }

    // Recibe un challenge del servidor y responde según el mecanismo propuesto
    fn respond_challenge(
        mech: &str,
        client_mech_plain: &mut ClientPlain,
        client_mech_sha1: &mut ClientScram<Sha1>,
        client_mech_sha256: &mut ClientScram<Sha256>,
        data: &[u8],
        stream: &mut TcpStream,
    ) -> Result<(), NPError> {
        let msg = match mech {
            "SCRAM-SHA-1" => client_mech_sha1
                .response(data)
                .map_err(|e| NPError::SASLError(e.to_string()))?,
            "SCRAM-SHA-256" => client_mech_sha256
                .response(data)
                .map_err(|e| NPError::SASLError(e.to_string()))?,
            "PLAIN" => client_mech_plain
                .response(data)
                .map_err(|e| NPError::SASLError(e.to_string()))?,
            _ => return Err(NPError::SASLError("Unknown mechanism".to_string())),
        };
        let mut body = Body::AuthResponse(msg.clone());
        let unparsed_body = body.to_frame()?;
        let frame = Frame::new(0x03, 0, 0, AUTH_RESPONSE, unparsed_body.len() as i32, body);
        let shared_key = SharedKey::new([0u8; 32]);
        let encrypt_frame = frame
            .encrypt(&shared_key)
            .map_err(|_| NPError::ConfigError("the message cannot be encrypted".to_string()))?;
        stream
            .write_all(&encrypt_frame.serialize())
            .map_err(|_| NPError::StreamError)?;

        Ok(())
    }

    // Chequea si la respuesta del servidor es un AuthSuccess y si lo es, la procesa
    // Si no es un AuthSuccess, devuelve un error de autenticación
    fn check_auth_result(
        mech: &str,
        client_mech_plain: &mut ClientPlain,
        client_mech_sha1: &mut ClientScram<Sha1>,
        client_mech_sha256: &mut ClientScram<Sha256>,
        challenge: Frame,
    ) -> Result<(), NPError> {
        if let Body::AuthSuccess(b) = challenge.get_body() {
            match mech {
                "SCRAM-SHA-1" => client_mech_sha1
                    .success(b)
                    .map_err(|e| NPError::SASLError(e.to_string()))?,
                "SCRAM-SHA-256" => client_mech_sha256
                    .success(b)
                    .map_err(|e| NPError::SASLError(e.to_string()))?,
                "PLAIN" => client_mech_plain
                    .success(b)
                    .map_err(|e| NPError::SASLError(e.to_string()))?,
                _ => return Err(NPError::SASLError("Unknown mechanism".to_string())),
            }
            return Ok(());
        }
        Err(NPError::SASLError("Authentication failed".to_string()))
    }

    // Lleva adelante el proceso desde autenticación desde el lado del user,
    // enviando la primer respuesta que comienza el intercambio y respondiendo
    // los challenges que el servidor envía, respetando el mecanismo propuesto por
    // el servidor en el Authenticate.
    // Si el proceso es exitoso, devuelve Ok(())
    // Si el proceso falla, devuelve un error de autenticación
    fn start_auth_exchange(&self, response: &Frame) -> Result<(), NPError> {
        let mut stream = User::establish_connection(&self.ips)?;
        let mech = match response.get_body() {
            Body::Authenticate(mech_name) => mech_name,
            _ => return Err(NPError::SASLError("Unknown mechanism".to_string())),
        };
        let (mut client_mech_sha1, mut client_mech_sha256, mut client_mech_plain) =
            match &self.credentials {
                Some(creds) => User::create_client_mechs(creds)?,
                None => User::create_client_mechs(&Credentials::default())?,
            };

        User::initial_auth_response(
            mech.as_str(),
            &mut client_mech_sha1,
            &mut client_mech_sha256,
            &mut client_mech_plain,
            &mut stream,
        )?;
        let mut challenge = Frame::read_from(&mut stream)?;
        while let Body::AuthChallenge(data) = challenge.get_body() {
            User::respond_challenge(
                mech,
                &mut client_mech_plain,
                &mut client_mech_sha1,
                &mut client_mech_sha256,
                data,
                &mut stream,
            )?;
            challenge = Frame::read_from(&mut stream)?;
        }
        User::check_auth_result(
            mech,
            &mut client_mech_plain,
            &mut client_mech_sha1,
            &mut client_mech_sha256,
            challenge,
        )
    }

    // Recibe una respuesta del servidor y los puertos de los nodos
    // y actúa según la respuesta
    // Si la respuesta es un error, devuelve ese error si es conocido
    // Si la respuesta es un READY, devuelve Ok(())
    // Si la respuesta es un AUTHENTICATE, inicia el proceso de autenticación
    // Si la respuesta es otro opcode, devuelve Ok(())
    fn handle_response(&self, response: &Frame) -> Result<(), NPError> {
        match response.get_opcode() {
            ERROR => match response.get_body() {
                Body::Error { err_code, err_type } => {
                    if let Some(err) = get_error_with_code(*err_code, err_type) {
                        Err(err)
                    } else {
                        Err(NPError::ServerError("Unknown error".to_string()))
                    }
                }
                _ => Err(NPError::ServerError("Unknown error".to_string())),
            },
            READY => Ok(()),
            AUTHENTICATE => self.start_auth_exchange(response),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn test_check_response() {
        let mut fields = HashMap::new();
        fields.insert("CQL_VERSION".to_string(), "3.0.0".to_string());
        let mut body = Body::StartUp(fields);
        let frame = Frame::new(
            0x03,
            0,
            0,
            0x01,
            body.to_frame().unwrap().len() as i32,
            body,
        );

        let mut buf: Vec<u8> = Vec::new();
        let _ = frame.write_from(&mut buf);
        let response = Frame::read_from(&mut Cursor::new(buf)).unwrap();
        let mut fields = HashMap::new();
        fields.insert("CQL_VERSION".to_string(), "3.0.0".to_string());
        let mut body = Body::StartUp(fields);
        assert_eq!(
            response,
            Frame::new(
                0x03,
                0,
                0,
                0x01,
                body.to_frame().unwrap().len() as i32,
                body
            )
        );
    }
}
