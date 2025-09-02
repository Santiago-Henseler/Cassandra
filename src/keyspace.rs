use std::io::{BufRead, BufReader, Write};
use std::sync::Arc;
use std::{fs, thread};

use std::collections::HashMap;

use crate::cql::create_key_space::CreateKeySpace;
use crate::cql::query::Query;
use crate::cql::{
    create_table::CreateTable,
    query::{cql_handler, TypeError},
    select::Select,
};

use crate::native_protocol::body::Body;
use crate::native_protocol::frame_struct::Frame;
use crate::native_protocol::nperror_enum::NPError;
use crate::native_protocol::utils_native_protocol::{dispatch_response, ALL, ONE, QUORUM};

use crate::nodos::locks::Locks;
use crate::nodos::nodo::{Nodo, QUERY_PORT};

use super::table::Table;

use murmurhash64::murmur_hash64a;
use serde::{Deserialize, Serialize};

pub const SEED: u64 = 0xcafebabe;

/// Probabilidad de read repair. La probabilidad sera ESTA_CONSTANTE/256
pub const READ_REP_PROBABILITY: u8 = 255;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Keyspace {
    pub name: String,
    pub tables: HashMap<String, Table>,
    pub self_node: String,
    pub rf: u8,
}

type Responses = HashMap<i32, (Body, i32, Vec<String>)>;

impl Keyspace {
    pub fn create(query: CreateKeySpace) -> Result<(), NPError> {
        let tables = HashMap::new();
        let ip: String = Nodo::get_host_ip()?.to_string();
        let self_node = format!("{}:{}", ip, QUERY_PORT);
        let mut new_ks = Keyspace {
            name: format!("KEYSPACES/{}", query.get_name()),
            tables,
            self_node,
            rf: query.get_replication_map()[0].get_replication_factor(),
        };
        if !std::path::Path::new(&format!("KEYSPACES/{}", query.get_name())).is_dir() {
            if !std::path::Path::new(&format!("KEYSPACES/{}", query.get_name())).is_dir()
                && std::fs::create_dir(format!("KEYSPACES/{}", query.get_name())).is_err()
            {
                return Err(NPError::ServerError("Couldn't create keyspace".to_string()));
            }
            let mut info_file = fs::OpenOptions::new()
                .append(true)
                .open("KEYSPACES/info")
                .map_err(|_| NPError::ServerError("Error setting up keyspace".to_string()))?;
            serde_json::to_writer(&info_file, &new_ks)
                .map_err(|_| NPError::ServerError("Error setting up keyspace".to_string()))?;
            info_file
                .write("\n".as_bytes())
                .map_err(|_| NPError::ServerError("Error setting up keyspace".to_string()))?;
        } else if query.get_not_exist() {
            new_ks.tables = Keyspace::load_tables(query.get_name())?;
        } else {
            return Err(NPError::AlreadyExists(
                format!("Keyspace {} already exists", query.get_name()).to_string(),
            ));
        }
        Ok(())
    }

    pub fn get_keyspace(ks_name: &str) -> Result<Keyspace, NPError> {
        let info = fs::File::open("KEYSPACES/info")
            .map_err(|_| NPError::ServerError("Error setting up keyspace".to_string()))?;
        let reader = BufReader::new(info);
        for line in reader.lines() {
            let line =
                line.map_err(|_| NPError::ServerError("Error setting up keyspace".to_string()))?;
            let ks: Keyspace = serde_json::from_str(&line)
                .map_err(|_| NPError::ServerError("Error setting up keyspace".to_string()))?;
            if ks.name == ks_name {
                return Ok(ks);
            }
        }
        Err(NPError::Invalid(
            format!("Keyspace {} not found", ks_name).to_string(),
        ))
    }

    /// Carga todas las tablas existentes en el keyspace
    fn load_tables(name: &str) -> Result<HashMap<String, Table>, TypeError> {
        let mut tables: HashMap<String, Table> = HashMap::new();
        for entry in std::fs::read_dir(name).map_err(|_| TypeError::Error)? {
            let entry = entry.map_err(|_| TypeError::Error)?;

            if let Some(table_name) = entry.path().to_str() {
                let file = std::fs::File::open(entry.path()).map_err(|_| TypeError::Error)?;
                let mut buff = String::new();
                let mut reader = BufReader::new(file);
                reader.read_line(&mut buff).map_err(|_| TypeError::Error)?;

                let tabla = Table::load(table_name).map_err(|_| TypeError::Error)?;

                if let Some(path) = entry.path().to_str() {
                    tables.insert(path.to_string(), tabla);
                } else {
                    return Err(TypeError::Error);
                }
            } else {
                return Err(TypeError::InvalidTable);
            }
        }
        Ok(tables)
    }

    pub fn get_name(&self) -> &String {
        &self.name
    }

    /// Actualizo la informacion del KS
    fn update_ksinfo(&self, tables: &HashMap<String, Table>) -> Result<(), TypeError> {
        let info = fs::File::open("KEYSPACES/info").map_err(|_| TypeError::Error)?;
        let reader = BufReader::new(info);
        let mut temp_file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open("KEYSPACES/temp")
            .map_err(|_| TypeError::Error)?;
        for line in reader.lines() {
            let line = line.map_err(|_| TypeError::Error)?;
            let mut ks: Keyspace = serde_json::from_str(&line).map_err(|_| TypeError::Error)?;
            if ks.name == self.name {
                ks.tables.extend(tables.clone());
                serde_json::to_writer(&temp_file, &self).map_err(|_| TypeError::Error)?;
            } else {
                serde_json::to_writer(&temp_file, &ks).map_err(|_| TypeError::Error)?;
            }
            temp_file
                .write("\n".as_bytes())
                .map_err(|_| TypeError::Error)?;
        }
        fs::rename("KEYSPACES/temp", "KEYSPACES/info").map_err(|_| TypeError::Error)?;
        Ok(())
    }

    // Creo una nueva tabla el el ks
    pub fn create_table(&mut self, mut create_table: CreateTable) -> Result<Body, TypeError> {
        let full_name = self.get_full_table_name(&create_table.name);
        if self.tables.contains_key(&full_name) {
            if !create_table.not_exist {
                return Err(TypeError::Error);
            }
        } else {
            create_table.name = full_name;
            let tables = create_table.exec()?;
            self.tables.extend(tables.clone());
            self.update_ksinfo(&tables)?;
        }

        Ok(Body::VoidResult())
    }

    fn add_timestamp_as_col_to_query(query: &mut String) {
        if query.contains('*') {
            return;
        }
        let query_parts = query.split(')').collect::<Vec<&str>>();
        let first_part_of_query = query_parts[0];
        let last_part_of_query = query_parts[1];
        *query = format!(
            "{}, timestamp) {}",
            first_part_of_query.trim(),
            last_part_of_query
        );
    }

    fn add_rowkey_as_col_to_query(query: &mut String) {
        if query.contains('*') {
            return;
        }
        let query_parts = query.split(')').collect::<Vec<&str>>();
        let first_part_of_query = query_parts[0];
        let last_part_of_query = query_parts[1];
        *query = format!("{}, row_key) {}", first_part_of_query, last_part_of_query);
    }

    fn select_add_timestamp_and_key_as_col_to_query(query: &mut String) {
        let query_parts = query.split("FROM").collect::<Vec<&str>>();
        let contains_timestamp = query.contains("timestamp");
        let contains_key = query.contains("row_key");
        if !contains_timestamp && !contains_key {
            *query = format!(
                "{}, timestamp, row_key FROM {}",
                query_parts[0].trim(),
                query_parts[1]
            );
        } else if contains_timestamp && !contains_key {
            *query = format!("{}, row_key FROM {}", query_parts[0].trim(), query_parts[1]);
        } else if !contains_timestamp && contains_key {
            *query = format!(
                "{}, timestamp FROM {}",
                query_parts[0].trim(),
                query_parts[1]
            );
        }
    }

    /// Agrega timestamp e identificador de fila en query. El identificador de fila corresponde al query completo PREVIO agregar timestamp
    fn add_timestamp_as_value_to_query(query: &mut String, timestamp: i64) {
        let query_parts = query.split("VALUES").collect::<Vec<&str>>();
        *query = format!(
            "{} VALUES {}, {}",
            query_parts[0], query_parts[1], timestamp
        );
    }

    fn add_rowkey_as_value_to_query(query: &mut String) {
        let query_parts = query.split("VALUES").collect::<Vec<&str>>();
        let row_key = format!("{:X}", murmur_hash64a(query.as_bytes(), SEED));
        *query = format!(
            "{} VALUES {}, {}",
            query_parts[0].trim(),
            query_parts[1],
            row_key
        );
    }

    fn add_timestamp_and_rowkey(query: &mut String) {
        let timestamp_included: bool = query.contains("timestamp");
        let row_key_included: bool = query.contains("row_key");

        if query.contains("INSERT INTO") {
            if !timestamp_included {
                let timestamp = chrono::Utc::now().timestamp();
                Keyspace::add_timestamp_as_col_to_query(query);
                Keyspace::add_timestamp_as_value_to_query(query, timestamp);
            }

            if !row_key_included {
                Keyspace::add_rowkey_as_col_to_query(query);
                Keyspace::add_rowkey_as_value_to_query(query);
            }
        }
        if query.contains("SELECT") {
            Keyspace::select_add_timestamp_and_key_as_col_to_query(query);
        }
    }

    fn execute_node_query(&self, query_parse: Query, locks: Arc<Locks>) -> Result<Body, TypeError> {
        let table = self.get_full_table_name(&query_parse.get_tabla());
        let node_key = murmur_hash64a(self.self_node.as_bytes(), SEED);
        //        table.push_str(&format!("_{:X}", node_key));
        self.tables[&table].exec(
            query_parse,
            node_key,
            self.name.to_string(),
            Arc::clone(&locks),
        )
    }

    /// Ejecuto una consulta en el ks
    pub fn exec(
        &self,
        mut query: String,
        consistency: u16,
        request: &Frame,
        node_query: bool,
        locks: Arc<Locks>,
    ) -> Result<Body, TypeError> {
        Keyspace::add_timestamp_and_rowkey(&mut query);

        let query_parse = cql_handler(&query)?;

        if node_query {
            return self.execute_node_query(query_parse, Arc::clone(&locks));
        } else if !locks.get_nodes_rwlock().read().unwrap().is_empty() {
            let table = self.get_full_table_name(&query_parse.get_tabla());
            if self.tables.contains_key(&table) {
                let pk = query_parse.get_partition_keys(self.tables[&table].get_primary_key())?;
                let key = self.calc_key(&pk);
                let node_key = self.find_node_key(&key, Arc::clone(&locks));
                return self.distribute_and_respond_query(
                    node_key,
                    request,
                    (query.to_string(), query_parse),
                    consistency,
                    locks,
                    self.get_name().to_string(),
                );
            } else {
                return Err(TypeError::InvalidTable);
            }
        }
        Err(TypeError::InvalidTable)
    }

    fn exec_query(
        &self,
        query_parse: &Query,
        locks: Arc<Locks>,
        node_addr: String,
        responses: &mut HashMap<i32, (Body, i32, Vec<String>)>,
    ) -> Result<(), TypeError> {
        let table = self.get_full_table_name(&query_parse.get_tabla());
        let node_key = murmur_hash64a(self.self_node.as_bytes(), SEED);
        //        table.push_str(&format!("_{:X}", node_key));

        let response_value = self.tables[&table].exec(
            query_parse.clone(),
            node_key,
            self.name.to_string(),
            Arc::clone(&locks),
        )?;
        self.add_body_to_response_map(responses, &response_value, node_addr);
        Ok(())
    }

    fn dispatch_query(
        &self,
        query_str_arc: Arc<String>,
        node_addr_and_consistency: (String, u16),
        locks: Arc<Locks>,
        req: Arc<Frame>,
        ks_name_dispatch: String,
        threads: &mut Vec<(thread::JoinHandle<Result<Body, TypeError>>, String)>,
    ) {
        // Despachar a otros nodos
        let (node_addr, consistency) = node_addr_and_consistency;
        let query_str = Arc::clone(&query_str_arc);
        let node_addr_tmp = node_addr.to_string();

        let key = murmur_hash64a(self.self_node.as_bytes(), SEED);
        let handler: thread::JoinHandle<Result<Body, TypeError>> = thread::spawn(move || {
            dispatch_response(
                node_addr,
                &query_str,
                consistency,
                &req,
                key,
                Some(locks),
                ks_name_dispatch.as_str(),
            )
            .map_err(|_| TypeError::Error)
        });
        threads.push((handler, node_addr_tmp));
    }

    fn exec_or_dispatch(
        &self,
        node_key: u64,
        request_and_ks: (&Frame, String),
        query_parsed_and_unparsed: &(String, Query),
        consistency: u16,
        locks: Arc<Locks>,
        threads: &mut Vec<(thread::JoinHandle<Result<Body, TypeError>>, String)>,
    ) -> Result<Responses, TypeError> {
        // obtengo el address del nodo que recibe la query
        let (query, query_parse) = query_parsed_and_unparsed;
        let (request, ks_name) = request_and_ks;
        let req_arc = Arc::new(request.clone());
        let query_str_arc = Arc::new(query.to_string());
        let mut responses: HashMap<i32, (Body, i32, Vec<String>)> = HashMap::new();

        // Ejecutar si es este nodo, sino despachar
        for offset in 0..(self.rf) {
            // Calculo el nodo que le sigue en la lista
            let node_addr = self.get_rf_address(&node_key, offset as usize, Arc::clone(&locks));
            let ks_name_dispatch = ks_name.clone();
            let req = Arc::clone(&req_arc);
            //ejecuto la consulta en el nodo correspondiente
            if node_addr == self.self_node {
                self.exec_query(query_parse, Arc::clone(&locks), node_addr, &mut responses)?;
            } else {
                self.dispatch_query(
                    Arc::clone(&query_str_arc),
                    (node_addr, consistency),
                    Arc::clone(&locks),
                    Arc::clone(&req),
                    ks_name_dispatch,
                    threads,
                );
            }
        }
        Ok(responses)
    }

    fn search_for_best_response(
        &self,
        responses: &mut Responses,
        threads: Vec<(thread::JoinHandle<Result<Body, TypeError>>, String)>,
        consistency: u16,
        query_parsed_and_unparsed: &(String, Query),
        locks: Arc<Locks>,
    ) -> Result<Option<Body>, TypeError> {
        let (query, query_parse) = query_parsed_and_unparsed;
        let timestamp_included: bool = query.contains("timestamp");
        let row_key_included: bool = query.contains("row_key");
        // Itero las respuestas hasta encontrar la correcta
        for (handle, node_addr) in threads {
            let response_value: Body = handle.join().unwrap_or(Err(TypeError::Error))?;
            self.add_body_to_response_map(responses, &response_value, node_addr.to_string());

            if let Some(key) =
                self.check_enough_responses(responses, consistency, Arc::clone(&locks))
            {
                self.read_repair(
                    responses,
                    &key,
                    query_parse,
                    &query.to_string(),
                    Arc::clone(&locks),
                )?;
                if let Some((response, _, _)) = responses.get(&key) {
                    return match self.reformat_response(
                        Ok(response.clone()),
                        timestamp_included,
                        row_key_included,
                    ) {
                        Ok(b) => Ok(Some(b)),
                        Err(e) => Err(e),
                    };
                }
            }
        }
        Ok(None)
    }

    fn try_returning_best_response(
        &self,
        responses: &mut Responses,
        threads: Vec<(thread::JoinHandle<Result<Body, TypeError>>, String)>,
        consistency: u16,
        query_parsed_and_unparsed: &(String, Query),
        locks: Arc<Locks>,
    ) -> Result<Option<Body>, TypeError> {
        let (query, _) = query_parsed_and_unparsed;
        let timestamp_included: bool = query.contains("timestamp");
        let row_key_included: bool = query.contains("row_key");
        // Si consistency level es uno, devuelvo directamente
        if consistency == ONE && !responses.is_empty() {
            if let Some(key) = responses.keys().next() {
                if let Some((response, _i, _)) = responses.get(key) {
                    return match self.reformat_response(
                        Ok(response.clone()),
                        timestamp_included,
                        row_key_included,
                    ) {
                        Ok(b) => Ok(Some(b)),
                        Err(e) => Err(e),
                    };
                }
            }
        }
        self.search_for_best_response(
            responses,
            threads,
            consistency,
            query_parsed_and_unparsed,
            Arc::clone(&locks),
        )
    }

    fn respond_with_latest_data(
        &self,
        query_parsed_and_unparsed: (String, Query),
        mut responses: Responses,
        locks: Arc<Locks>,
    ) -> Result<Body, TypeError> {
        let (query, query_parse) = &query_parsed_and_unparsed;
        let timestamp_included: bool = query.contains("timestamp");
        let row_key_included: bool = query.contains("row_key");

        // Si llegamos a este punto significa que la cantidad de respuestas obtenida no fue suficiente.
        // Se debe devolver la mas reciente
        self.read_repair(&mut responses, &0, query_parse, &query.to_string(), locks)?;
        self.reformat_response(
            self.get_best_response(&mut responses),
            timestamp_included,
            row_key_included,
        )
    }

    /// Ejecuta la query distribuida segun el RF
    fn distribute_and_respond_query(
        &self,
        node_key: u64,
        request: &Frame,
        query_parsed_and_unparsed: (String, Query),
        consistency: u16,
        locks: Arc<Locks>,
        ks_name: String,
    ) -> Result<Body, TypeError> {
        // obtengo el address del nodo que recibe la query
        let mut threads = Vec::new();
        let mut responses = self.exec_or_dispatch(
            node_key,
            (request, ks_name),
            &query_parsed_and_unparsed,
            consistency,
            Arc::clone(&locks),
            &mut threads,
        )?;

        let resp_option = self.try_returning_best_response(
            &mut responses,
            threads,
            consistency,
            &query_parsed_and_unparsed,
            Arc::clone(&locks),
        )?;

        if let Some(r) = resp_option {
            return Ok(r);
        }

        self.respond_with_latest_data(query_parsed_and_unparsed, responses, Arc::clone(&locks))
    }

    // Reformatear respuesta para que se devuelva exclusivamente lo que el usuario pidio
    // Si no pidio row_key o timestamp, la respuesta no debe contenter dichos campos
    fn reformat_response(
        &self,
        body: Result<Body, TypeError>,
        timestamp_included: bool,
        row_key_included: bool,
    ) -> Result<Body, TypeError> {
        match body {
            Err(x) => Err(x),
            Ok(mut body) => {
                if !timestamp_included {
                    body = self.extract_column(body, "timestamp");
                }
                if !row_key_included {
                    body = self.extract_column(body, "row_key");
                }
                Ok(body)
            }
        }
    }

    // Devuelve mismo cuerpo sin la columna
    fn extract_column(&self, body: Body, column: &str) -> Body {
        match &body {
            Body::RowsResult { .. } => body.clone().remove_column(column),
            _ => body,
        }
    }

    fn delete_old_values(
        &self,
        body: &Body,
        earliest_body: &Body,
        query_parsed_and_unparsed: (&str, &Query),
        node_addresses: &[String],
        select: &Select,
        locks: Arc<Locks>,
    ) -> Result<(), TypeError> {
        let (query_str, query) = query_parsed_and_unparsed;
        for row in body.get_rows() {
            if let Some(row_key) = row.get("row_key") {
                if earliest_body.get_row(row_key).is_some() {
                    continue;
                }
                let query_str = self.read_repair_format_delete_query(select, query_str, row_key)?;
                self.read_repair_exec(
                    node_addresses.to_owned(),
                    query,
                    &query_str,
                    Arc::clone(&locks),
                )?;
            }
        }
        Ok(())
    }

    fn insert_new_values(
        &self,
        body: &Body,
        earliest_body: &Body,
        query_parsed_and_unparsed: (&str, &Query),
        node_addresses: &[String],
        select: &Select,
        locks: Arc<Locks>,
    ) -> Result<(), TypeError> {
        let (query_str, query) = query_parsed_and_unparsed;
        for row in earliest_body.get_rows() {
            if let Some(row_key) = row.get("row_key") {
                if body.get_row(row_key).is_some() {
                    continue;
                }
                let query_str = self.read_repair_format_insert_query(select, query_str, &row)?;
                self.read_repair_exec(
                    node_addresses.to_vec(),
                    query,
                    &query_str,
                    Arc::clone(&locks),
                )?;
            }
        }
        Ok(())
    }

    fn update_old_values(
        &self,
        earliest_body: &Body,
        key: &i32,
        response_map: &Responses,
        query_parsed_and_unparsed: (&str, &Query),
        locks: Arc<Locks>,
        select: &Select,
    ) -> Result<(), TypeError> {
        let (body, _, node_addresses) = match response_map.get(key) {
            Some((b, x, na)) => (b, x, na),
            _ => {
                return Ok(());
            }
        };

        self.delete_old_values(
            body,
            earliest_body,
            query_parsed_and_unparsed,
            node_addresses,
            select,
            Arc::clone(&locks),
        )?;

        self.insert_new_values(
            body,
            earliest_body,
            query_parsed_and_unparsed,
            node_addresses,
            select,
            Arc::clone(&locks),
        )?;

        Ok(())
    }

    /// Implementacion de read repair. Aleatoriamente se ejecutara con QUORUM o ALL
    /// Debido a que es una funcionalidad costosa, se ejecutara en solo un porcentaje de los casos
    /// Obtiene las respuestas mas recientes, compara las anteriores y envia correcion a los nodos
    /// La correccion se ejecuta eliminando las filas que no estan en el cuerpo mas reciente, y luego agregando las faltantes
    fn read_repair(
        &self,
        response_map: &mut Responses,
        _correct_key: &i32,
        query: &Query,
        query_str: &str,
        locks: Arc<Locks>,
    ) -> Result<(), TypeError> {
        if response_map.keys().len() <= 1 || rand::random::<u8>() > READ_REP_PROBABILITY - 1 {
            return Ok(());
        }
        let select = match query {
            Query::SELECT(q) => q,
            _ => return Ok(()),
        };
        let earliest_body = self.get_best_response(response_map)?;
        let correct_key = self.get_best_response_key(response_map).unwrap_or(0);
        for key in response_map.keys() {
            // Itera las llaves del mapa de respuestas, y si la llave no coincide corregir las filas con valores viejos.
            if key == &correct_key {
                continue;
            }
            self.update_old_values(
                &earliest_body,
                key,
                response_map,
                (query_str, query),
                Arc::clone(&locks),
                select,
            )?;
        }

        Ok(())
    }

    /// Funcion auxiliar de read_repair. Ejecuta el query de read repair
    fn read_repair_exec(
        &self,
        node_addresses: Vec<String>,
        general_query: &Query,
        query: &str,
        locks: Arc<Locks>,
    ) -> Result<(), TypeError> {
        let query_str_arc = Arc::new(query.to_owned());

        for node in node_addresses {
            if *node == self.self_node {
                let table = self.get_full_table_name(&general_query.get_tabla());
                let node_key = murmur_hash64a(self.self_node.as_bytes(), SEED);
                //                table.push_str(&format!("_{:X}", node_key));

                let _response_value = self.tables[&table].exec(
                    cql_handler(query)?,
                    node_key,
                    self.name.to_string(),
                    Arc::clone(&locks),
                )?;
            } else {
                let value = Arc::clone(&query_str_arc);
                let mut body_rrd: Body = Body::NodeQuery {
                    query: value.to_string(),
                    consistency: ONE,
                };

                let unparsed_body = body_rrd
                    .to_frame()
                    .map_err(|_| TypeError::ErrorReadRepairUnparsed)?;
                let req = Frame::new(0x03, 0, 0x0, 0x07, unparsed_body.len() as i32, body_rrd);
                let handler: thread::JoinHandle<Result<Body, TypeError>> =
                    thread::spawn(move || {
                        dispatch_response(node, &value, ONE, &req, 0, None, "")
                            .map_err(|_| TypeError::ErrorReadRepair)
                    });
                let _ = handler.join().unwrap_or(Err(TypeError::Error));
            }
        }

        Ok(())
    }

    /// Funcion auxiliar de read repair. Crea query para Insertar 'insert_row_key'
    fn read_repair_format_insert_query(
        &self,
        query: &Select,
        query_str: &str,
        correct_row: &HashMap<String, String>,
    ) -> Result<String, TypeError> {
        let mut columns = String::new();
        let mut values = String::new();

        let len = correct_row.keys().len();
        let mut counter = 0;
        for key in correct_row.keys() {
            if let Some(value) = correct_row.get(key) {
                columns.push_str(key);
                values.push_str(value);
            }

            counter += 1;
            if counter < len {
                columns.push_str(", ");
                values.push_str(", ");
            }
        }

        let query_parts = query_str.split("WHERE").collect::<Vec<&str>>()[1];
        for query_part in query_parts.split("AND").collect::<Vec<&str>>() {
            let query_part = query_part.split(" = ").collect::<Vec<&str>>();
            columns.push_str(&format!(", {}", query_part[0]));
            values.push_str(&format!(", {}", query_part[1]));
        }

        let read_rep_query = format!(
            "INSERT INTO {} ({}) VALUES ({})",
            &query.table, columns, values
        );

        Ok(read_rep_query)
    }

    /// Funcion auxiliar de read repair. Crea query para eliminar 'delete_row_key'
    fn read_repair_format_delete_query(
        &self,
        query: &Select,
        query_str: &str,
        delete_row_key: &String,
    ) -> Result<String, TypeError> {
        let columns = query_str.split("SELECT ").collect::<Vec<&str>>()[1].to_string();
        let columns = columns.split(" FROM").collect::<Vec<&str>>()[0].to_string();
        let columns = columns.split(", row_key").collect::<Vec<&str>>()[0].to_string();

        let mut query_condition = query_str.split("WHERE").collect::<Vec<&str>>()[1].to_string();
        query_condition.push_str(&format!(" AND row_key = {}", delete_row_key));

        let read_rep_query = format!(
            "DELETE {} FROM {} WHERE {}",
            columns, &query.table, query_condition
        );

        Ok(read_rep_query)
    }

    /// Añade respuesta a mapa de respuestas (funcion auxiliar del exec query)
    /// Reminder: llave -> hash calculado con get_response_key. Valor -> (cuerpo, contador de apariciones, nodos)
    fn add_body_to_response_map(
        &self,
        response_map: &mut HashMap<i32, (Body, i32, Vec<String>)>,
        body: &Body,
        node_addr: String,
    ) {
        // Si no hay respuesta con esta llave, se agrega al hmap. Si la hay, se actualiza el vector
        let response_key = self.get_response_key(body);
        match response_map.get(&response_key) {
            None => {
                let vec = vec![node_addr];
                response_map.insert(response_key, (body.clone(), 1, vec));
            }
            Some((body, mut counter, vec)) => {
                counter += 1;
                let mut new_vec = vec.clone();
                new_vec.push(node_addr);
                response_map.insert(response_key, (body.clone(), counter, new_vec));
            }
        };
    }

    /// Suma el total de las llaves
    fn get_response_key(&self, body: &Body) -> i32 {
        let mut result = 0;
        if let Body::RowsResult { rows, .. } = body {
            for row in rows {
                if let Some(row_key) = row.get(&"row_key".to_string()) {
                    if let Ok(num_row_key) = u64::from_str_radix(&row_key.to_ascii_lowercase(), 16)
                    {
                        result += (num_row_key >> 48) as i32;
                    }
                }
            }
        }

        result
    }

    /// Si la cantidad de respuestas es suficiente y es correcta, devuelve la llave de esa respuesta
    fn check_enough_responses(
        &self,
        responses: &HashMap<i32, (Body, i32, Vec<String>)>,
        consistency: u16,
        locks: Arc<Locks>,
    ) -> Option<i32> {
        if consistency == ONE && !responses.is_empty() {
            responses.keys().next().copied()
        } else if consistency == QUORUM {
            let keys = responses.keys();
            for key in keys {
                if let Some((_, counter, _)) = responses.get(key) {
                    if *counter as usize > locks.get_nodes_rwlock().read().unwrap().len() / 2 {
                        return Some(*key);
                    }
                }
            }
            None
        } else if consistency == ALL
            && responses.keys().len() == 1
            && responses.len() == self.rf as usize
        {
            responses.keys().next().copied()
        } else {
            None
        }
    }

    fn get_best_response(
        &self,
        responses: &mut HashMap<i32, (Body, i32, Vec<String>)>,
    ) -> Result<Body, TypeError> {
        let mut keys = responses.keys();
        let mut best = *keys.next().unwrap_or(&0);

        for key in keys {
            if let Some((_, best_counter, _)) = responses.get(&best) {
                if let Some((_, counter, _)) = responses.get(key) {
                    if best_counter < counter {
                        best = *key;
                    }
                }
            }
        }

        match responses.get(&best) {
            Some((body, _, _)) => Ok(body.clone()),
            None => Err(TypeError::ErrorReadRepairGetEarliestResponse),
        }
    }

    fn get_best_response_key(
        &self,
        responses: &mut HashMap<i32, (Body, i32, Vec<String>)>,
    ) -> Result<i32, TypeError> {
        let mut keys = responses.keys();
        let mut best = *keys.next().unwrap_or(&0);

        for key in keys {
            if let Some((_, best_counter, _)) = responses.get(&best) {
                if let Some((_, counter, _)) = responses.get(key) {
                    if best_counter < counter {
                        best = *key;
                    }
                }
            }
        }
        Ok(best)
    }

    /// Dada la llave del nodo, devuelve la direccion (ip:puerto) del nodo offset veces siguiente  
    fn get_rf_address(&self, node_key: &u64, offset: usize, locks: Arc<Locks>) -> String {
        let nodes = locks.get_nodes_rwlock().read().unwrap();
        // Ordenar llaves
        let mut keys: Vec<&u64> = nodes.values().collect();
        keys.sort();

        // Encontrar posicion de llave del nodo
        let mut counter = 0;
        while keys[counter] < node_key && counter < keys.len() {
            counter += 1;
        }

        for (addr, key) in nodes.iter() {
            if key == keys[(counter + offset) % keys.len()] {
                return addr.to_string();
            }
        }
        unreachable!()
    }

    /// Encuentra llave del nodo que debe recibir la query
    pub fn find_node_key(&self, key: &u64, locks: Arc<Locks>) -> u64 {
        let nodes = locks.get_nodes_rwlock().read().unwrap();
        let mut keys: Vec<&u64> = nodes.values().collect();
        keys.sort();
        let max_position = keys.len() - 1;
        Keyspace::binary_search(key, keys, 0, max_position)
    }

    /// Devuelve el segmento que debe enviar este nodo al nuevo como un vector [posicion inicial, posicion final]
    pub fn return_segment_for_rebalance(
        &self,
        new_node_key: &u64,
        locks: Arc<Locks>,
    ) -> Option<Vec<u64>> {
        let nodes = locks.get_nodes_rwlock().read().unwrap();
        if self.rf <= nodes.values().len() as u8 {
            let mut keys: Vec<&u64> = nodes.values().collect();
            keys.sort();

            // Encontrar posicion de llave del nodo
            let node_key = murmur_hash64a(self.self_node.as_bytes(), SEED);
            let mut counter = 0;
            while keys[counter] < &node_key && counter < keys.len() {
                counter += 1;
            }

            if keys[(counter + 1) % keys.len()] == new_node_key {
                // Si el nuevo es el siguiente, significa que el segmento principal que guardaba este nodo se partio con el nuevo nodo
                // Le tengo que enviar [nuevo_nodo, siguiente]
                Some(vec![*new_node_key, *keys[(counter + 2) % keys.len()]])
            } else {
                // Retrocede rf -1 posiciones,
                let mut passed_over_new: bool = false;
                for _ in 0..(self.rf - 1) {
                    if counter != 0 {
                        counter -= 1;
                    } else {
                        counter = keys.len() - 1;
                    }
                    passed_over_new = passed_over_new || keys[counter % keys.len()] == new_node_key;
                }

                if !passed_over_new {
                    None
                } else if counter == 0 {
                    Some(vec![*keys[keys.len() - 1], *keys[0]])
                } else {
                    Some(vec![*keys[counter - 1], *keys[counter]])
                }
            }
        } else {
            None
        }
    }

    /// Funcion que ejecuta el nuevo nodo para agregar payload a la tabla
    pub fn rebalance_merge(
        &self,
        table: String,
        payload: String,
        locks: Arc<Locks>,
    ) -> Result<(), NPError> {
        match self.tables.get(&table) {
            Some(table) => table.rebalance_merge(payload, locks),
            None => Err(NPError::Invalid("Table not exist".to_string())),
        }
    }

    /// Funcion que ejecuta el nodo existente del anillo al enterarse por gossip que hay un nodo nuevo
    /// Ejecuta filescan para el rebalanceo en todas las tablas de este keyspace  
    pub fn rebalance_filescan(
        &self,
        key_segment: &[u64],
        locks: Arc<Locks>,
    ) -> Result<(), NPError> {
        for table in self.tables.values() {
            let _ = table.rebalance(key_segment, Arc::clone(&locks))?;
        }
        Ok(())
    }

    fn binary_search(key: &u64, keys: Vec<&u64>, init_pos: usize, final_pos: usize) -> u64 {
        let _actual = (init_pos + final_pos) / 2;
        if init_pos == final_pos {
            // End of search
            *keys[final_pos]
        } else if final_pos - init_pos == 1 {
            if key > keys[final_pos] {
                *keys[final_pos]
            } else {
                *keys[init_pos]
            }
        } else if key < keys[(init_pos + final_pos) / 2] {
            Keyspace::binary_search(key, keys, 0, (init_pos + final_pos) / 2)
        } else {
            Keyspace::binary_search(key, keys, (init_pos + final_pos) / 2, final_pos)
        }
    }

    fn calc_key(&self, partition_keys: &Vec<String>) -> u64 {
        let mut output = String::new();
        for element in partition_keys {
            output.push_str(&element.to_string());
        }
        murmur_hash64a(output.as_bytes(), SEED)
    }

    fn get_full_table_name(&self, table_name: &str) -> String {
        format!("{}/{}", &self.name, table_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bsearch_normal_key() {
        let keys: Vec<&u64> = vec![&0, &2, &10, &15];
        let final_position = keys.len() - 1;
        let rt = Keyspace::binary_search(&5, keys, 0, final_position);
        assert_eq!(rt, 2);
    }

    #[test]
    fn bsearch_left_key() {
        let keys: Vec<&u64> = vec![&0, &2, &10, &15];
        let final_position = keys.len() - 1;
        let rt = Keyspace::binary_search(&0, keys, 0, final_position);
        assert_eq!(rt, 0);
    }

    #[test]
    fn bsearch_normal_key2() {
        let keys: Vec<&u64> = vec![&0, &2, &10, &15];
        let final_position = keys.len() - 1;
        let rt = Keyspace::binary_search(&11, keys, 0, final_position);
        assert_eq!(rt, 10);
    }

    #[test]
    fn bsearch_bigger_than_right() {
        let keys: Vec<&u64> = vec![&0, &2, &10, &15];
        let final_position = keys.len() - 1;
        let rt = Keyspace::binary_search(&16, keys, 0, final_position);
        assert_eq!(rt, 15);
    }
}
