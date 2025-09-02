use core::str;
use std::collections::HashMap;

use crate::native_protocol::body::Body::BalanceQuery;
use crate::native_protocol::nperror_enum::NPError;
use serde::{Deserialize, Serialize};

use super::utils_native_protocol::*;

#[derive(Clone, PartialEq, Debug, Deserialize, Serialize)]
pub enum Body {
    StartUp(HashMap<String, String>),
    Ready(),
    Error {
        err_code: i32,
        err_type: String,
    },
    Authenticate(String),
    Query {
        query: String,
        consistency: u16,
        flags: u8,
    },
    VoidResult(),
    RowsResult {
        flags: i32,
        size: i32,
        rows: Vec<HashMap<String, String>>,
    },
    SetKeyspaceResult(String),
    None,
    AuthResponse(Vec<u8>),
    AuthChallenge(Vec<u8>),
    AuthSuccess(Vec<u8>),
    NodeQuery {
        query: String,
        consistency: u16,
    },
    BalanceQuery {
        keyspace: String,
        table: String,
        payload: String,
    },
    StartRebalance {
        key: u64,
    },
}

impl Body {
    /// Parsea el cuerpo de un mensaje del protocolo nativo de Cassandra
    /// y devuelve una instancia del enum Body que correponde a ese cuerpo,
    /// con los elementos del original
    /// Si el opcode es desconocido, devuelve un error
    pub fn parse_body(opcd: i8, b: Vec<u8>) -> Result<Body, NPError> {
        match opcd {
            ERROR => Body::parse_body_err(b),
            STARTUP => Body::parse_startup_body(b),
            READY => Ok(Body::Ready()),
            AUTHENTICATE => Body::parse_authenticate_body(b),
            QUERY => Body::parse_query_body(b),
            RESULT => Body::parse_result_body(b),
            AUTH_RESPONSE => Body::parse_auth_rsp_body(b),
            AUTH_CHALLENGE => Body::parse_auth_chall_body(b),
            AUTH_SUCCESS => Body::parse_auth_succ_body(b),
            NODEQUERY => Body::parse_node_query(b),
            STARTREBALANCE => Body::parse_start_rebalance(b),
            BALANCEQUERY => Body::parse_balance_query(b),
            _ => Err(NPError::ProtocolError(format!("Unknown opcode: {}", opcd))),
        }
    }

    fn parse_balance_query(b: Vec<u8>) -> Result<Body, NPError> {
        let body: Body =
            serde_json::from_slice(&b).map_err(|_| NPError::Invalid("".to_string()))?;

        if let Body::BalanceQuery {
            keyspace,
            table,
            payload,
        } = body
        {
            Ok(BalanceQuery {
                keyspace,
                table,
                payload,
            })
        } else {
            Err(NPError::Invalid("".to_string()))
        }
    }

    fn parse_start_rebalance(b: Vec<u8>) -> Result<Body, NPError> {
        let key = u64::from_be_bytes(
            b.try_into()
                .map_err(|_| NPError::Invalid("cannot convert u64".to_string()))?,
        );
        Ok(Body::StartRebalance { key })
    }

    fn parse_node_query(b: Vec<u8>) -> Result<Body, NPError> {
        let mut body_iter = b.into_iter();
        let query_len = get_int_from_unparsed(&mut body_iter)?;
        let mut query_buffer = Vec::new();
        for _ in 0..query_len {
            query_buffer.push(body_iter.next().unwrap_or(0));
        }
        let consistency =
            u16::from_be_bytes([body_iter.next().unwrap_or(0), body_iter.next().unwrap_or(0)]);

        if let Ok(query) = String::from_utf8(query_buffer) {
            return Ok(Body::NodeQuery { query, consistency });
        }
        Err(NPError::ProtocolError("Invalid body".to_string()))
    }

    fn parse_body_err(b: Vec<u8>) -> Result<Body, NPError> {
        let mut body_iter = b.into_iter();
        let err_code = get_int_from_unparsed(&mut body_iter)?;
        let err_type = String::from_utf8(body_iter.collect::<Vec<u8>>())?;
        Ok(Body::Error { err_code, err_type })
    }

    fn parse_startup_body(b: Vec<u8>) -> Result<Body, NPError> {
        let mut body_iter = b.into_iter();
        let pairs =
            u16::from_be_bytes([body_iter.next().unwrap_or(0), body_iter.next().unwrap_or(0)]);
        let mut current_key = String::new();
        let mut current_value = String::new();
        let mut dicc: HashMap<String, String> = HashMap::new();
        for i in 0..pairs * 2 {
            let next_str_len =
                u16::from_be_bytes([body_iter.next().unwrap_or(0), body_iter.next().unwrap_or(0)]);
            let mut body_buff: Vec<u8> = Vec::new();
            for _ in 0..next_str_len {
                body_buff.push(body_iter.next().unwrap_or(0));
            }
            if i % 2 == 0 {
                let str_key = String::from_utf8(body_buff)?;
                current_key.push_str(str_key.as_str());
            } else {
                let str_value = String::from_utf8(body_buff)?;
                current_value.push_str(str_value.as_str());

                dicc.insert(current_key, current_value);
                current_key = String::new();
                current_value = String::new();
            }
        }
        Ok(Body::StartUp(dicc))
    }

    fn parse_authenticate_body(b: Vec<u8>) -> Result<Body, NPError> {
        let mut body_iter = b.into_iter();
        let iauth_len =
            u16::from_be_bytes([body_iter.next().unwrap_or(0), body_iter.next().unwrap_or(0)]);
        let mut iauthenticator_bytes: Vec<u8> = Vec::new();
        for _ in 0..iauth_len {
            iauthenticator_bytes.push(body_iter.next().unwrap_or(0));
        }
        let mut iauthenticator = String::new();
        if let Ok(s) = String::from_utf8(iauthenticator_bytes) {
            iauthenticator = s;
        }
        Ok(Body::Authenticate(iauthenticator))
    }

    fn parse_query_body(b: Vec<u8>) -> Result<Body, NPError> {
        let mut body_iter = b.into_iter();
        let query_len = get_int_from_unparsed(&mut body_iter)?;
        let mut query_buffer = Vec::new();
        for _ in 0..query_len {
            query_buffer.push(body_iter.next().unwrap_or(0));
        }
        let consistency =
            u16::from_be_bytes([body_iter.next().unwrap_or(0), body_iter.next().unwrap_or(0)]);
        //ver si hay que tener soporte de flags
        if let Ok(query) = String::from_utf8(query_buffer) {
            return Ok(Body::Query {
                query,
                consistency,
                flags: 0,
            });
        }
        Err(NPError::ProtocolError("Invalid body".to_string()))
    }

    fn parse_result_body(b: Vec<u8>) -> Result<Body, NPError> {
        let mut body_iter = b.into_iter();
        let kind = get_int_from_unparsed(&mut body_iter)?;

        match kind {
            0x0001 => Ok(Body::VoidResult()),
            0x0002 => Body::parse_rows_result(body_iter),
            0x0003 => Body::parse_setks_result(body_iter),
            _ => Err(NPError::ProtocolError(format!(
                "Unknown result kind: {}",
                kind
            ))),
        }
    }

    fn parse_setks_result(mut body_iter: std::vec::IntoIter<u8>) -> Result<Body, NPError> {
        let keyspace_len =
            u16::from_be_bytes([body_iter.next().unwrap_or(0), body_iter.next().unwrap_or(0)]);
        let mut keyspace_buffer = Vec::new();
        for _ in 0..keyspace_len {
            keyspace_buffer.push(body_iter.next().unwrap_or(0));
        }
        let mut keyspace = String::new();
        if let Ok(ks) = String::from_utf8(keyspace_buffer) {
            keyspace = ks;
        }
        Ok(Body::SetKeyspaceResult(keyspace))
    }

    fn parse_rows_result(mut body_iter: std::vec::IntoIter<u8>) -> Result<Body, NPError> {
        let flags = get_int_from_unparsed(&mut body_iter)?;

        let size = get_int_from_unparsed(&mut body_iter)?;

        let rows: Vec<HashMap<String, String>> =
            serde_json::from_slice(&body_iter.collect::<Vec<u8>>())
                .map_err(|e| NPError::ProtocolError(e.to_string()))?;

        Ok(Body::RowsResult { flags, size, rows })
    }

    fn parse_auth_rsp_body(b: Vec<u8>) -> Result<Body, NPError> {
        let mut body_iter = b.into_iter();
        let response_len = get_int_from_unparsed(&mut body_iter)?;
        let mut data_buf: Vec<u8> = Vec::new();
        for _ in 0..response_len {
            data_buf.push(body_iter.next().unwrap_or(0));
        }
        Ok(Body::AuthResponse(data_buf))
    }

    fn parse_auth_chall_body(b: Vec<u8>) -> Result<Body, NPError> {
        let mut body_iter = b.into_iter();
        let response_len = get_int_from_unparsed(&mut body_iter)?;
        let mut data_buf: Vec<u8> = Vec::new();
        for _ in 0..response_len {
            data_buf.push(body_iter.next().unwrap_or(0));
        }
        Ok(Body::AuthChallenge(data_buf))
    }

    fn parse_auth_succ_body(b: Vec<u8>) -> Result<Body, NPError> {
        let mut body_iter = b.into_iter();
        let response_len = get_int_from_unparsed(&mut body_iter)?;
        let mut data_buf: Vec<u8> = Vec::new();
        for _ in 0..response_len {
            data_buf.push(body_iter.next().unwrap_or(0));
        }
        Ok(Body::AuthSuccess(data_buf))
    }

    /// Recibe una instancia de Body y devuelve un vector de bytes
    /// que contiene los elementos de la instancia, en el formato del protocolo nativo de Cassandra
    pub fn to_frame(&mut self) -> Result<Vec<u8>, NPError> {
        match self {
            Body::StartUp(fields) => Body::build_startup_body(fields),
            Body::Authenticate(iauth) => Body::build_authenticate_body(iauth),
            Body::Query {
                query, consistency, ..
            } => Body::build_query_body(query, consistency),
            Body::AuthResponse(response) => Body::build_authrsp_body(response),
            Body::AuthChallenge(response) => Body::build_authrsp_body(response),
            Body::AuthSuccess(response) => Body::build_authrsp_body(response),
            Body::Error { err_code, err_type } => Body::build_err_body(err_code, err_type),
            Body::Ready() => Ok(vec![]),
            Body::VoidResult() => Body::builder_void_result(),
            Body::RowsResult { flags, size, rows } => Body::builder_rowres_body(flags, size, rows),
            Body::NodeQuery { query, consistency } => Body::builder_node_query(query, consistency),
            Body::SetKeyspaceResult(set_ks) => Body::builder_setks_result(set_ks),
            Body::StartRebalance { key } => Body::builder_start_rebalnce(*key),
            Body::BalanceQuery { .. } => Body::builder_balance_query(self),
            _ => Err(NPError::ProtocolError("Invalid body".to_string())),
        }
    }

    fn builder_balance_query(body: &mut Body) -> Result<Vec<u8>, NPError> {
        let vec = serde_json::to_vec(&body).map_err(|_| NPError::Invalid("".to_string()))?;
        Ok(vec)
    }

    fn builder_start_rebalnce(key: u64) -> Result<Vec<u8>, NPError> {
        Ok(key.to_be_bytes().to_vec())
    }

    pub fn add_row(&mut self, row: HashMap<String, String>) {
        if let Body::RowsResult { rows, .. } = self {
            rows.push(row);
        }
    }

    pub fn remove_column(&mut self, column: &str) -> Body {
        match self {
            Body::RowsResult { rows, size, flags } => {
                let mut result_rows = Vec::new();
                for row in rows {
                    row.remove(column);
                    result_rows.push(row.clone());
                }
                Body::RowsResult {
                    rows: result_rows,
                    size: *size,
                    flags: *flags,
                }
            }
            _ => self.clone(),
        }
    }

    /// Encuentra la posicion de la fila, la quita y la reemplaza por la fila nueva
    pub fn change_row(&mut self, row: HashMap<String, String>, row_key: &String) {
        if let Body::RowsResult { rows, .. } = self {
            let mut counter = 0;
            while !rows[counter].contains_key(row_key) {
                counter += 1;
            }

            // Quita la fila con llave 'row_key'. De no encontrar la misma fila simplemente agrega al final
            rows.push(row);
            if counter < rows.len() {
                rows.swap_remove(counter);
            }
        }
    }

    pub fn get_rows(&self) -> Vec<HashMap<String, String>> {
        match self {
            Body::RowsResult { rows, .. } => rows.clone(),
            _ => Vec::new(),
        }
    }

    /// Devuelve la fila en caso de contenerla
    pub fn get_row(&self, row_key: &String) -> Option<HashMap<String, String>> {
        match self {
            Body::RowsResult { rows, .. } => {
                for row in rows {
                    if row.get(row_key).is_some() {
                        return Some(row.clone());
                    }
                }
                None
            }
            _ => None,
        }
    }

    fn builder_void_result() -> Result<Vec<u8>, NPError> {
        let mut body = Vec::new();

        let code: i32 = 0x0001;

        body.extend(code.to_be_bytes());

        Ok(body)
    }

    fn builder_node_query(query: &mut String, consistency: &u16) -> Result<Vec<u8>, NPError> {
        let mut body = Vec::new();
        let query_len = query.len() as i32;
        body.extend(query_len.to_be_bytes());
        body.extend(query.as_bytes());
        body.extend(consistency.to_be_bytes());
        body.push(0);

        Ok(body)
    }

    fn builder_setks_result(set_ks: &mut String) -> Result<Vec<u8>, NPError> {
        let mut body = Vec::new();

        let kind: i32 = 0x0003;

        body.extend(kind.to_be_bytes());
        body.extend((set_ks.len() as u16).to_be_bytes());
        body.extend(set_ks.as_bytes());

        Ok(body)
    }

    fn builder_rowres_body(
        flags: &mut i32,
        n_row: &mut i32,
        data: &mut Vec<HashMap<String, String>>,
    ) -> Result<Vec<u8>, NPError> {
        let mut body = Vec::new();
        let kind: i32 = 0x0002;

        body.extend(kind.to_be_bytes());
        body.extend(flags.to_be_bytes());
        body.extend(n_row.to_be_bytes());
        body.extend(serde_json::to_vec(&data).map_err(|e| NPError::ProtocolError(e.to_string()))?);
        Ok(body)
    }

    fn build_err_body(code_err: &mut i32, str_err: &mut String) -> Result<Vec<u8>, NPError> {
        let mut body = Vec::new();

        body.extend(code_err.to_be_bytes());
        body.extend(str_err.as_bytes());

        Ok(body)
    }

    fn build_startup_body(fields: &HashMap<String, String>) -> Result<Vec<u8>, NPError> {
        if let Some(version) = fields.get("CQL_VERSION") {
            if version != "3.0.0" {
                return Err(NPError::ProtocolError(String::from(
                    "Unsupported CQL version",
                )));
            }
            let mut body: Vec<u8> = Vec::new();
            body.extend((0x01_u16).to_be_bytes());
            body.extend(("CQL_VERSION".len() as u16).to_be_bytes());
            body.extend("CQL_VERSION".as_bytes());
            body.extend((version.len() as u16).to_be_bytes());
            body.extend(version.as_bytes());
            return Ok(body);
        }
        Err(NPError::ProtocolError(String::from(
            "CQL version not found",
        )))
    }

    fn build_authenticate_body(iauthenticator: &String) -> Result<Vec<u8>, NPError> {
        let mut body: Vec<u8> = Vec::new();
        body.extend((iauthenticator.len() as u16).to_be_bytes());
        body.extend(iauthenticator.as_bytes());
        Ok(body)
    }

    fn build_query_body(query: &String, consistency: &u16) -> Result<Vec<u8>, NPError> {
        let mut body = Vec::new();
        let query_len = query.len() as i32;
        body.extend(query_len.to_be_bytes());
        body.extend(query.as_bytes());
        body.extend(consistency.to_be_bytes());
        body.push(0);
        Ok(body)
    }

    fn build_authrsp_body(response: &[u8]) -> Result<Vec<u8>, NPError> {
        let mut body = Vec::new();
        let response_len = response.len() as i32;
        body.extend(response_len.to_be_bytes());
        body.extend(response);
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_startup_body() {
        let mut body: Vec<u8> = Vec::new();
        let pairs: [u8; 2] = [0x0, 0x1];
        let key = "CQL_VERSION";
        let key_len: [u8; 2] = (key.len() as u16).to_be_bytes();
        let value = "3.0.0";
        let value_len: [u8; 2] = (value.len() as u16).to_be_bytes();
        body.extend(pairs);
        body.extend(key_len);
        body.extend(key.as_bytes());
        body.extend(value_len);
        body.extend(value.as_bytes());
        let mut expected_hashmap = HashMap::new();
        expected_hashmap.insert(key.to_string(), value.to_string());
        assert_eq!(
            Body::parse_startup_body(body).unwrap(),
            Body::StartUp(expected_hashmap)
        );
    }

    #[test]
    fn test_build_startup_body() {
        let version = "3.0.0";
        let mut body: Vec<u8> = Vec::new();
        body.extend((0x01 as u16).to_be_bytes());
        body.extend(("CQL_VERSION".len() as u16).to_be_bytes());
        body.extend("CQL_VERSION".as_bytes());
        body.extend((version.len() as u16).to_be_bytes());
        body.extend(version.as_bytes());
        let mut fields: HashMap<String, String> = HashMap::new();
        fields.insert("CQL_VERSION".to_string(), "3.0.0".to_string());
        assert_eq!(Body::build_startup_body(&fields), Ok(body));
    }

    #[test]
    fn test_parse_query_body() {
        let mut body: Vec<u8> = Vec::new();
        let query = "SELECT * FROM table";
        let query_len = query.len() as i32;
        let consistency: u16 = 3;
        body.extend(query_len.to_be_bytes());
        body.extend(query.as_bytes());
        body.extend(consistency.to_be_bytes());
        assert_eq!(
            Body::parse_query_body(body),
            Ok(Body::Query {
                query: query.to_string(),
                consistency: consistency,
                flags: 0
            })
        );
    }

    #[test]
    fn test_parse_rows_result() {
        let mut body: Vec<u8> = Vec::new();
        let kind: i32 = 0x0002;
        let flags: i32 = 0x0004;
        let rows_count: i32 = 2;

        let mut info = Vec::<HashMap<String, String>>::new();

        let mut row1 = HashMap::<String, String>::new();
        row1.insert("Destino".to_string(), "Buenos Aires / Rosario".to_string());
        row1.insert("Salida".to_string(), "14:00 hs".to_string());
        row1.insert("Llegada".to_string(), "18:00 hs".to_string());
        info.push(row1);

        let mut row2 = HashMap::<String, String>::new();

        row2.insert("Destino".to_string(), "Buenos Aires / Rosario".to_string());
        row2.insert("Salida".to_string(), "14:00 hs".to_string());
        row2.insert("Llegada".to_string(), "18:00 hs".to_string());
        info.push(row2);

        body.extend(kind.to_be_bytes());
        body.extend(flags.to_be_bytes());
        body.extend(rows_count.to_be_bytes());
        body.extend(serde_json::to_vec(&info).unwrap());

        let result = Body::parse_result_body(body).unwrap();

        assert_eq!(
            result,
            Body::RowsResult {
                flags: flags,
                size: rows_count,
                rows: info
            }
        )
    }

    #[test]
    fn test_parse_err_body() {
        let mut body: Vec<u8> = Vec::new();
        let err_type = "Syntax_error: The submitted query has a syntax error".to_string();
        let code_err: i32 = SYNTAXERROR;
        body.extend(code_err.to_be_bytes());
        body.extend(err_type.as_bytes());

        assert_eq!(
            Body::parse_body_err(body),
            Ok(Body::Error {
                err_code: code_err,
                err_type
            })
        );
    }
}
