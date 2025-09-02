use std::collections::HashMap;

use crate::cql::condition;
use crate::cql::query;
use crate::cql::utils_cql::get_name_keyortable;
use crate::table::PrimaryKey;
use condition::get_condition;
use condition::Expresion;
use query::TypeError;

/// La representación e implementación del comando Update de SQL
#[derive(Debug, PartialEq, Clone)]
pub struct Update {
    //    pub keyspace:   String,
    pub table: String,
    conditions: Expresion,
    set: HashMap<String, String>,
    exist: bool,
    pk: HashMap<String, String>,
}

impl Update {
    /// Crea la representación de Update
    ///
    /// Necesita recibir la tabla con la que va a operar y la query pedida
    ///
    /// Devuelve Update o InvalidSintax si la query no es valida
    ///
    pub fn new(query: &str) -> Result<Self, TypeError> {
        if !query.contains(" SET ") {
            return Err(TypeError::InvalidSyntax);
        }

        let table = get_name_keyortable(query, 1)?;
        let query_vec: Vec<&str> = query.split(&table).collect::<Vec<&str>>();

        let mut pk = HashMap::new();

        if let Some(q) = query_vec.get(1) {
            let mut exp = Expresion::All;
            let mut set_str: &str = q;
            if q.contains(" WHERE ") {
                let query_slice = q.split("WHERE").collect::<Vec<&str>>();
                if query_slice.len() != 2 {
                    return Err(TypeError::InvalidSyntax);
                }
                let get_cls = query_slice[1]
                    .replace(';', "")
                    .replace(',', " AND ")
                    .replace(" IF EXISTS", "");
                exp = get_condition(get_cls.as_str(), &mut pk)?;
                set_str = query_slice[0];
            }
            Ok(Self {
                table,
                conditions: exp,
                set: make_set(set_str)?,
                exist: query.contains(" IF EXISTS"),
                pk,
            })
        } else {
            Err(TypeError::InvalidSyntax)
        }
    }

    pub fn get_primary_key(&self, key: &PrimaryKey) -> Result<PrimaryKey, TypeError> {
        Ok(PrimaryKey {
            partition_keys: self.get_partition_keys(key)?,
            clustering_columns: self.get_cluster_keys(key)?,
        })
    }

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
    /// Obtiene las cluster key de la estructura parseada
    ///
    pub fn get_cluster_keys(&self, key: &PrimaryKey) -> Result<Vec<String>, TypeError> {
        let mut clustering_columns: Vec<String> = Vec::new();
        for element in &key.clustering_columns {
            if self.set.contains_key(&element.to_string()) {
                clustering_columns.push(element.to_string());
            } else {
                return Err(TypeError::InvalidColumn);
            }
        }
        Ok(clustering_columns)
    }

    pub fn get_value(&self, key: String) -> Option<String> {
        if self.set.contains_key(&key) {
            Some(self.set[&key].to_string())
        } else {
            None
        }
    }

    pub fn get_conds_exp(&self) -> &Expresion {
        &self.conditions
    }

    pub fn get_set(&self) -> &HashMap<String, String> {
        &self.set
    }
}

///
/// Crea un hash con la columna y el valor a actualizar
///
/// Si no puede crear el par columna-valor devuelve un error de InvalidSintax
///
fn make_kv(hash: &mut HashMap<String, String>, str: &str) -> Result<(), TypeError> {
    for s in str.split(',') {
        let vecs = s.split('=').collect::<Vec<&str>>();
        if vecs.len() != 2 {
            return Err(TypeError::InvalidSyntax);
        }
        hash.insert(
            vecs[0].to_string().replace(' ', ""),
            vecs[1].to_string().replace([' ', '\''], ""),
        );
    }

    Ok(())
}

fn make_set(setstr: &str) -> Result<HashMap<String, String>, TypeError> {
    let mut kv_set: HashMap<String, String> = HashMap::new();

    if let Some(set_values) = setstr.split("SET").collect::<Vec<&str>>().get(1) {
        make_kv(&mut kv_set, set_values)?;
    } else {
        return Err(TypeError::InvalidSyntax);
    }

    Ok(kv_set)
}
#[cfg(test)]
mod test {
    use condition::{Condition, Operador};

    use super::*;

    #[test]
    fn test_sintaxis() {
        let comand = String::from(
            "UPDATE tabla1 SET col1 = 'nombre2', col2 = 0 WHERE col1  = 'nombre1' AND col2 < 19;",
        );
        let update = Update::new(&comand).unwrap();

        let mut set_hash = HashMap::new();

        set_hash.insert("col1".to_string(), "nombre2".to_string());
        set_hash.insert("col2".to_string(), "0".to_string());

        let mut pk = HashMap::new();
        pk.insert("col2".to_string(), "19".to_string());
        pk.insert("col1".to_string(), "nombre1".to_string());

        assert_eq!(
            update,
            Update {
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
                set: set_hash,
                exist: false,
                pk
            }
        );
    }

    #[test]
    fn test_sintaxis1() {
        let comand = String::from("UPDATE tabla1 SET col1 = 'nombre2', col2 = col2 + 15 WHERE col1  = 'nombre1' AND col2 < 19 IF EXISTS;");
        let update = Update::new(&comand).unwrap();

        let mut set_hash = HashMap::new();

        set_hash.insert("col2".to_string(), "col2+15".to_string());
        set_hash.insert("col1".to_string(), "nombre2".to_string());

        let mut pk = HashMap::new();
        pk.insert("col1".to_string(), "nombre1".to_string());
        pk.insert("col2".to_string(), "19".to_string());

        assert_eq!(
            update,
            Update {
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
                set: set_hash,
                exist: true,
                pk
            }
        );
    }

    #[test]
    fn test_make_kv() {
        let mut key_value: HashMap<String, String> = HashMap::new();
        make_kv(&mut key_value, "col1=val1, col2 = val2").unwrap();
        let mut expected_key_value: HashMap<String, String> = HashMap::new();
        expected_key_value.insert("col1".to_string(), "val1".to_string());
        expected_key_value.insert("col2".to_string(), "val2".to_string());

        assert_eq!(key_value, expected_key_value);
    }

    #[test]
    fn test_make_kv_wrong_syntax() {
        let mut key_value: HashMap<String, String> = HashMap::new();
        let result = make_kv(&mut key_value, "col1=val1, col2");

        assert!(result.is_err());
    }

    #[test]
    fn test_make_set_wrong_syntax() {
        let result = make_set("col1=val1, col2=val2");

        assert!(result.is_err());
    }

    #[test]
    fn test_make_set_ok_syntax() {
        let result_ok = make_set("SET col1=val1, col2=val2");
        assert!(result_ok.is_ok());
    }

    #[test]
    fn test_make_set_ok_syntax_values() {
        let columns_values = make_set("SET col1=val1, col2=val2").unwrap();
        let mut expected_key_value: HashMap<String, String> = HashMap::new();
        expected_key_value.insert("col1".to_string(), "val1".to_string());
        expected_key_value.insert("col2".to_string(), "val2".to_string());

        assert_eq!(columns_values, expected_key_value);
    }
}
