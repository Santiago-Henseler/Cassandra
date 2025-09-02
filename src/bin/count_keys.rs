use std::io::Write;

fn get_keys_for_node(container_num: usize, keys: &mut [Vec<u64>]) {
    if let Ok(_stdout) = std::process::Command::new("sudo")
        .arg("docker")
        .arg("cp")
        .arg(format!(
            "172-20-10-{container_num}:/cassandra/KEYSPACES/Aviones/vuelos"
        ))
        .arg(".test.vuelos")
        .output()
    {
        if let Ok(output) = std::fs::read_to_string("./.test.vuelos") {
            let output: Vec<&str> = output.split("\n").collect();

            for line in output {
                let mut counter = 0;
                while counter < 31 && !line.contains(&format!("\"2024-11-{counter}\"")) {
                    counter += 1;
                }

                if counter < 31 {
                    keys[container_num - 2][counter] += 1;
                }
            }

            let _ = std::fs::remove_file("./.test.vuelos");
        }
    }
}

fn main() {
    println!(
        "Nota: Este binario debe utilizarse con la tabla vuelos del keyspace aviones ya cargada"
    );

    // Generar matriz
    let mut keys = vec![vec![0; 31]; 9];
    for i in 2..11 {
        get_keys_for_node(i, &mut keys);
    }

    // Imprimir encabezado
    print!("NODO         |");
    for i in 0..31 {
        if i < 10 {
            print!("   {} |", i);
        } else {
            print!("  {} |", i);
        }
    }
    println!();
    let _ = std::io::stdout().flush();

    // Imprimir contenido
    for i in 0..9 {
        if i == 8 {
            print!("172-20-10-{} |", i + 2);
        } else {
            print!("172-20-10-{}  |", i + 2);
        }
        for ii in 0..31 {
            let n = keys.get(i).unwrap().get(ii).unwrap();
            if n < &10 {
                print!("   {} |", n);
            } else if n < &100 {
                print!("  {} |", n);
            } else {
                print!(" {} |", n);
            }
        }
        println!();
        let _ = std::io::stdout().flush();
    }
}
