use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::sync::{Mutex, RwLock};

#[derive(Debug)]
pub struct Locks {
    crud_lock: Mutex<()>,
    hints_lock: Mutex<()>,
    nodes_lock: RwLock<HashMap<SocketAddr, u64>>,
    sch_lock: Mutex<()>,
}

impl Locks {
    pub fn new(addr: SocketAddr, key: u64) -> Locks {
        let nodes_lock = RwLock::new(HashMap::new());
        nodes_lock.write().unwrap().insert(addr, key);
        Locks {
            crud_lock: Mutex::new(()),
            hints_lock: Mutex::new(()),
            sch_lock: Mutex::new(()),
            nodes_lock,
        }
    }

    pub fn get_crud_mutex(&self) -> &Mutex<()> {
        &self.crud_lock
    }

    pub fn get_hints_mutex(&self) -> &Mutex<()> {
        &self.hints_lock
    }

    pub fn get_sch_mutex(&self) -> &Mutex<()> {
        &self.sch_lock
    }

    pub fn get_nodes_rwlock(&self) -> &RwLock<HashMap<SocketAddr, u64>> {
        &self.nodes_lock
    }

    pub fn nodes_lock_contains_key(&self, key: &SocketAddr) -> Result<bool, io::Error> {
        let nodes_read_lock = self
            .nodes_lock
            .read()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "Failed to acquire read lock"))?;
        Ok(nodes_read_lock.contains_key(key))
    }

    pub fn nodes_lock_get(&self, key: &SocketAddr) -> Result<Option<u64>, io::Error> {
        let nodes_read_lock = self
            .nodes_lock
            .read()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "Failed to acquire read lock"))?;
        Ok(nodes_read_lock.get(key).copied())
    }

    pub fn nodes_lock_insert(&self, key: SocketAddr, value: u64) -> Result<Option<u64>, io::Error> {
        let mut nodes_write_lock = self
            .nodes_lock
            .write()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "Failed to acquire write lock"))?;
        Ok(nodes_write_lock.insert(key, value))
    }

    pub fn nodes_lock_remove(&self, key: SocketAddr) -> Result<(), io::Error> {
        let mut nodes_write_lock = self
            .nodes_lock
            .write()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "Failed to acquire write lock"))?;
        nodes_write_lock.remove(&key);
        Ok(())
    }

    pub fn nodes_lock_get_addr(&self, key: u64) -> Result<SocketAddr, io::Error> {
        let nodes_read_lock = self
            .nodes_lock
            .read()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "Failed to acquire read lock"))?;

        for (addr, hkey) in nodes_read_lock.iter() {
            if &key == hkey {
                return Ok(*addr);
            }
        }
        Err(io::Error::new(io::ErrorKind::Other, "Key not found"))
    }
}
