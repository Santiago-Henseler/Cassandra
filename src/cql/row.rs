use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::query::TypeError;

#[derive(Deserialize, Debug, Serialize)]
pub struct Row {
    columns: HashMap<String, String>,
}

impl Row {
    pub fn new(columns: HashMap<String, String>) -> Row {
        Row { columns }
    }

    /// Serializado de columna a JSON
    pub fn write(&self) -> String {
        match serde_json::to_string(&self.columns) {
            Ok(x) => x,
            Err(_) => "".to_string(),
        }
    }

    /// Deserializado de JSON a columna
    pub fn read(input: &str) -> Result<HashMap<String, String>, TypeError> {
        let result: Result<HashMap<String, String>, _> = serde_json::from_str(input);
        match result {
            Ok(x) => Ok(x),
            Err(_) => Err(TypeError::Error),
        }
    }
}
