use core::str;
use std::net::TcpStream;
use std::sync::Arc;

use super::utils_native_protocol::{
    AUTHENTICATE, AUTH_CHALLENGE, AUTH_SUCCESS, ERROR, INVALIDERROR, READY, RESULT, SYNTAXERROR,
};
use crate::config::config_struct::Config;
use crate::cql::query::{cql_handler, Query};
use crate::keyspace::Keyspace;
use crate::native_protocol::{body::Body, frame_struct::Frame, nperror_enum::NPError};
use std::io::Write;

use crate::nodos::locks::Locks;

use crate::auth_validators::validator::MyValidator;
use sasl::common::scram::{Sha1, Sha256};
use sasl::common::ChannelBinding;
use sasl::server::mechanisms::Plain as ServerPlain;
use sasl::server::mechanisms::Scram as ServerScram;
use sasl::server::{Mechanism, Response};

fn send_authenticate(mech_name: String, request: Frame, stream: &mut dyn Write) {
    let mut body = Body::Authenticate(mech_name);
    match body.to_frame() {
        Ok(unparsed_body) => {
            let response = Frame::new(
                request.get_version(),
                request.get_flags(),
                request.get_stream(),
                AUTHENTICATE,
                unparsed_body.len() as i32,
                body,
            );

            match response.write_from(stream) {
                Ok(_) => (),
                Err(e) => {
                    response_error(stream, &request, e);
                }
            };
        }
        Err(e) => response_error(stream, &request, e),
    }
}

fn send_ready(request: Frame, stream: &mut dyn Write) {
    let mut body = Body::Ready();
    match body.to_frame() {
        Ok(unparsed_body) => {
            let response = Frame::new(
                request.get_version(),
                request.get_flags(),
                request.get_stream(),
                READY,
                unparsed_body.len() as i32,
                body,
            );
            match response.write_from(stream) {
                Ok(_) => (),
                Err(e) => {
                    response_error(stream, &request, e);
                }
            };
        }
        Err(e) => {
            response_error(stream, &request, e);
        }
    };
}

pub fn response_startup(request: Frame, stream: &mut dyn Write) {
    let config = match Config::new() {
        Ok(c) => c,
        Err(e) => return response_error(stream, &request, e),
    };
    if config.get_with_auth() {
        send_authenticate(config.get_mech_name().clone(), request, stream);
    } else {
        send_ready(request, stream);
    }
}

pub fn response_create_table(request: Frame, stream: &mut dyn Write, ks: &mut Option<Keyspace>) {
    match request.get_body() {
        Body::Query { query, .. } | Body::NodeQuery { query, .. } => {
            resp_table(query, &request, ks, stream);
        }
        _ => response_error(
            stream,
            &request,
            NPError::ProtocolError("Invalid body".to_string()),
        ),
    }
}

pub fn response_set_keyspace(request: Frame, stream: &mut dyn Write, ks_name: &str) {
    let mut body = Body::SetKeyspaceResult(ks_name.to_string());
    let unparsed_body = body.to_frame();
    match unparsed_body {
        Ok(b) => {
            let response = Frame::new(
                request.get_version(),
                request.get_flags(),
                request.get_stream(),
                RESULT,
                b.len() as i32,
                body,
            );
            match response.write_from(stream) {
                Ok(_) => (),
                Err(_) => {
                    response_error(
                        stream,
                        &request,
                        NPError::ConfigError("the message cannot be encrypted".to_string()),
                    );
                }
            };
        }
        Err(e) => response_error(stream, &request, e),
    };
}

pub fn response_error(stream: &mut dyn Write, request: &Frame, err: NPError) {
    let mut body = Body::Error {
        err_code: err.get_error_code(),
        err_type: err.to_string(),
    };
    if let Ok(err_body) = body.to_frame() {
        let response = Frame::new(
            request.get_version(),
            request.get_flags(),
            request.get_stream(),
            ERROR,
            err_body.len() as i32,
            body,
        );
        match response.write_from(stream) {
            Ok(_) => (),
            Err(_) => {
                response_error(
                    stream,
                    request,
                    NPError::ConfigError("the message cannot be encrypted".to_string()),
                );
            }
        };
    }
}

fn send_void_result(request: &Frame, stream: &mut dyn Write, mut b: Body) {
    let unparsed_body = b.to_frame();
    match unparsed_body {
        Ok(b_vec) => {
            let response = Frame::new(
                request.get_version(),
                request.get_flags(),
                request.get_stream(),
                RESULT,
                b_vec.len() as i32,
                b,
            );
            match response.write_from(stream) {
                Ok(_) => (),
                Err(_) => {
                    response_error(
                        stream,
                        request,
                        NPError::ConfigError("the message cannot be encrypted".to_string()),
                    );
                }
            };
        }
        Err(e) => response_error(stream, request, e),
    };
}

fn send_error(request: &Frame, stream: &mut dyn Write, mut b: Body) {
    let unparsed_body = b.to_frame();
    match unparsed_body {
        Ok(b_vec) => {
            let response = Frame::new(
                request.get_version(),
                request.get_flags(),
                request.get_stream(),
                ERROR,
                b_vec.len() as i32,
                b,
            );
            match response.write_from(stream) {
                Ok(_) => (),
                Err(_) => {
                    response_error(
                        stream,
                        request,
                        NPError::ConfigError("the message cannot be encrypted".to_string()),
                    );
                }
            };
        }
        Err(e) => response_error(stream, request, e),
    };
}

pub fn resp_table(query: &str, request: &Frame, ks: &mut Option<Keyspace>, stream: &mut dyn Write) {
    let body = match cql_handler(query) {
        Ok(Query::CREATETABLE(t)) => {
            if let Some(keyspace) = ks {
                keyspace.create_table(t)
            } else {
                Ok(Body::Error {
                    err_code: INVALIDERROR,
                    err_type: "Keyspace not set".to_string(),
                })
            }
        }
        Err(e) => Ok(Body::Error {
            err_code: SYNTAXERROR,
            err_type: e.to_string(),
        }),
        _ => Ok(Body::VoidResult()),
    };
    match body {
        Ok(b) => match b {
            Body::VoidResult() => {
                send_void_result(request, stream, b);
            }
            _ => {
                send_error(request, stream, b);
            }
        },
        Err(e) => response_error(stream, request, e.into()),
    }
}

fn execute_and_respond(
    request: &Frame,
    query: &str,
    consistency: &u16,
    ks: &Option<Keyspace>,
    stream: &mut dyn Write,
    locks: Arc<Locks>,
) {
    let mut node_q = false;
    if let Body::NodeQuery { .. } = request.get_body() {
        node_q = true;
    }
    if let Some(ks) = ks.as_ref() {
        if let Ok(mut rta) = ks.exec(query.to_string(), *consistency, request, node_q, locks) {
            let unparsed_body = rta.to_frame();
            if let Ok(b) = unparsed_body {
                let response = Frame::new(
                    request.get_version(),
                    request.get_flags(),
                    request.get_stream(),
                    RESULT,
                    b.len() as i32,
                    rta,
                );
                match response.write_from(stream) {
                    Ok(_) => (),
                    Err(_) => {
                        response_error(
                            stream,
                            request,
                            NPError::ConfigError("the message cannot be encrypted".to_string()),
                        );
                    }
                };
            }
        }
    } else {
        response_error(
            stream,
            request,
            NPError::Invalid("Keyspace not set".to_string()),
        );
    }
}

pub fn response_query(
    request: Frame,
    stream: &mut dyn Write,
    ks: Arc<Option<Keyspace>>,
    locks: Arc<Locks>,
) {
    match request.get_body() {
        Body::Query {
            query, consistency, ..
        }
        | Body::NodeQuery { query, consistency } => {
            execute_and_respond(&request, query, consistency, &ks, stream, locks);
        }
        _ => response_error(
            stream,
            &request,
            NPError::ProtocolError("Invalid body".to_string()),
        ),
    }
}

fn new_challenge(
    selected_mech: &str,
    server_mech_sha256: &mut ServerScram<Sha256, MyValidator>,
    server_mech_sha1: &mut ServerScram<Sha1, MyValidator>,
    server_mech_plain: &mut ServerPlain<MyValidator>,
    client_response: &[u8],
    stream: &mut dyn Write,
    request: &Frame,
) -> Option<Response> {
    let challenge = match selected_mech {
        "SCRAM-SHA-256" => match server_mech_sha256.respond(client_response) {
            Ok(rta) => rta,
            Err(e) => {
                response_error(stream, request, NPError::ProtocolError(e.to_string()));
                return None;
            }
        },
        "SCRAM-SHA-1" => match server_mech_sha1.respond(client_response) {
            Ok(rta) => rta,
            Err(e) => {
                response_error(stream, request, NPError::SASLError(e.to_string()));
                return None;
            }
        },
        "PLAIN" => match server_mech_plain.respond(client_response) {
            Ok(rta) => rta,
            Err(e) => {
                response_error(stream, request, NPError::SASLError(e.to_string()));
                return None;
            }
        },
        _ => {
            response_error(
                stream,
                request,
                NPError::SASLError("Unknown mechanism".to_string()),
            );
            return None;
        }
    };
    Some(challenge)
}

fn get_first_response(
    request: &Frame,
    stream: &mut dyn Write,
    selected_mech: &str,
    server_mech_sha256: &mut ServerScram<Sha256, MyValidator>,
    server_mech_sha1: &mut ServerScram<Sha1, MyValidator>,
    server_mech_plain: &mut ServerPlain<MyValidator>,
) -> Option<Response> {
    let client_response = match request.get_body() {
        Body::AuthResponse(resp) => resp,
        _ => {
            response_error(
                stream,
                request,
                NPError::ProtocolError("Invalid body".to_string()),
            );
            return None;
        }
    };
    new_challenge(
        selected_mech,
        server_mech_sha256,
        server_mech_sha1,
        server_mech_plain,
        client_response,
        stream,
        request,
    )
}

fn send_challenge(challenge: Response, request: &Frame, stream: &mut dyn Write) -> bool {
    match challenge {
        Response::Proceed(ref data) => match Body::AuthChallenge(data.to_owned()).to_frame() {
            Ok(b) => {
                let response = Frame::new(
                    request.get_version(),
                    request.get_flags(),
                    request.get_stream(),
                    AUTH_CHALLENGE,
                    b.len() as i32,
                    Body::AuthChallenge(data.to_owned()),
                );
                match response.write_from(stream) {
                    Ok(_) => (),
                    Err(_) => {
                        response_error(
                            stream,
                            request,
                            NPError::ConfigError("the message cannot be encrypted".to_string()),
                        );
                        return false;
                    }
                };
                true
            }
            Err(e) => {
                response_error(stream, request, e);
                false
            }
        },
        Response::Success(_, fin) => {
            match Body::AuthSuccess(fin.to_owned()).to_frame() {
                Ok(b) => {
                    let response = Frame::new(
                        request.get_version(),
                        request.get_flags(),
                        request.get_stream(),
                        AUTH_SUCCESS,
                        b.len() as i32,
                        Body::AuthSuccess(fin.to_owned()),
                    );

                    match response.write_from(stream) {
                        Ok(_) => (),
                        Err(_) => {
                            response_error(
                                stream,
                                request,
                                NPError::ConfigError("the message cannot be encrypted".to_string()),
                            );
                            return false;
                        }
                    };
                }
                Err(e) => response_error(stream, request, e),
            }
            false
        }
    }
}

pub fn response_auth(request: Frame, stream: &mut TcpStream) {
    let config = match Config::new() {
        Ok(c) => c,
        Err(e) => return response_error(stream, &request, e),
    };

    let mech_name = config.get_mech_name();
    let mut server_mech_sha1 =
        ServerScram::<Sha1, _>::new(MyValidator, ChannelBinding::Unsupported);
    let mut server_mech_sha256 =
        ServerScram::<Sha256, _>::new(MyValidator, ChannelBinding::Unsupported);
    let mut server_mech_plain = ServerPlain::new(MyValidator);
    let mut challenge = match get_first_response(
        &request,
        stream,
        mech_name.as_str(),
        &mut server_mech_sha256,
        &mut server_mech_sha1,
        &mut server_mech_plain,
    ) {
        Some(rta) => rta,
        None => return,
    };
    while send_challenge(challenge, &request, stream) {
        let resp = match Frame::read_from(stream) {
            Ok(r) => r,
            Err(e) => {
                return response_error(stream, &request, NPError::ProtocolError(e.to_string()))
            }
        };
        let resp_body = resp.get_body();
        let resp_data = match resp_body {
            Body::AuthResponse(data) => data,
            _ => {
                return response_error(
                    stream,
                    &request,
                    NPError::ProtocolError("Invalid body".to_string()),
                )
            }
        };
        challenge = match new_challenge(
            mech_name.as_str(),
            &mut server_mech_sha256,
            &mut server_mech_sha1,
            &mut server_mech_plain,
            resp_data,
            stream,
            &request,
        ) {
            Some(rta) => rta,
            None => return,
        };
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::collections::HashMap;
    use std::io::Cursor;
    #[test]
    fn test_response_startup() {
        let version: u8 = 0x83;
        let flags: u8 = 0x01;
        let strm: u16 = 0x00;
        let opcode: i8 = 0x01;

        let query = Frame::new(
            version,
            flags,
            strm,
            opcode,
            0,
            Body::StartUp(HashMap::new()),
        );

        let mut buff: Vec<u8> = Vec::new();

        let _ = response_startup(query, &mut buff);

        let rta = Frame::read_from(&mut Cursor::new(buff)).unwrap();

        let config = Config::new().unwrap();
        if config.get_with_auth() {
            assert_eq!(
                rta,
                Frame::new(
                    version,
                    flags,
                    strm,
                    AUTHENTICATE,
                    15,
                    Body::Authenticate("SCRAM-SHA-256".to_string())
                )
            );
        } else {
            assert_eq!(
                rta,
                Frame::new(version, flags, strm, READY, 0, Body::Ready())
            );
        }
    }

    #[test]
    fn test_response_error() {
        let version: u8 = 0x83;
        let flags: u8 = 0x01;
        let strm: u16 = 0x00;
        let opcode: i8 = 0x00;

        let query = Frame::new(
            version,
            flags,
            strm,
            opcode,
            0,
            Body::StartUp(HashMap::new()),
        );

        let mut buff: Vec<u8> = Vec::new();

        let _ = response_error(&mut buff, &query, NPError::SyntaxError(String::new()));

        let rta = Frame::read_from(&mut Cursor::new(buff)).unwrap();

        let err = NPError::SyntaxError(String::new());
        assert_eq!(
            rta,
            Frame::new(
                version,
                flags,
                strm,
                ERROR,
                18,
                Body::Error {
                    err_code: err.get_error_code(),
                    err_type: err.to_string()
                }
            )
        );
    }
}
