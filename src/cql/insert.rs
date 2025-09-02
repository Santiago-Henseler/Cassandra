use std::collections::HashMap;

use crate::cql::query;
use crate::cql::utils_cql::get_name_keyortable;
use crate::table::PrimaryKey;
use query::TypeError;

/// La representación e implementación del comando Insert de CQL
#[derive(Debug, PartialEq, Clone)]
pub struct Insert {
    //    pub keyspace:   String,
    pub table: String,
    values: HashMap<String, String>,
    not_exist: bool,
}

impl Insert {
    /// Crea la representación de Insert
    ///
    /// Devuelve Insert o InvalidSintax si la query no es valida
    ///
    pub fn new(query: &str) -> Result<Self, TypeError> {
        if !query.contains(" VALUES ") || !query.contains(" INTO ") {
            return Err(TypeError::InvalidSyntax);
        }

        let table: String = get_name_keyortable(query, 2)?;

        let col_values: Vec<&str> = query.split(&table).collect::<Vec<&str>>();

        if col_values.is_empty() {
            return Err(TypeError::InvalidSyntax);
        }

        let values = col_values[1].replace(" IF NOT EXISTS", "");
        let values_vec = values.split("VALUES").collect::<Vec<&str>>();

        Ok(Self {
            table,
            values: make_col_val(&values_vec)?,
            not_exist: query.contains(" IF NOT EXISTS"),
        })
    }

    ///
    /// Obtiene las columnas de la query parseada
    ///
    pub fn get_columns(&self) -> Vec<String> {
        let mut result = Vec::new();
        for element in self.values.keys() {
            result.push(element.to_string());
        }
        result
    }

    pub fn get_value(&self, key: String) -> Option<String> {
        if self.values.contains_key(&key) {
            Some(self.values[&key].to_string())
        } else {
            None
        }
    }

    pub fn if_not_exist(&self) -> bool {
        self.not_exist
    }

    ///
    /// Obtiene las partition keys de la estructura parseada
    ///
    pub fn get_partition_keys(&self, key: &PrimaryKey) -> Result<Vec<String>, TypeError> {
        let mut partition_keys: Vec<String> = Vec::new();
        for element in &key.partition_keys {
            if self.values.contains_key(&element.to_string()) {
                partition_keys.push(self.values[&element.to_string()].to_string());
            } else {
                return Err(TypeError::InvalidColumn);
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
            if self.values.contains_key(&element.to_string()) {
                clustering_columns.push(element.to_string());
            } else {
                return Err(TypeError::InvalidColumn);
            }
        }
        Ok(clustering_columns)
    }

    ///
    /// Obtiene la primary keys de la estructura parseada
    ///
    pub fn get_primary_key(&self, key: &PrimaryKey) -> Result<PrimaryKey, TypeError> {
        Ok(PrimaryKey {
            partition_keys: self.get_partition_keys(key)?,
            clustering_columns: self.get_cluster_keys(key)?,
        })
    }

    ///
    /// Devuelve un string con la informacion para insertar
    ///
    pub fn get_query_data(&self) -> String {
        let mut result = String::new();
        for key in self.values.keys() {
            result.push_str(&self.values[key]);
        }
        result
    }
}

fn limpiar_valor(str: &str) -> Vec<String> {
    str.replace(['(', ')'], "")
        .split(',')
        .map(|s: &str| s.to_string().trim().replace('\'', ""))
        .collect::<Vec<String>>()
}

///
/// Crea un hash con la columna y el valor a insertar
///
/// Si no puede crear el par columna-valor devuelve un error de InvalidSintax
///
fn make_col_val(str: &[&str]) -> Result<HashMap<String, String>, TypeError> {
    let mut hash: HashMap<String, String> = HashMap::new();

    match (str.first(), str.get(1)) {
        (Some(keys), Some(values)) => {
            let vec_keys: Vec<String> = limpiar_valor(keys);
            let vec_values: Vec<String> = limpiar_valor(values);

            if vec_values.is_empty() {
                return Err(TypeError::InvalidSyntax);
            }

            if vec_keys.is_empty() || vec_keys.len() != vec_values.len() {
                return Err(TypeError::InvalidSyntax);
            }

            for i in 0..vec_keys.len() {
                hash.insert(vec_keys[i].to_string(), vec_values[i].to_string());
            }

            if hash.is_empty() {
                Err(TypeError::InvalidSyntax)
            } else {
                Ok(hash)
            }
        }
        _ => Err(TypeError::InvalidSyntax),
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_values() {
        let consulta = String::from("INSERT INTO KeySpace1 (id, id_cliente, producto, cantidad) VALUES (1, 99, coca cola, 25) IF NOT EXISTS");
        let insert = Insert::new(&consulta).unwrap();

        assert_eq!(insert.get_value("id".to_string()), Some("1".to_string()));
        assert_eq!(
            insert.get_value("id_cliente".to_string()),
            Some("99".to_string())
        );
        assert_eq!(
            insert.get_value("producto".to_string()),
            Some("coca cola".to_string())
        );
        assert_eq!(
            insert.get_value("cantidad".to_string()),
            Some("25".to_string())
        );
    }

    #[test]
    fn test_wrong_value() {
        let consulta = String::from("INSERT INTO KeySpace1 (id, id_cliente, producto, cantidad) VALUES (1, 99, coca cola, 25) IF NOT EXISTS");
        let insert = Insert::new(&consulta).unwrap();

        assert!(insert.get_value("wrong_column".to_string()).is_none());
    }

    #[test]
    fn test_limpiar_valor() {
        let clean_str = limpiar_valor("(123, 456, 'hola')");
        let expected_clean_values = ["123", "456", "hola"];
        assert_eq!(clean_str, expected_clean_values);
    }

    #[test]
    fn test_limpiar_valor_without_parenthsis() {
        let clean_str = limpiar_valor("123, 'perro', 'hola'");
        let expected_clean_values = ["123", "perro", "hola"];
        assert_eq!(clean_str, expected_clean_values);
    }

    #[test]
    fn test_limpiar_valor_empty() {
        let clean_str = limpiar_valor("()");
        let expected_clean_values = [""];
        assert_eq!(clean_str, expected_clean_values);
    }

    #[test]
    fn test_make_col_val_column_values() {
        let values = ["(col1, col2)", "(val1, val2)"];
        let col_vals = make_col_val(&values).unwrap();

        let mut expected_values: HashMap<String, String> = HashMap::new();
        expected_values.insert("col1".to_string(), "val1".to_string());
        expected_values.insert("col2".to_string(), "val2".to_string());
        assert_eq!(col_vals, expected_values);
    }

    #[test]
    fn test_make_col_val_column_values_dispair() {
        let values = ["(col1, col2)", "(val1)"];
        let col_vals = make_col_val(&values);
        assert!(col_vals.is_err());
    }
}
