use crate::native_protocol::nperror_enum::NPError;
use std::{
    fs::File,
    io::{BufRead, BufReader},
};

#[derive(Debug)]
pub struct Config {
    node_capacity: usize,
    thread_capacity: usize,
    with_auth: bool,
    mech_name: String,
}

impl Config {
    pub fn new() -> Result<Config, NPError> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .open("src/nodos/config")?;
        let mut reader = BufReader::new(file);
        let node_capacity = Config::get_node_capacity_from_file(&mut reader)?;

        let thread_capacity = Config::get_capacity_from_file(&mut reader)?;

        let with_auth = Config::get_with_auth_from_file(&mut reader)?;

        let mech_name = Config::get_mech_name_from_file(&mut reader)?;

        Ok(Config {
            node_capacity,
            thread_capacity,
            with_auth,
            mech_name,
        })
    }

    fn get_node_capacity_from_file(reader: &mut BufReader<File>) -> Result<usize, NPError> {
        let mut ipaddres = String::new();
        reader
            .read_line(&mut ipaddres)
            .map_err(|_| NPError::ConfigError("Error processing configuration file".to_string()))?;
        Ok(ipaddres
            .replace("NODE_CAPACITY:", "")
            .trim()
            .parse::<usize>()?)
    }

    fn get_capacity_from_file(reader: &mut BufReader<File>) -> Result<usize, NPError> {
        let mut capacity = String::new();
        reader
            .read_line(&mut capacity)
            .map_err(|_| NPError::ConfigError("Error processing configuration file".to_string()))?;
        let capacity_cls = capacity.replace("THREAD_CAPACITY:", "");
        Ok(capacity_cls.trim().parse::<usize>()?)
    }

    fn get_with_auth_from_file(reader: &mut BufReader<File>) -> Result<bool, NPError> {
        let mut with_auth = String::new();
        reader
            .read_line(&mut with_auth)
            .map_err(|_| NPError::ConfigError("Error processing configuration file".to_string()))?;
        Ok(with_auth.to_lowercase().contains("true"))
    }

    fn get_mech_name_from_file(reader: &mut BufReader<File>) -> Result<String, NPError> {
        let mut mech_name = String::new();
        reader
            .read_line(&mut mech_name)
            .map_err(|_| NPError::ConfigError("Error processing configuration file".to_string()))?;
        mech_name = mech_name.replace("AUTH_MECHANISM:", "").trim().to_string();
        if !["SCRAM-SHA-256", "SCRAM-SHA-1", "PLAIN"].contains(&mech_name.as_str()) {
            return Err(NPError::ConfigError("Invalid mechanism".to_string()));
        }
        Ok(mech_name)
    }

    pub fn get_node_capacity(&self) -> usize {
        self.node_capacity
    }

    pub fn get_thread_capacity(&self) -> usize {
        self.thread_capacity
    }

    pub fn get_with_auth(&self) -> bool {
        self.with_auth
    }

    pub fn get_mech_name(&self) -> &String {
        &self.mech_name
    }
}
