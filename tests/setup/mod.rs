use aerolineas_rusticas::native_protocol::nperror_enum::NPError;
use std::io::Write;

/// Backupea archivos e inicia nodos para test
pub fn setup() -> Result<(), NPError> {
    match backup() {
        Err(_) => Err(NPError::ServerError("Error".to_string())),
        Ok(_) => match set_nodes_unauthenticated() {
            Err(_) => Err(NPError::ServerError("Error".to_string())),
            Ok(_) => match std::process::Command::new("sudo").arg("docker-compose").arg("up").arg("--build").arg("-d").output() {
                Ok(_) => {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    Ok(())
                },
                Err(_) => Err(NPError::ServerError("Error".to_string())),
            }    
        }
    }
}

/// Termina nodos del test
pub fn unsetup() {
    cleanup();
    let _ = std::process::Command::new("sudo").arg("docker-compose").arg("down").output();
}

/// Backupea archivos previo ejecuccion. Si no puede backupear entonces no hace nada
pub fn backup() -> Result<(), ()> {
    match std::fs::copy("src/nodos/config", "src/nodos/.config.bkp") {
        Err(_) => Err(()),
        Ok(_) => Ok(()),
    }
}

/// Limpieza de todo lo modificaco por test
pub fn cleanup() {
    let _ = recover();
    let _ = std::fs::remove_file("src/nodos/.config.bkp");
    let _ = std::fs::remove_file(".info");
    let _ = std::fs::remove_dir(".TESTS");
    let _ = std::fs::remove_dir(".aeropuertos");
    let _ = std::fs::remove_dir(".vuelos");
}

/// Pisa archivos backupeados con fn backup
pub fn recover() -> Result<(), ()> {
    if std::fs::copy("src/nodos/.config.bkp", "src/nodos/config").is_ok() {
        Ok(())
    } else {
        Err(())
    }
}

/// Genera puertos para tests. De 8080 a 8088
pub fn generate_ips() -> Vec<String> {
    let mut ports = Vec::new();
    for i in 2..10 {
        ports.push(format!("172.20.10.{i}"));
    }

    ports
}

fn set_nodes_unauthenticated() -> Result<(), ()> {
    match std::fs::read_to_string("src/nodos/config") {
        Err(_) => Err(()),
        Ok(mut text) => {
            text = text.replace("AUTHENTICATION: True", "AUTHENTICATION: False");
            match std::fs::OpenOptions::new()
                .write(true)
                .open("src/nodos/config")
            {
                Err(_) => Err(()),
                Ok(mut file) => match file.write(text.as_bytes()) {
                    Err(_) => Err(()),
                    Ok(_) => Ok(()),
                },
            }
        }
    }
}

pub fn test_failed_after_childs(message: &str) {
    unsetup();
    test_failed(message);
}

pub fn test_failed(message: &str) {
    println!("{}", message);
    assert_eq!(0, 1);
}

pub fn test_succeed() {
    unsetup();
    assert_eq!(0, 0);
}
