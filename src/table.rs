use serde::{Deserialize, Serialize};

use crate::cql::condition::eval_condition;
use crate::cql::row::Row;
use crate::native_protocol::body::Body;
use crate::native_protocol::nperror_enum::NPError;
use murmurhash64::murmur_hash64a;

use crate::{cql::create_table::ColumnHeader, keyspace::SEED};

use crate::cql::delete::Delete;
use crate::cql::insert::Insert;
use crate::cql::query::Query;
use crate::cql::query::TypeError;
use crate::cql::select::Select;
use crate::cql::update::Update;

use crate::nodos::locks::Locks;

use std::collections::HashMap;

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::sync::Arc;

type BufferAndReader = (BufReader<File>, Vec<HashMap<String, String>>);

#[derive(Debug, Deserialize, PartialEq, Serialize, Clone)]
pub struct PrimaryKey {
    pub(crate) partition_keys: Vec<String>,
    pub(crate) clustering_columns: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct TableHeader {
    primary_key: PrimaryKey,
    columns: Vec<ColumnHeader>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Table {
    table_name: String,
    header: TableHeader,
    rows_primary_keys: Vec<PrimaryKey>, // Llaves de filas para mejorar queries masivas
}

impl Table {
    ///
    /// Crear nueva tabla dadas las columnas, llaves y los nodos del anillo
    ///
    pub fn new(
        table_name: String,
        cols: Vec<ColumnHeader>,
        prim_key: PrimaryKey,
    ) -> Option<HashMap<String, Table>> {
        let header = TableHeader::new(cols, prim_key);

        let mut my_result: HashMap<String, Table> = HashMap::new();

        my_result.insert(
            String::from(&table_name),
            Table {
                table_name: String::from(&table_name),
                header: header.clone(),
                rows_primary_keys: Vec::new(),
            },
        );

        if let (Ok(mut f), Ok(mut json_line)) = (
            std::fs::File::create(&table_name),
            serde_json::to_string(&my_result),
        ) {
            json_line.push('\n');
            if f.write(json_line.as_bytes()).is_err() {
                return None;
            }
        } else {
            return None;
        }
        Table::return_tables_map(&table_name, &header)
    }

    fn return_tables_map(table_name: &str, header: &TableHeader) -> Option<HashMap<String, Table>> {
        let mut result: HashMap<String, Table> = HashMap::new();

        result.insert(
            String::from(table_name),
            Table {
                table_name: String::from(table_name),
                header: header.clone(),
                rows_primary_keys: Vec::new(),
            },
        );

        Some(result)
    }

    /// Abrir tabla en base archivo
    pub fn load(table_name: &str) -> Result<Table, NPError> {
        let f = std::fs::File::open(table_name).map_err(|e| NPError::ConfigError(e.to_string()))?;
        let mut buf = String::new();
        let mut reader = BufReader::new(f);
        let _ = reader
            .read_line(&mut buf)
            .map_err(|e| NPError::ConfigError(e.to_string()))?;
        let table_t: serde_json::Result<HashMap<String, Table>> = serde_json::from_str(&buf);
        if let Ok(map) = table_t {
            if let Some(tabla) = map.get(table_name) {
                return Ok(tabla.clone());
            }
        }

        Err(NPError::ConfigError(
            "Error al cargar las tablas".to_string(),
        ))
    }

    /// Misma funcionalidad que new pero dado un header
    pub fn new_with_header(table_name: String, header: TableHeader) -> Table {
        Table {
            table_name,
            header,
            rows_primary_keys: Vec::new(),
        }
    }

    /// Abrir tabla en base archivo
    pub fn open(table_name: &str) -> Option<Table> {
        if let Ok(f) = std::fs::File::open(table_name) {
            let mut buf = String::new();
            let mut reader = BufReader::new(f);
            if reader.read_line(&mut buf).is_ok() && !buf.is_empty() {
                if let Ok(table) = serde_json::from_str(&buf) {
                    return Some(table);
                }
            }
        }
        None
    }

    /// Ejecutar query en nodo correspondiente.
    pub fn exec(
        &self,
        query: Query,
        node_key: u64,
        keyspace: String,
        locks: Arc<Locks>,
    ) -> Result<Body, TypeError> {
        let _lock = locks
            .get_crud_mutex()
            .lock()
            .map_err(|_| TypeError::Error)?;
        match query {
            Query::DELETE(q) => self.exec_delete(&q, node_key, keyspace),
            Query::INSERT(q) => self.exec_insert(&q, node_key, keyspace),
            Query::SELECT(q) => self.exec_select(&q, node_key, keyspace),
            Query::UPDATE(q) => self.exec_update(&q, node_key, keyspace),
            _ => Err(TypeError::Error),
        }
    }

    fn get_reader_and_buffer(
        &self,
        keyspace: String,
        orig_table: &str,
        node_key: u64,
    ) -> Result<BufferAndReader, TypeError> {
        match self.get_reader(keyspace, orig_table, node_key) {
            Err(_) => Err(TypeError::Error),
            Ok(reader) => {
                let buffer = Vec::<HashMap<String, String>>::new();
                Ok((reader, buffer))
            }
        }
    }

    fn get_reader(
        &self,
        keyspace: String,
        orig_table: &str,
        _node_key: u64,
    ) -> Result<BufReader<File>, TypeError> {
        let mut table: String = keyspace;
        table.push('/');
        table.push_str(orig_table);

        let path = table;

        let file = std::fs::OpenOptions::new()
            .read(true)
            .open(path)
            .map_err(|_| TypeError::InvalidTable)?;
        Ok(BufReader::new(file))
    }

    fn exec_select(
        &self,
        query: &Select,
        node_key: u64,
        keyspace: String,
    ) -> Result<Body, TypeError> {
        let (reader, mut buffer) = self.get_reader_and_buffer(keyspace, &query.table, node_key)?;

        for (i, line) in reader.lines().enumerate() {
            if i == 0 {
                continue;
            }
            let line = Row::read(&line.map_err(|_| TypeError::Error)?)?;

            if eval_condition(query.get_conds_exp(), &line)? {
                let mut row = HashMap::<String, String>::new();
                for column in &query.columns {
                    if line.contains_key(column) {
                        let value = line.get(column).ok_or(TypeError::InvalidColumn)?;
                        row.insert(column.to_string(), value.to_string());
                    } else {
                        return Err(TypeError::InvalidColumn);
                    }
                }
                buffer.push(row);
            }
        }

        if buffer.is_empty() {
            return Ok(Body::VoidResult());
        }

        let res = Body::RowsResult {
            flags: 0x0004,
            size: buffer.len() as i32,
            rows: buffer,
        };
        Ok(res)
    }

    /// Upsert. Si existe entrada es eliminada
    /// Temp: Error si la entrada existe
    fn exec_insert(
        &self,
        query: &Insert,
        _node_key: u64,
        keyspace: String,
    ) -> Result<Body, TypeError> {
        let query_pk = query.get_primary_key(self.get_primary_key())?;
        if !self.rows_primary_keys.contains(&query_pk) {
            let table = format!("{keyspace}/{}", query.table);
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(table) {
                let mut columns: HashMap<String, String> = HashMap::new();
                for value in &self.header.columns {
                    columns.insert(
                        value.get_name().to_string(),
                        match query.get_value(value.get_name().to_string()) {
                            Some(x) => x,
                            None => "".to_string(),
                        },
                    );
                }

                let output: String = format!("{}\n", Row::new(columns).write());
                f.write(output.as_bytes()).map_err(|_| TypeError::Error)?;
            } else {
                return Err(TypeError::InvalidTable);
            }
            return Ok(Body::VoidResult());
        }
        Err(TypeError::InvalidSyntax)
    }

    fn evaluate_row(
        line: &str,
        query: &Update,
        new_f: &mut File,
        tmp_table: &str,
    ) -> Result<(), TypeError> {
        let mut row_line = Row::read(line)?;
        if eval_condition(query.get_conds_exp(), &row_line)? {
            // Modificar linea
            let set = query.get_set();
            for element in set.keys() {
                row_line.remove(element);
                row_line.insert(element.to_string(), set[element].to_string());
            }

            // Escribir linea en archivo
            if new_f
                .write(format!("{}\n", Row::new(row_line).write()).as_bytes())
                .is_err()
            {
                let _ = std::fs::remove_file(tmp_table);
                return Err(TypeError::Error);
            }
        } else if new_f.write(format!("{}\n", line).as_bytes()).is_err() {
            let _ = std::fs::remove_file(tmp_table);
            return Err(TypeError::Error);
        }
        Ok(())
    }

    /// Evalua si la linea debe ser enviada al nuevo nodo o no.
    fn evaluate_row_for_rebalance(&self, key_segment: &[u64], line: &str) -> bool {
        if let Ok(row) = Row::read(line) {
            // Obtenemos llave de linea
            let mut output = String::new();
            for element in &self.get_primary_key().partition_keys {
                output.push_str(&row[element]);
            }

            self.eval_rebalance_condition(key_segment, murmur_hash64a(output.as_bytes(), SEED))
        } else {
            false
        }
    }

    /// Funcion auxiliar del rebalanceo
    /// Recibe segmento [llave minima, llave maxima] y llave de la linea,  
    ///
    ///
    /// // Ejemplo con segmento "clasico" (el segmento no atraviesa el final del anillo)
    /// let result = Table::eval_rebalance_condition(&vec![5,10],7);
    /// assert_eq!(result, true);
    ///
    ///
    /// // Ejemplo 1 con segmento que atraviesa el anillo
    /// let result = Table::eval_rebalance_condition(&vec![20,3],2);
    /// assert_eq!(result, true);
    ///
    ///
    /// // Ejemplo 2 con segmento que atraviesa el anillo
    /// let result = Table::eval_rebalance_condition(&vec![20,3],21);
    /// assert_eq!(result, true);
    ///
    ///  
    fn eval_rebalance_condition(&self, key_segment: &[u64], key: u64) -> bool {
        let min = key_segment[0];
        let max = key_segment[1];

        match min < max {
            true => key >= min && key < max,
            false => key >= min || key < max,
        }
    }

    fn exec_update(
        &self,
        query: &Update,
        node_key: u64,
        keyspace: String,
    ) -> Result<Body, TypeError> {
        let tmp_table = format!("{keyspace}/.{}", query.table);
        let mut new_f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp_table)
            .map_err(|_| TypeError::Error)?;

        // Lecto escritura en archivo temporal
        let reader = self.get_reader(keyspace.to_string(), &query.table, node_key)?;

        for (i, r_line) in reader.lines().enumerate() {
            let line = r_line.map_err(|_| TypeError::Error)?;
            if i == 0 {
                let _ = new_f.write(format!("{}\n", line).as_bytes());
            } else {
                Self::evaluate_row(&line, query, &mut new_f, &tmp_table)?;
            }
        }
        // Swap de archivos
        let original_table = format!("{keyspace}/{}", query.table);
        std::fs::rename(tmp_table, original_table).map_err(|_| TypeError::Error)?;
        Ok(Body::VoidResult())
    }

    /// Mergea tabla con la nueva data del rebalanceo
    pub fn rebalance_merge(&self, payload: String, locks: Arc<Locks>) -> Result<(), NPError> {
        let _lock = locks
            .get_crud_mutex()
            .lock()
            .map_err(|_| TypeError::Error)?;
        let mut file = match std::fs::OpenOptions::new()
            .append(true)
            .open(&self.table_name)
        {
            Ok(f) => f,
            Err(e) => {
                return Err(NPError::ServerError(e.to_string()));
            }
        };
        file.write_all(payload.as_bytes())?;
        file.flush()?;

        Ok(())
    }

    /// Rebalancear tabla
    /// Simil update, separa en archivo para este nodo y archivo para el nuevo nodo
    pub fn rebalance(&self, key_segment: &[u64], locks: Arc<Locks>) -> Result<Body, TypeError> {
        let _lock = locks
            .get_crud_mutex()
            .lock()
            .map_err(|_| TypeError::Error)?;

        // Archivo temporal de este nodo
        let tmp_table = self.get_path_for_rebalance_tmp(&self.table_name, false);
        let new_node_content_path = self.get_path_for_rebalance_tmp(&tmp_table, true);

        // Lecto escritura en archivo temporal
        let mut tmp_table_f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp_table)
            .map_err(|_| TypeError::Error)?;

        // Archivo para el nuevo nodo
        let mut new_node_content = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&new_node_content_path)
            .map_err(|_| TypeError::Error)?;

        // Archivo actual
        let read_file = std::fs::OpenOptions::new()
            .read(true)
            .open(&self.table_name)
            .map_err(|_| TypeError::InvalidTable)?;
        let reader = BufReader::new(read_file);

        let mut first = true; // Evitar header
        for r_line in reader.lines() {
            let line = r_line.map_err(|_| TypeError::Error)?;

            if first {
                // Usar write_all y manejar errores con ?
                tmp_table_f
                    .write_all(format!("{}\n", line).as_bytes())
                    .map_err(|_| TypeError::Error)?;
            } else if self.evaluate_row_for_rebalance(key_segment, &line) {
                new_node_content
                    .write_all(format!("{}\n", line).as_bytes())
                    .map_err(|_| TypeError::Error)?;
            } else {
                tmp_table_f
                    .write_all(format!("{}\n", line).as_bytes())
                    .map_err(|_| TypeError::Error)?;
            }

            first = false;
        }

        // Swap de archivos
        std::fs::rename(&tmp_table, &self.table_name).map_err(|_| TypeError::Error)?;
        Ok(Body::VoidResult())
    }

    /// Devuelve el path de los archivos para rebalancear
    /// new_node_file -> KEYSPACES/{keyspace}/..{table}
    /// !new_node_file -> KEYSPACES/{keyspace}/.{table}
    pub fn get_path_for_rebalance_tmp(&self, full_table: &str, new_node_file: bool) -> String {
        let file_parts = full_table.split("/").collect::<Vec<&str>>();
        let keyspace_dir = file_parts[0];
        let keyspace = file_parts[1];
        let table = file_parts[2];

        if new_node_file {
            if table.starts_with(".") {
                format!("{keyspace_dir}/{keyspace}/.{table}")
            } else {
                format!("{keyspace_dir}/{keyspace}/..{table}")
            }
        } else if !table.starts_with(".") {
            format!("{keyspace_dir}/{keyspace}/.{table}")
        } else {
            format!("{keyspace_dir}/{keyspace}/{table}")
        }
    }

    fn get_file_and_temp_paths(
        &self,
        query: &Delete,
        _node_key: u64,
        keyspace: String,
    ) -> (String, String) {
        let table_path = format!("{keyspace}/{}", query.table);
        //        let path = self.get_filename(table_path, &node_key);
        let temp = format!("temp_{}", &query.table).to_string();
        //        let temp_path = self.get_filename(temp, &node_key);
        //        (path, temp_path)
        (table_path, temp)
    }

    fn get_temp_and_reader(
        path: String,
        temp_path: String,
    ) -> Result<(File, BufReader<File>), TypeError> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .open(path.clone())
            .map_err(|_| TypeError::InvalidTable)?;
        let mut temp_file = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(temp_path.clone())
            .map_err(|_| TypeError::InvalidTable)?;
        let mut file_reader = BufReader::new(file);

        let mut cols_buff = String::new();

        file_reader
            .read_line(&mut cols_buff)
            .map_err(|_| TypeError::Error)?;

        temp_file
            .write(cols_buff.as_bytes())
            .map_err(|_| TypeError::Error)?;

        Ok((temp_file, file_reader))
    }

    fn exec_delete(
        &self,
        query: &Delete,
        node_key: u64,
        keyspace: String,
    ) -> Result<Body, TypeError> {
        let (path, temp_path) = self.get_file_and_temp_paths(query, node_key, keyspace);
        let (mut temp_file, file_reader) =
            Self::get_temp_and_reader(path.clone(), temp_path.clone())?;

        let mut is_first_line = true;

        for line in file_reader.lines() {
            let line = line.map_err(|_| TypeError::Error)?;
            let parsed_line = Row::read(&line)?;
            if !eval_condition(query.get_conds_exp(), &parsed_line)? {
                if !is_first_line {
                    temp_file.write(b"\n").map_err(|_| TypeError::Error)?;
                }
                temp_file
                    .write(line.as_bytes())
                    .map_err(|_| TypeError::Error)?;
                is_first_line = false;
            }
        }

        fs::rename(temp_path, path).map_err(|_| TypeError::Error)?;

        Ok(Body::VoidResult())
    }

    pub fn get_name(&self) -> String {
        self.table_name.to_string()
    }

    /// Devuelve ref a PK
    pub fn get_primary_key(&self) -> &PrimaryKey {
        self.header.get_primary_key()
    }

    fn _get_filename(&self, mut path: String, node_key: &u64) -> String {
        path.push('_');
        path.push_str(format!("_{:X}", node_key).as_str());
        path
    }

    fn _get_path(&self, query: &Insert) -> String {
        //        let mut output = query.keyspace.to_string();
        let mut output = "".to_string();
        output.push('/');
        output.push_str(&query.table.to_string());
        output
    }

    fn _get_key(&self, query: &Insert) -> u64 {
        let pk = self.get_primary_key();
        if pk.partition_keys.is_empty() {
            1
        //            murmur_hash64a(&query.as_bytes(), SEED)
        } else {
            let mut result = String::new();
            for key in &pk.partition_keys {
                if let Some(x) = query.get_value(key.to_string()) {
                    result.push_str(&x);
                }
            }
            murmur_hash64a(result.as_bytes(), SEED)
        }
    }
}

impl TableHeader {
    /// Crea tabla y formatea archivo
    pub fn new(cols: Vec<ColumnHeader>, prim_key: PrimaryKey) -> TableHeader {
        TableHeader {
            columns: cols,
            primary_key: prim_key,
        }
    }

    pub fn get_primary_key(&self) -> &PrimaryKey {
        &self.primary_key
    }
}
