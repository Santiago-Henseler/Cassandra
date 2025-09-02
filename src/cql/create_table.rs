use std::collections::HashMap;

use crate::cql::query::Type;
use crate::cql::query::TypeError;
use crate::table::PrimaryKey;
use crate::table::Table;
use serde::{Deserialize, Serialize};

///
/// Nombre y valor de un valor en una columna
///
#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub struct Column {
    name: String,
    //    data_type:  Type,
    data: String,
}

///
/// Nombre y tipo de la columna de la tabla
///
#[derive(Debug, PartialEq, Deserialize, Serialize, Clone)]
pub struct ColumnHeader {
    name: String,
    data_type: Type,
}

impl ColumnHeader {
    ///
    /// Constructor de ColumnHeader
    ///
    pub fn new(name: String, data_type: Type) -> ColumnHeader {
        ColumnHeader { name, data_type }
    }

    ///
    /// Retorna el titulo de la columna
    ///
    pub fn get_name(&self) -> &String {
        &self.name
    }

    ///
    /// Retorna el tipo de la columna
    ///
    pub fn get_type(&self) -> &Type {
        &self.data_type
    }
}

impl Column {
    ///
    /// Constructor de Column
    ///
    pub fn new(name: String, data: String) -> Column {
        Column { name, data }
    }

    ///
    /// Retorna el nombre de la columna
    ///
    pub fn get_name(&self) -> &String {
        &self.name
    }

    ///
    /// Retorna el valor de la columna
    ///
    pub fn get_data(&self) -> &String {
        &self.data
    }
}

/// La representación e implementación del comando CreateTable de CQL
#[derive(Debug, PartialEq, Clone)]
pub struct CreateTable {
    pub name: String,
    primary_key: PrimaryKey,
    columns: Vec<ColumnHeader>,
    pub not_exist: bool,
}

impl CreateTable {
    /// Crea la representación del comando CreateTable de cql
    ///
    /// Devuelve CreateTable o InvalidSintax si la query no es valida
    ///
    pub fn new(query: &str) -> Result<Self, TypeError> {
        let name = get_name(query)?;

        let query_cls = query.replace(" IF NOT EXISTS", "");

        if let Some((_, columns_and_key)) = query_cls.split_once('(') {
            if let Some(index) = columns_and_key.find("PRIMARY KEY") {
                let (cols, mut pk) = columns_and_key.split_at(index);

                let columns = cols.trim_end_matches(", ");
                let mut more_col = "";

                let cantidad = pk.chars().filter(|&c| c == ')').count();

                if cantidad < 2 {
                    return Err(TypeError::InvalidSyntax);
                }

                if let Some(col_index) = pk
                    .char_indices()
                    .filter(|&(_, c)| c == ')')
                    .nth(cantidad - 2)
                    .map(|(i, _)| i)
                {
                    (pk, more_col) = pk.split_at(col_index);
                }

                return Ok(Self {
                    name,
                    primary_key: get_primary_key(pk),
                    columns: get_columns((columns.to_string() + more_col).as_str())?,
                    not_exist: query.contains(" IF NOT EXISTS"),
                });
            }
        }
        Err(TypeError::InvalidSyntax)
    }

    ///
    /// Crea las tablas
    ///
    pub fn exec(self) -> Result<HashMap<String, Table>, TypeError> {
        match Table::new(self.name, self.columns, self.primary_key) {
            Some(tables) => Ok(tables),
            None => Err(TypeError::InvalidTable),
        }
    }
}

///
/// Obtiene la primarykey
/// Supone que el &str que le pasan por parametro es valido
/// &str validos: PRIMARY KEY ((col1, col2), col2) ó PRIMARY KEY (col1, col2, col3)
///
fn get_primary_key(key: &str) -> PrimaryKey {
    let key_cls = key.replace("PRIMARY KEY", "").replace(['(', ' '], "");

    if let Some(col_index) = key_cls
        .char_indices()
        .find(|&(_, c)| c == ')')
        .map(|(i, _)| i)
    {
        let (pk, cluster_col) = key_cls.split_at(col_index);
        let mut cluster_col_cls = cluster_col.replace(')', "");

        cluster_col_cls.remove(0);

        return PrimaryKey {
            partition_keys: pk
                .split(',')
                .map(|a| a.to_string())
                .collect::<Vec<String>>(),
            clustering_columns: cluster_col_cls
                .split(',')
                .map(|a| a.to_string())
                .collect::<Vec<String>>(),
        };
    }

    let mut keys_vec = key_cls
        .split(',')
        .map(|a| a.to_string())
        .collect::<Vec<String>>();
    let pk = keys_vec.remove(0);

    PrimaryKey {
        partition_keys: vec![pk],
        clustering_columns: keys_vec,
    }
}

///
/// Obtiene un vector de columnas
/// Devuelve error en caso de no poder encontrarlo
///
fn get_columns(columns: &str) -> Result<Vec<ColumnHeader>, TypeError> {
    let mut vec = Vec::new();

    for column in columns.split(',') {
        let column_vec = column.trim().split(' ').collect::<Vec<&str>>();
        if column_vec.len() != 2 {
            return Err(TypeError::InvalidSyntax);
        }

        let type_cls = column_vec[1].replace([')', ';'], "");

        vec.push(ColumnHeader {
            name: column_vec[0].to_string(),
            data_type: get_type(&type_cls)?,
        });
    }

    vec.push(ColumnHeader {
        name: "timestamp".to_string(),
        data_type: Type::Timestamp,
    });

    vec.push(ColumnHeader {
        name: "row_key".to_string(),
        data_type: Type::Integrer,
    });

    Ok(vec)
}

///
/// Obtiene el tipo de dato especificado
/// Devuelve error en caso de no poder encontrarlo
///
fn get_type(str: &str) -> Result<Type, TypeError> {
    match str.to_lowercase().as_str() {
        "int" => Ok(Type::Integrer),
        "boolean" => Ok(Type::Boolean),
        "time" => Ok(Type::Timestamp),
        "text" => Ok(Type::String),
        "ascii" => Ok(Type::String),
        _ => Err(TypeError::InvalidSyntax),
    }
}

///
/// Obtiene el nombre de la tabla
/// Devuelve error en caso de no poder encontrarlo
///
fn get_name(query: &str) -> Result<String, TypeError> {
    let query_cls = query.replace(" IF NOT EXISTS", "").replace(['('], "");
    let query_vec: Vec<&str> = query_cls.split_whitespace().collect::<Vec<&str>>();

    if let Some(name) = query_vec.get(2) {
        Ok(name.to_string())
    } else {
        Err(TypeError::InvalidSyntax)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_sintaxis() {
        let comand = String::from(
            "CREATE TABLE tabla1 (col1 int, col2 text, PRIMARY KEY ((col1, col2), col2), col3 int);",
        );
        let createtable = CreateTable::new(&comand).unwrap();

        assert_eq!(
            createtable,
            CreateTable {
                name: "tabla1".to_string(),
                primary_key: PrimaryKey {
                    partition_keys: vec!["col1".to_string(), "col2".to_string()],
                    clustering_columns: vec!["col2".to_string()]
                },
                columns: vec![
                    ColumnHeader {
                        name: "col1".to_string(),
                        data_type: Type::Integrer,
                    },
                    ColumnHeader {
                        name: "col2".to_string(),
                        data_type: Type::String,
                    },
                    ColumnHeader {
                        name: "col3".to_string(),
                        data_type: Type::Integrer,
                    },
                    ColumnHeader {
                        name: "timestamp".to_string(),
                        data_type: Type::Timestamp
                    },
                    ColumnHeader {
                        name: "row_key".to_string(),
                        data_type: Type::Integrer
                    }
                ],
                not_exist: false
            }
        );
    }

    #[test]
    fn test_sintaxis2() {
        let comand = String::from(
            "CREATE TABLE tabla1 (col1 int, col2 text, PRIMARY KEY (col1, col2, col3), col3 int) IF NOT EXISTS;",
        );
        let createtable = CreateTable::new(&comand).unwrap();

        assert_eq!(
            createtable,
            CreateTable {
                name: "tabla1".to_string(),
                primary_key: PrimaryKey {
                    partition_keys: vec!["col1".to_string()],
                    clustering_columns: vec!["col2".to_string(), "col3".to_string()]
                },
                columns: vec![
                    ColumnHeader {
                        name: "col1".to_string(),
                        data_type: Type::Integrer,
                    },
                    ColumnHeader {
                        name: "col2".to_string(),
                        data_type: Type::String,
                    },
                    ColumnHeader {
                        name: "col3".to_string(),
                        data_type: Type::Integrer,
                    },
                    ColumnHeader {
                        name: "timestamp".to_string(),
                        data_type: Type::Timestamp
                    },
                    ColumnHeader {
                        name: "row_key".to_string(),
                        data_type: Type::Integrer
                    }
                ],
                not_exist: true
            }
        );
    }
}
