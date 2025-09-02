use aerolineas_rusticas::native_protocol::utils_native_protocol::ALL;
use aerolineas_rusticas::user::user_struct::User;
use aerolineas_rusticas::{config::config_struct::Config, native_protocol::nperror_enum::NPError};
use sasl::common::Credentials;
use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
};

// Obtiene las credenciales del usuario por consola y las devuelve
fn get_credentials() -> Credentials {
    let mut username = String::new();
    let mut password = String::new();
    print!("Ingrese su usuario\n> ");
    io::stdout().flush().unwrap();
    let _ = io::stdin().read_line(&mut username);
    print!("Ingrese su contraseña\n> ");
    io::stdout().flush().unwrap();
    let _ = io::stdin().read_line(&mut password);
    let _ = std::process::Command::new("clear").status();
    Credentials::default()
        .with_username(username.replace('\n', ""))
        .with_password(password.replace('\n', ""))
}

fn cmd_list() {
    println!("h: ver lista de comandos");
    println!("q: ingresar query");
    println!("f: ingresar archivo con queries");
    println!("c: cargar archivo csv");
    println!("exit para salir");
}

fn exec_cmd(input: &mut String, user: &mut User) -> bool {
    match input.as_str() {
        "h" => {
            cmd_list();
        }
        "q" => {
            match ask_for_query(input, user) {
                Ok(_) => {}
                Err(e) => println!("{:?}", e),
            };
        }
        "c" => {
            match ask_for_csv(input, user) {
                Ok(_) => {}
                Err(e) => println!("{:?}", e),
            };
        }
        "f" => {
            match ask_for_queries_file(input, user) {
                Ok(_) => {}
                Err(e) => println!("{:?}", e),
            };
        }
        "exit" => return false,
        _ => {
            println!("Comando inválido, puedes ver la lista de comandos presionando h");
        }
    }
    true
}

fn ask_and_wait_for_input(input: &mut String) -> io::Result<usize> {
    input.clear();
    print!("Ingrese un comando (h para ver la lista de comandos):\n> ");
    io::stdout().flush()?;
    let n = io::stdin().read_line(input)?;
    *input = input.trim().to_string();
    Ok(n)
}

fn ask_for_query(input: &mut String, user: &mut User) -> io::Result<usize> {
    input.clear();
    print!("Ingrese una query:\n> ");
    io::stdout().flush()?;
    let n = io::stdin().read_line(input)?;
    *input = input.trim().to_string();
    match user.send_query(input, 0x0, ALL) {
        Ok(r) => {
            println!("{:?}", r);
            Ok(n)
        }
        Err(e) => {
            println!("{:?}", e);
            Err(io::Error::new(io::ErrorKind::Other, e.to_string()))
        }
    }
}

fn ask_for_csv(input: &mut String, user: &mut User) -> io::Result<usize> {
    input.clear();
    print!("Ingrese el nombre de la tabla al que quiere insertar los datos:\n> ");
    io::stdout().flush()?;
    io::stdin().read_line(input)?;
    let table_name = input.trim().to_string();
    input.clear();
    print!("Ingrese la ruta al archivo csv:\n> ");
    io::stdout().flush()?;
    io::stdin().read_line(input)?;
    *input = input.trim().to_string();
    println!("Ingresando datos desde el archivo {}", input);
    let f = fs::File::open(input)?;
    let mut reader = BufReader::new(f);
    let mut cols_buf = String::new();
    reader.read_line(&mut cols_buf)?;
    for line in reader.lines() {
        let mut query = format!("INSERT INTO {table_name} ({cols_buf}) VALUES (");
        let values = line?;
        query.push_str(values.trim());
        if let Err(e) = user.send_query(&query, 0x0, 1) {
            return Err(io::Error::new(io::ErrorKind::Other, e.to_string()));
        }
    }
    Ok(0)
}

fn ask_for_queries_file(input: &mut String, user: &mut User) -> io::Result<usize> {
    input.clear();
    print!("Ingrese un archivo con queries:\n> ");
    io::stdout().flush()?;
    io::stdin().read_line(input)?;
    *input = input.trim().to_string();
    println!("Ingresando queries desde el archivo {}", input);
    let f = fs::File::open(input)?;
    let reader = BufReader::new(f);
    for line in reader.lines() {
        let query = line?;
        println!("> {}", query);
        if let Err(e) = user.send_query(&query, 0x0, 1) {
            return Err(io::Error::new(io::ErrorKind::Other, e.to_string()));
        }
    }
    Ok(0)
}

fn main() -> Result<(), NPError> {
    let ips = vec![
        "172.20.10.2".to_string(),
        "172.20.10.3".to_string(),
        "172.20.10.4".to_string(),
        "172.20.10.5".to_string(),
        "172.20.10.6".to_string(),
        "172.20.10.7".to_string(),
        "172.20.10.8".to_string(),
        "172.20.10.9".to_string(),
    ];
    let config = Config::new()?;
    println!("console: config OK ");
    let mut creds: Option<Credentials> = None;
    if config.get_with_auth() {
        creds = Some(get_credentials());
    }
    let mut user = User::start_up(ips, creds)?;
    println!("console: user start up OK ");
    let mut input = String::new();
    while input != *"exit" {
        match ask_and_wait_for_input(&mut input) {
            Ok(_) => {
                if !exec_cmd(&mut input, &mut user) {
                    break;
                }
            }
            Err(e) => {
                println!("{:?}", e);
                continue;
            }
        };
    }
    Ok(())
}
