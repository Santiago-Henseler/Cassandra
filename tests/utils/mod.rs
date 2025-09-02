pub fn contains_text(filename: &str, text: &str, node: &str) -> bool {
    // read_to_string debido a que es un archivo pequeño
    let file_in_container = format!("{node}:/cassandra/{filename}");
    let files_in_path: Vec<&str> = filename.split("/").collect();
    let tmp_file = format!("./.{}",files_in_path.last().unwrap());

    match std::process::Command::new("sudo").arg("docker").arg("cp")
        .arg(&file_in_container).arg(&tmp_file).output() {
            Err(_) => {
                println!("No pude copiar el archivo");
                false
            },
            Ok(_) => match std::fs::read_to_string(&tmp_file) {
                Err(_) => {
                    println!("No pude leerlo");
                    false
                },
                Ok(lines) => lines.contains(text)
            }
    }
}

pub fn contains_text_in_all_nodes(filename: &str, text: &str) -> bool {
    for i in 2..10 {
        let nodo = format!("172-20-10-{i}");
        if ! contains_text(filename, text, &nodo ) {
            println!("Nodo {nodo} no contiene {filename}");
            return false;
        }
    }
    true
}

pub fn contains_dir(dirname: &str, node: &str) -> bool {
    let file_in_container = format!("{node}:/cassandra/{dirname}");
    let files_in_path: Vec<&str> = dirname.split("/").collect();
    let tmp_dir = format!("./.{}",files_in_path.last().unwrap());


    println!("FILE IN CONTAINER {file_in_container}");
    println!("TMP DIR {tmp_dir}");
    match std::process::Command::new("sudo").arg("docker").arg("cp")
        .arg(&file_in_container).arg(&tmp_dir).output() {
            Err(_) => {
                println!("No pude copiar el archivo");
                false
            },
            Ok(result) => {
                let stdout_r = String::from_utf8(result.stdout).unwrap();
                let stderr_r = String::from_utf8(result.stderr).unwrap();
                let stdout = std::process::Command::new("ls").arg("-la")
                    .output().unwrap().stdout;
                let stdout = String::from_utf8(stdout).unwrap();
                println!("Lo pude descargar \n{stdout_r}\n{stderr_r}");
                println!("file ./.TESTS = {stdout}");

                std::path::Path::new(&tmp_dir).is_dir()
            }
    }
}


pub fn contains_dir_in_all_nodes(dirname: &str) -> bool {
    for i in 2..10 {
        let nodo = format!("172-20-10-{i}");
        if ! contains_dir(dirname, &nodo ) {
            println!("Nodo {nodo} no contiene dir {dirname}");
            return false;
        }
    }
    true
}