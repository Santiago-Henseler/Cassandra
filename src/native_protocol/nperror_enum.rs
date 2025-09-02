use rsasl::{
    mechname::MechanismNameError,
    prelude::{SASLError, SessionError},
};

use std::{error::Error, fmt::Display, num::ParseIntError, string::FromUtf8Error};

use super::utils_native_protocol::{
    ALREADYEXIST, AUTHENTICATIONERROR, CONFIGERROR, INVALIDERROR, PROTOCOLERROR, READTIMEOUT,
    SERVERERROR, SYNTAXERROR, UNAUTHORIZED, UNPREPARED, WRITETIMEOUT,
};

#[derive(Debug)]
pub enum NPError {
    ServerError(String),
    ProtocolError(String),
    BadCredentials,
    Unavailable(String),
    Overloaded,
    IsBootstrapping,
    TruncateError,
    WriteTimeout(String),
    ReadTimeout(String),
    SyntaxError(String),
    Unauthorized,
    Invalid(String),
    ConfigError(String),
    AlreadyExists(String),
    Unprepared(String),
    ThreadpoolError,
    StreamError,
    SASLMechNameError(rsasl::mechname::MechanismNameError),
    SASLError(String),
    SASLSessionError(rsasl::prelude::SessionError),
}

impl Error for NPError {}

impl Display for NPError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NPError::ServerError(e) => write!(f, "Server error: {e}"),
            NPError::ProtocolError(e) => write!(f, "Protocol error: {e}"),
            NPError::BadCredentials => write!(f, "Bad credentials"),
            NPError::Unavailable(e) => write!(f, "Unavailable: {}", e),
            NPError::Overloaded => write!(f, "Overloaded"),
            NPError::IsBootstrapping => write!(f, "Is bootstrapping"),
            NPError::TruncateError => write!(f, "Truncate error"),
            NPError::WriteTimeout(e) => write!(f, "Write timeout: {}", e),
            NPError::ReadTimeout(e) => write!(f, "Read timeout: {}", e),
            NPError::SyntaxError(e) => write!(f, "Syntax error: {}", e),
            NPError::Unauthorized => write!(f, "Unauthorized"),
            NPError::Invalid(e) => write!(f, "Invalid: {}", e),
            NPError::ConfigError(e) => write!(f, "Config error: {}", e),
            NPError::AlreadyExists(e) => write!(f, "Already exists: {}", e),
            NPError::Unprepared(e) => write!(f, "Unprepared: {}", e),
            NPError::ThreadpoolError => write!(f, "Threadpool error"),
            NPError::StreamError => write!(f, "Stream error"),
            NPError::SASLMechNameError(e) => write!(f, "SASL mech name error: {}", e),
            NPError::SASLError(e) => write!(f, "SASL error: {}", e),
            NPError::SASLSessionError(e) => write!(f, "SASL session error: {}", e),
        }
    }
}

impl PartialEq for NPError {
    fn eq(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (NPError::ServerError(_), NPError::ServerError(_))
                | (NPError::ProtocolError(_), NPError::ProtocolError(_))
                | (NPError::BadCredentials, NPError::BadCredentials)
                | (NPError::Unavailable(_), NPError::Unavailable(_))
                | (NPError::Overloaded, NPError::Overloaded)
                | (NPError::IsBootstrapping, NPError::IsBootstrapping)
                | (NPError::TruncateError, NPError::TruncateError)
                | (NPError::WriteTimeout(_), NPError::WriteTimeout(_))
                | (NPError::ReadTimeout(_), NPError::ReadTimeout(_))
                | (NPError::SyntaxError(_), NPError::SyntaxError(_))
                | (NPError::Unauthorized, NPError::Unauthorized)
                | (NPError::Invalid(_), NPError::Invalid(_))
                | (NPError::ConfigError(_), NPError::ConfigError(_))
                | (NPError::AlreadyExists(_), NPError::AlreadyExists(_))
                | (NPError::Unprepared(_), NPError::Unprepared(_))
                | (NPError::ThreadpoolError, NPError::ThreadpoolError)
                | (NPError::StreamError, NPError::StreamError)
                | (NPError::SASLMechNameError(_), NPError::SASLMechNameError(_))
                | (NPError::SASLError(_), NPError::SASLError(_))
                | (NPError::SASLSessionError(_), NPError::SASLSessionError(_))
        )
    }
}

impl From<crate::cql::query::TypeError> for NPError {
    fn from(e: crate::cql::query::TypeError) -> Self {
        NPError::SyntaxError(e.to_string())
    }
}

impl From<std::io::Error> for NPError {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::UnexpectedEof => NPError::ProtocolError(e.to_string()),
            _ => NPError::ServerError(e.to_string()),
        }
    }
}

impl From<std::str::Utf8Error> for NPError {
    fn from(e: std::str::Utf8Error) -> Self {
        NPError::ProtocolError(e.to_string())
    }
}

impl From<rsasl::prelude::SessionError> for NPError {
    fn from(e: SessionError) -> Self {
        NPError::SASLSessionError(e)
    }
}

impl From<rsasl::mechname::MechanismNameError> for NPError {
    fn from(e: MechanismNameError) -> Self {
        NPError::SASLMechNameError(e)
    }
}

impl From<rsasl::prelude::SASLError> for NPError {
    fn from(e: SASLError) -> Self {
        NPError::SASLError(e.to_string())
    }
}

impl From<std::string::FromUtf8Error> for NPError {
    fn from(e: FromUtf8Error) -> Self {
        NPError::ProtocolError(e.to_string())
    }
}

impl From<ParseIntError> for NPError {
    fn from(e: ParseIntError) -> Self {
        NPError::ConfigError(e.to_string())
    }
}

impl NPError {
    pub fn get_error_code(&self) -> i32 {
        match *self {
            NPError::ServerError(_) => 0x0000,
            NPError::ProtocolError(_) => 0x000A,
            NPError::BadCredentials => 0x0100,
            NPError::Unavailable(_) => 0x1000,
            NPError::Overloaded => 0x1001,
            NPError::IsBootstrapping => 0x1002,
            NPError::TruncateError => 0x1003,
            NPError::WriteTimeout(_) => 0x1100,
            NPError::ReadTimeout(_) => 0x1200,
            NPError::SyntaxError(_) => 0x2000,
            NPError::Unauthorized => 0x2100,
            NPError::Invalid(_) => 0x2200,
            NPError::ConfigError(_) => 0x2300,
            NPError::AlreadyExists(_) => 0x2400,
            NPError::Unprepared(_) => 0x2500,
            _ => 0,
        }
    }

    /// Returns `true` if the nperror is [`SASLError`].
    ///
    /// [`SASLError`]: NPError::SASLError
    #[must_use]
    pub fn is_saslerror(&self) -> bool {
        matches!(self, Self::SASLError(..))
    }

    /*
    pub fn as_saslerror(&self) -> Option<&rsasl::prelude::SASLError> {
        if let Self::SASLError(v) = self {
            Some(&SASLError::NoSharedMechanism)
        } else {
            None
        }
    }*/
}

pub fn get_error_with_code(err_code: i32, message: &str) -> Option<NPError> {
    match err_code {
        SERVERERROR => Some(NPError::ServerError(message.to_string())),
        PROTOCOLERROR => Some(NPError::ProtocolError(message.to_string())),
        AUTHENTICATIONERROR => Some(NPError::BadCredentials),
        0x1000 => Some(NPError::Unavailable(message.to_string())),
        0x1001 => Some(NPError::Overloaded),
        0x1002 => Some(NPError::IsBootstrapping),
        0x1003 => Some(NPError::TruncateError),
        WRITETIMEOUT => Some(NPError::WriteTimeout(message.to_string())),
        READTIMEOUT => Some(NPError::ReadTimeout(message.to_string())),
        SYNTAXERROR => Some(NPError::SyntaxError(message.to_string())),
        UNAUTHORIZED => Some(NPError::Unauthorized),
        INVALIDERROR => Some(NPError::Invalid(message.to_string())),
        CONFIGERROR => Some(NPError::ConfigError(message.to_string())),
        ALREADYEXIST => Some(NPError::AlreadyExists(message.to_string())),
        UNPREPARED => Some(NPError::Unprepared(message.to_string())),
        _ => None,
    }
}
