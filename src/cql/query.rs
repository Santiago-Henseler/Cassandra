use serde::{Deserialize, Serialize};

use super::{
    create_key_space::CreateKeySpace, create_table::CreateTable, delete::Delete, insert::Insert,
    r#use::Use, select::Select, update::Update,
};
use crate::table::PrimaryKey;

#[derive(Debug)]
pub enum TypeError {
    InvalidTable,
    InvalidSyntax,
    InvalidColumn,
    InvalidPrimaryKey,
    Error,
    ErrorReadRepair,
    ErrorReadRepairNoCoincidenLosLargosDeLasPPK,
    ErrorReadRepairUnparsed,
    ErrorReadRepairGetEarliestResponse,
}

impl std::fmt::Display for TypeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TypeError::InvalidTable => write!(f, "Invalid table"),
            TypeError::InvalidSyntax => write!(f, "Invalid sintax"),
            TypeError::InvalidColumn => write!(f, "Invalid column"),
            TypeError::InvalidPrimaryKey => write!(f, "Invalid primary key"),
            TypeError::ErrorReadRepair => write!(f, "Error in read repair"),
            _ => write!(f, "Error"),
        }
    }
}

#[derive(Debug, PartialEq, Deserialize, Serialize, Clone)]
pub enum Type {
    Integrer,
    Boolean,
    Timestamp,
    String,
}

#[derive(Debug)]
pub enum TypeQuery {
    Delete,
    Insert,
    Update,
    Select,
    CreateKeySpace,
    CreateTable,
    Use,
}
#[derive(Debug, Clone)]
pub enum Query {
    DELETE(Delete),
    INSERT(Insert),
    SELECT(Select),
    UPDATE(Update),
    CREATEKEYSPACE(CreateKeySpace),
    CREATETABLE(CreateTable),
    SetKeyspace(Use),
}

impl Query {
    ///
    /// Obtiene el nombre de la tabla de la query parseada
    ///
    pub fn get_tabla(&self) -> String {
        match self {
            Query::DELETE(delete) => delete.table.to_string(),
            Query::INSERT(insert) => insert.table.to_string(),
            Query::SELECT(select) => select.table.to_string(),
            Query::UPDATE(update) => update.table.to_string(),
            _ => String::new(),
        }
    }

    ///
    /// Obtiene la primary keys de la query parseada
    ///
    pub fn get_primary_key(&self, key: &PrimaryKey) -> Option<PrimaryKey> {
        match self {
            Query::DELETE(_delete) => None,
            Query::INSERT(insert) => match insert.get_primary_key(key) {
                Ok(x) => Some(x),
                Err(_) => None,
            },
            Query::SELECT(_select) => None,
            Query::UPDATE(_update) => None,
            _ => None,
        }
    }

    ///
    /// Obtiene las partition keys de la query parseada
    ///
    pub fn get_partition_keys(&self, key: &PrimaryKey) -> Result<Vec<String>, TypeError> {
        match self {
            Query::DELETE(delete) => Ok(delete.get_partition_keys(key)?),
            Query::INSERT(insert) => Ok(insert.get_partition_keys(key)?),
            Query::SELECT(select) => Ok(select.get_partition_keys(key)?),
            Query::UPDATE(update) => Ok(update.get_partition_keys(key)?),
            _ => Err(TypeError::InvalidSyntax),
        }
    }
}

///
/// Devuelve la estructura de query parseada
///
pub fn cql_handler(query: &str) -> Result<Query, TypeError> {
    let q_type: Vec<&str> = query.split_whitespace().collect::<Vec<&str>>();
    if let Some(comando) = q_type.first() {
        match comando.to_uppercase().as_str() {
            "USE" => Ok(Query::SetKeyspace(Use::new(query)?)),
            "INSERT" => Ok(Query::INSERT(Insert::new(query)?)),
            "UPDATE" => Ok(Query::UPDATE(Update::new(query)?)),
            "DELETE" => Ok(Query::DELETE(Delete::new(query)?)),
            "SELECT" => Ok(Query::SELECT(Select::new(query)?)),
            "CREATE" => type_create(q_type, query),
            _ => Err(TypeError::InvalidSyntax),
        }
    } else {
        Err(TypeError::InvalidSyntax)
    }
}

pub fn type_create(q_type: Vec<&str>, query: &str) -> Result<Query, TypeError> {
    if q_type.len() < 2 {
        return Err(TypeError::InvalidSyntax);
    }

    match q_type[1] {
        "KEYSPACE" => Ok(Query::CREATEKEYSPACE(CreateKeySpace::new(query)?)),
        "TABLE" => Ok(Query::CREATETABLE(CreateTable::new(query)?)),
        _ => Err(TypeError::InvalidSyntax),
    }
}
