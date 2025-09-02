use aerolineas_rusticas::nodos::nodo::QUERY_PORT;
use aerolineas_rusticas::{
    config::config_struct::Config, native_protocol::nperror_enum::NPError, nodos::nodo::Nodo,
};
use std::net::SocketAddr;

/// Funcion principal del nodo
/// Parsea archivo de configuracion y crea nodo
pub fn run_node() -> Result<(), NPError> {
    let config = Config::new()?;
    let socketaddrs: Vec<SocketAddr> = vec![SocketAddr::new(Nodo::get_host_ip()?, QUERY_PORT)];
    Nodo::new(&socketaddrs, config.get_thread_capacity())?;

    Ok(())
}

fn main() -> Result<(), NPError> {
    run_node()?;
    Ok(())
}
