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

/// La representación e implementación del comando Select de SQL
#[derive(Debug, PartialEq, Clone)]
pub struct Select {
    //    pub keyspace:   String,
    pub table: String,
    pub columns: Vec<String>,
    conditions: Expresion,
    pk: HashMap<String, String>,
}

impl Select {
    /// Crea la representación de Select
    ///
    /// Devuelve Select o InvalidSintax si la query no es valida
    ///
    pub fn new(query: &str) -> Result<Self, TypeError> {
        let query_vec: Vec<&str> = query.split("FROM").collect::<Vec<&str>>();

        if !query.contains(" FROM ") || query_vec.is_empty() {
            return Err(TypeError::InvalidSyntax);
        };

        let mut pk = HashMap::new();

        Ok(Self {
            table: get_table_from(query)?.to_string(),
            columns: get_columns(query_vec[0], "SELECT")?,
            conditions: get_where_cond(query, &query_vec, &mut pk)?,
            pk,
        })
    }

    pub fn get_conds_exp(&self) -> &Expresion {
        &self.conditions
    }

    /// Devuelve los valores de las partition keys del query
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

    pub fn get_primary_key(&self) -> HashMap<String, String> {
        self.pk.clone()
    }
}

///
/// Obtiene una estructura Expresion donde se guarda la where clause
/// Devuelve error en caso de no poder encontrarlo
///
fn get_where_cond(
    query: &str,
    query_vec: &[&str],
    pk: &mut HashMap<String, String>,
) -> Result<Expresion, TypeError> {
    if query_vec.len() != 2 {
        return Err(TypeError::InvalidSyntax);
    };

    if query.contains(" WHERE ") {
        let where_vec = query_vec[1].split("WHERE").collect::<Vec<&str>>();

        if where_vec.len() != 2 {
            return Err(TypeError::InvalidSyntax);
        };

        Ok(get_condition(
            where_vec[1].replace(';', "").replace(',', " AND ").as_str(),
            pk,
        )?)
    } else {
        Ok(Expresion::All)
    }
}

#[cfg(test)]
mod test {
    use condition::{Condition, Operador};

    use super::*;

    #[test]
    fn test_sintaxis() {
        let comand = String::from("SELECT * FROM tabla1");
        let select = Select::new(&comand).unwrap();
        let pk = HashMap::new();

        assert_eq!(
            select,
            Select {
                table: "tabla1".to_string(),
                columns: Vec::new(),
                conditions: Expresion::All,
                pk
            }
        );
    }

    #[test]
    fn test_sintaxis2() {
        let comand =
            String::from("SELECT col1, col2 FROM tabla1 WHERE col1  = 'nombre1' AND col2 < 19;");
        let select = Select::new(&comand).unwrap();
        let mut pk = HashMap::new();

        pk.insert("col1".to_string(), "nombre1".to_string());
        pk.insert("col2".to_string(), "19".to_string());

        assert_eq!(
            select,
            Select {
                table: "tabla1".to_string(),
                columns: vec!["col1".to_string(), "col2".to_string()],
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
                pk
            }
        );
    }

    #[test]
    fn test_sintaxis3() {
        let comand = String::from("SELECT col1, col2 FROM tabla1 WHERE col3 IN (10, 30)");
        let select = Select::new(&comand).unwrap();
        let mut pk = HashMap::new();

        pk.insert("col3".to_string(), "10".to_string());

        assert_eq!(
            select,
            Select {
                table: "tabla1".to_string(),
                columns: vec!["col1".to_string(), "col2".to_string()],
                conditions: Expresion::And(
                    Box::new(Expresion::Condition(Condition {
                        operador: Operador::Igual,
                        valores: ("col3".to_string(), "10".to_string())
                    })),
                    Box::new(Expresion::Condition(Condition {
                        operador: Operador::Igual,
                        valores: ("col3".to_string(), "30".to_string())
                    }))
                ),
                pk
            }
        );
    }
}
