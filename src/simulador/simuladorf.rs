use std::{collections::HashMap, thread, time::Duration};

use chrono::{Local, NaiveTime};

use crate::native_protocol::{body::Body, nperror_enum::NPError};

use super::{
    simulador_utils::{norm, send_query, Vuelo, REDUCETIME},
    threadpool_simulador::threadpool_simulador_struct::ThreadPoolSimulador,
};

pub fn init_sim(continentes: &[&str]) -> Result<(), NPError> {
    let threadpool = ThreadPoolSimulador::new(8)?;
    let mut airports: Vec<HashMap<String, String>> = Vec::new();
    for continente in continentes {
        loop {
            let query = format!(
                "SELECT Nombre, Latitud, Longitud FROM aeropuertos WHERE Continente = {:?};",
                continente
            );

            let response = match send_query(query) {
                Ok(r) => r,
                Err(_) => {
                    continue;
                }
            };

            match response.get_body() {
                Body::RowsResult { rows, .. } => {
                    airports.extend(rows.to_owned());
                    break;
                }
                Body::VoidResult() => {
                    break;
                }
                _ => {
                    continue;
                }
            };
        }
    }
    let _ = airport_sim(airports, &threadpool);
    Ok(())
}

fn airport_sim(
    airports: Vec<HashMap<String, String>>,
    threadpool: &ThreadPoolSimulador,
) -> Result<(), NPError> {
    for airport_info in &airports {
        if let Some(name) = airport_info.get("Nombre") {
            let query = format!("SELECT Numero, Velocidad, Horario_salida, Horario_llegada, Destino_x, Destino_y FROM vuelos WHERE (Fecha = {:?} AND Salida = {:?});", chrono::offset::Utc::now().date_naive().to_string(), name);
            let response = match send_query(query) {
                Ok(r) => r,
                Err(_) => {
                    continue;
                }
            };
            let departure = (
                airport_info.get("Longitud").unwrap().to_string(),
                airport_info.get("Latitud").unwrap().to_string(),
            );
            match response.get_body() {
                Body::RowsResult { rows, .. } => {
                    let _ = flight_sim(rows.to_owned(), departure, threadpool);
                }
                Body::VoidResult() => (),
                _ => {
                    continue;
                }
            };
        }
    }
    Ok(())
}

fn flight_sim(
    flights: Vec<HashMap<String, String>>,
    departure: (String, String),
    threadpool: &ThreadPoolSimulador,
) -> Result<(), NPError> {
    for flight in flights {
        let hora_salida =
            NaiveTime::parse_from_str(flight.get("Horario_salida").unwrap(), "%H:%M").unwrap();
        let hora_llegada =
            NaiveTime::parse_from_str(flight.get("Horario_llegada").unwrap(), "%H:%M").unwrap();
        let destino = (
            flight.get("Destino_x").unwrap().to_string(),
            flight.get("Destino_y").unwrap().to_string(),
        );
        let salida = (departure.0.to_string(), departure.1.to_string());
        let origen: (f32, f32) = (salida.0.parse().unwrap(), salida.1.parse().unwrap());
        let destino: (f32, f32) = (destino.0.parse().unwrap(), destino.1.parse().unwrap());
        let numero: u32 = flight.get("Numero").unwrap().parse().unwrap();
        let velocidad = flight.get("Velocidad").unwrap().parse().unwrap();

        let flight = Vuelo {
            numero,
            origen,
            destino,
            velocidad,
        };

        threadpool.sim_execute(exec, flight, hora_salida, hora_llegada);
    }
    Ok(())
}

fn exec(vuelo: Vuelo, hora_salida: NaiveTime, hora_llegada: NaiveTime) {
    let (x0, y0) = vuelo.origen;
    let (x1, y1) = vuelo.destino;

    let step_x = x1 - x0;
    let step_y = y1 - y0;
    let speed = vuelo.velocidad;

    let (mut pos_x, mut pos_y) = (x0, y0);

    let now = Local::now();
    let current_time = now.time();
    if hora_salida >= current_time && current_time <= hora_llegada {
        loop {
            if norm(x1 - pos_x, y1 - pos_y) < 1.0 {
                break;
            }

            thread::sleep(Duration::from_secs(1));
            pos_x += speed * step_x / REDUCETIME;
            pos_y += speed * step_y / REDUCETIME;
            let query = format!("UPDATE vuelos SET Destino_x = '{:?}', Destino_y = '{:?}' WHERE Fecha = {:?} AND Numero = '{:?}' IF EXISTS;", pos_x, pos_y, chrono::offset::Utc::now().date_naive().to_string(),vuelo.numero);
            let _ = send_query(query);
        }
        let query = format!(
            "DELETE * FROM vuelos WHERE Fecha = {:?} AND Numero = '{:?}';",
            chrono::offset::Utc::now().date_naive().to_string(),
            vuelo.numero
        );
        let _ = send_query(query);
    }
}
