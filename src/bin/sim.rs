use aerolineas_rusticas::simulador::simuladorf;

fn main() {
    let _ = simuladorf::init_sim(&["America", "Africa", "Asia", "Europa", "Oceania"]);
}
