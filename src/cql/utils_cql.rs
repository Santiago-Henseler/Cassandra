use crate::cql::query::TypeError;

///
/// Obtiene las columnas pedidas por la query
/// Devuelve error en caso de no poder encontrarlas
///
pub fn get_columns(query: &str, type_query: &str) -> Result<Vec<String>, TypeError> {
    let mut columns: Vec<String> = Vec::new();

    if let Some(vec_columns) = query.split(type_query).collect::<Vec<&str>>().get(1) {
        if vec_columns.is_empty() {
            return Err(TypeError::InvalidSyntax);
        };

        let str_columns = vec_columns.split("FROM").collect::<Vec<&str>>()[0].replace(' ', "");

        if str_columns.is_empty() {
            return Err(TypeError::InvalidSyntax);
        };

        if str_columns != "*" {
            columns = str_columns
                .split(',')
                .map(|s| s.to_string())
                .collect::<Vec<String>>();
        }
    }

    Ok(columns)
}

///
/// Obtiene la tabla donde aplicar la query y lo retorna
/// Devuelve error en caso de no poder encontrarlo
///
pub fn get_table_from(query: &str) -> Result<&str, TypeError> {
    if let Some(index) = query.find("FROM") {
        let (_, from_str) = query.split_at(index);

        let from_str_vec = from_str.split_whitespace().collect::<Vec<&str>>();

        let table_name = from_str_vec[1];

        return if let Some(stripped) = table_name.strip_suffix(';') {
            Ok(stripped)
        } else {
            Ok(table_name)
        };
    };
    Err(TypeError::InvalidSyntax)
}

///
/// Obtiene el keyspace o el nombre de la tabla segun el indice pasado y lo retorna
/// Devuelve error en caso de no poder encontrarlo
///
pub fn get_name_keyortable(query: &str, index: usize) -> Result<String, TypeError> {
    let query_cls = query.replace(" IF NOT EXISTS", "");
    let query_vec: Vec<&str> = query_cls.split_whitespace().collect::<Vec<&str>>();

    if let Some(keyspace) = query_vec.get(index) {
        Ok(keyspace.to_string())
    } else {
        Err(TypeError::InvalidSyntax)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_get_columns_not_supported() {
        let query = "DELETE name, age FROM table_name WHERE name = 'Pepe' AND age > 19;";
        let columns = get_columns(query, "UPSERT").unwrap();
        let expected_columns: Vec<String> = Vec::new();
        assert_eq!(columns, expected_columns);
    }

    #[test]
    fn test_get_columns_empty_throws_error() {
        let query = "DELETE  FROM table_name WHERE name = 'Pepe' AND age > 19;";
        assert!(get_columns(query, "DELETE").is_err());
    }

    #[test]
    fn test_get_columns_all_gets_empty() {
        let query = "SELECT * FROM table_name WHERE name = 'Pepe' AND age > 19;";
        let columns = get_columns(query, "SELECT").unwrap();
        assert!(columns.is_empty());
    }

    #[test]
    fn test_get_columns_selected_columns() {
        let query = "SELECT name, age FROM table_name WHERE name = 'Pepe' AND age > 19;";
        let columns = get_columns(query, "SELECT").unwrap();
        let expected_columns = ["name", "age"];
        assert_eq!(columns, expected_columns);
    }

    #[test]
    fn test_get_table_from_table_name() {
        let query = "DELETE name, age FROM table_name WHERE name = 'Pepe' AND age > 19;";
        let table_name = get_table_from(&query).unwrap();
        assert_eq!("table_name", table_name);
    }

    #[test]
    fn test_get_table_from_table_name_with_semicolon() {
        let query = "DELETE name FROM table_name;";
        let table_name = get_table_from(&query).unwrap();
        assert_eq!("table_name", table_name);
    }

    #[test]
    fn test_get_table_from_query_without_from_assert_error() {
        let query = "DELETE table_name;";
        assert!(get_table_from(&query).is_err());
    }

    #[test]
    fn test_get_name_keyortable_keyspace() {
        let query = "CREATE KEYSPACE test_keyspace WITH REPLICATION = {'class' : 'SimpleStrategy'} IF NOT EXISTS;";
        let keyspace = get_name_keyortable(query, 2).unwrap();
        assert_eq!(keyspace, "test_keyspace");
    }

    #[test]
    fn test_get_name_keyortable_table_name() {
        let query = "UPDATE test_table SET age = 10 WHERE id = 1;";
        let table_name = get_name_keyortable(query, 1).unwrap();
        assert_eq!(table_name, "test_table");
    }
}
