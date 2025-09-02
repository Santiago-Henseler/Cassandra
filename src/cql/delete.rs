use std::collections::HashMap;

use crate::cql::condition;
use crate::cql::query;
use crate::cql::utils_cql;
use crate::table::PrimaryKey;
use condition::get_condition;
use condition::Expresion;
use query::TypeError;
use utils_cql::get_columns;
use utils_cql::get_table_from;

///
/// La representación e implementación del comando Delete de SQL
///
#[derive(Debug, PartialEq, Clone)]
pub struct Delete {
    //    pub keyspace:   String,
    pub table: String,
    pub conditions: Expresion,
    pub columns: Vec<String>,
    pub exist: bool,
    pk: HashMap<String, String>,
}

impl Delete {
    /// Crea la representación de Delete
    ///
    /// Necesita recibir la tabla con la que va a operar y la query pedida
    ///
    /// Devuelve Delete o InvalidSintax si la query no es valida
    ///
    pub fn new(query: &str) -> Result<Self, TypeError> {
        let table = get_table_from(query)?;
        let query_vec: Vec<&str> = query.split(&table).collect::<Vec<&str>>();

        let mut pk = HashMap::new();

        if !query.contains(" WHERE ") {
            return Ok(Self {
                table: table.to_string(),
                conditions: Expresion::All,
                columns: get_columns(query, "DELETE")?,
                exist: query.contains(" IF EXISTS"),
                pk,
            });
        }

        if let Some(q) = query_vec.get(1) {
            let query_slice = q.split("WHERE").collect::<Vec<&str>>();

            if let Some(cond) = query_slice.get(1) {
                return Ok(Self {
                    table: table.to_string(),
                    conditions: get_condition(cond.replace(',', " AND ").as_str(), &mut pk)?,
                    columns: get_columns(query, "DELETE")?,
                    exist: query.contains(" IF EXISTS"),
                    pk,
                });
            }
        }

        Err(TypeError::InvalidSyntax)
    }

    ///
    /// Obtiene las partition keys de la estructura parseada
    ///
    pub fn get_partition_keys(&self, key: &PrimaryKey) -> Result<Vec<String>, TypeError> {
        let mut partition_keys: Vec<String> = Vec::new();
        for pk in &key.partition_keys {
            if self.pk.contains_key(pk) {
                partition_keys.push(self.pk.get(pk).unwrap_or(&"".to_string()).to_string());
            } else {
                return Err(TypeError::InvalidPrimaryKey);
            }
        }
        Ok(partition_keys)
    }

    ///
    /// Obtiene la condicion
    ///
    pub fn get_conds_exp(&self) -> &Expresion {
        &self.conditions
    }
}

#[cfg(test)]
mod test {
    use condition::{Condition, Operador};

    use super::*;

    #[test]
    fn test_sintaxis1() {
        let comand =
            String::from("DELETE col1, col2 FROM tabla1 WHERE col1  = 'nombre1' AND col2 < 19;");
        let delete = Delete::new(&comand).unwrap();

        let mut pk = HashMap::new();
        pk.insert("col2".to_string(), "19".to_string());
        pk.insert("col1".to_string(), "nombre1".to_string());

        assert_eq!(
            delete,
            Delete {
                table: "tabla1".to_string(),
                conditions: Expresion::And(
                    Box::new(Expresion::Condition(Condition {
                        operador: Operador::Igual,
                        valores: ("col1".to_string(), "nombre1".to_string())
                    })),
                    Box::new(Expresion::Condition(Condition {
                        operador: Operador::Menor,
                        valores: ("col2".to_string(), "19".to_string())
                    }))
                ),
                columns: vec!["col1".to_string(), "col2".to_string()],
                exist: false,
                pk
            }
        );
    }

    #[test]
    fn test_sintaxis_without_where() {
        let comand = String::from("DELETE col1, col2 FROM tabla1;");
        let delete = Delete::new(&comand).unwrap();

        let pk = HashMap::new();

        assert_eq!(
            delete,
            Delete {
                table: "tabla1".to_string(),
                conditions: Expresion::All,
                columns: vec!["col1".to_string(), "col2".to_string()],
                exist: false,
                pk
            }
        );
    }
}
