use std::collections::HashMap;
use std::io::{BufRead, BufReader};

use sasl::client::MechanismError as ClientMechanismError;
use sasl::common::scram::ScramProvider;
use sasl::common::{Identity, Password};
use sasl::server::{MechanismError as ServerMechanismError, ProviderError, ValidatorError};
use sasl::server::{Provider, Validator};
use sasl::{impl_validator_using_provider, secret};

const SALT: [u8; 8] = [35, 71, 92, 105, 212, 219, 114, 93];
const ITERATIONS: u32 = 4096;

pub struct MyValidator;

fn get_credentials() -> Result<HashMap<String, String>, ValidatorError> {
    let mut credentials = HashMap::<String, String>::new();

    let file = std::fs::OpenOptions::new()
        .read(true)
        .open("src/auth_validators/credenciales")
        .map_err(|_| ValidatorError::AuthenticationFailed)?;
    let reader = BufReader::new(file);

    for line in reader.lines() {
        let line_err = line.map_err(|_| ValidatorError::AuthenticationFailed)?;
        let line_vec = line_err.split_whitespace().collect::<Vec<&str>>();

        if let (Some(user), Some(psw)) = (line_vec.first(), line_vec.get(1)) {
            credentials.insert(user.to_string(), psw.to_string());
        }
    }

    Ok(credentials)
}

impl Validator<secret::Plain> for MyValidator {
    fn validate(&self, identity: &Identity, value: &secret::Plain) -> Result<(), ValidatorError> {
        let creds = get_credentials()?;
        let secret::Plain(password) = value;
        if let Identity::Username(user) = identity {
            match creds.get(user) {
                Some(psw) => {
                    if psw == password {
                        Ok(())
                    } else {
                        Err(ValidatorError::AuthenticationFailed)
                    }
                }
                None => Err(ValidatorError::AuthenticationFailed),
            }
        } else {
            Err(ValidatorError::AuthenticationFailed)
        }
    }
}

impl Provider<secret::Pbkdf2Sha1> for MyValidator {
    fn provide(&self, identity: &Identity) -> Result<secret::Pbkdf2Sha1, ProviderError> {
        let creds = get_credentials().map_err(|_| ProviderError::AuthenticationFailed)?;
        if let Identity::Username(user) = identity {
            match creds.get(user) {
                Some(psw) => {
                    let digest = sasl::common::scram::Sha1::derive(
                        &Password::Plain(psw.to_string()),
                        &SALT[..],
                        ITERATIONS,
                    )?;
                    Ok(secret::Pbkdf2Sha1 {
                        salt: SALT.to_vec(),
                        iterations: ITERATIONS,
                        digest,
                    })
                }
                None => Err(ProviderError::AuthenticationFailed),
            }
        } else {
            Err(ProviderError::AuthenticationFailed)
        }
    }
}

impl_validator_using_provider!(MyValidator, secret::Pbkdf2Sha1);

impl Provider<secret::Pbkdf2Sha256> for MyValidator {
    fn provide(&self, identity: &Identity) -> Result<secret::Pbkdf2Sha256, ProviderError> {
        let creds = get_credentials().map_err(|_| ProviderError::AuthenticationFailed)?;
        if let Identity::Username(user) = identity {
            match creds.get(user) {
                Some(psw) => {
                    let digest = sasl::common::scram::Sha256::derive(
                        &Password::Plain(psw.to_string()),
                        &SALT[..],
                        ITERATIONS,
                    )?;
                    Ok(secret::Pbkdf2Sha256 {
                        salt: SALT.to_vec(),
                        iterations: ITERATIONS,
                        digest,
                    })
                }
                None => Err(ProviderError::AuthenticationFailed),
            }
        } else {
            Err(ProviderError::AuthenticationFailed)
        }
    }
}

impl_validator_using_provider!(MyValidator, secret::Pbkdf2Sha256);

#[derive(Debug, PartialEq)]
enum MechanismError {
    Client(ClientMechanismError),
    Server(ServerMechanismError),
}

impl From<ClientMechanismError> for MechanismError {
    fn from(err: ClientMechanismError) -> MechanismError {
        MechanismError::Client(err)
    }
}

impl From<ServerMechanismError> for MechanismError {
    fn from(err: ServerMechanismError) -> MechanismError {
        MechanismError::Server(err)
    }
}
