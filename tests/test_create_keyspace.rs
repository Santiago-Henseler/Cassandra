mod setup;
mod utils;
use aerolineas_rusticas::user::user_struct::User;
use setup::{generate_ips, setup, test_failed, test_failed_after_childs, test_succeed};
use utils::{contains_text_in_all_nodes,contains_dir_in_all_nodes};

#[test]
fn test_create_keyspace() {
    match setup() {
        Err(_) => return test_failed("TEST CREATE KEYSPACE: Falló seteo de nodos"),
        Ok(_) => match User::start_up(generate_ips(), None) {
            Err(_) => test_failed_after_childs("TEST CREATE KEYSPACE: Fallo creacion de usuario"),
            Ok(user) => match user.send_query("CREATE KEYSPACE Tests WITH REPLICATION = {'class' : 'SimpleStrategy', 'replication_factor' : 3 } IF NOT EXISTS;", 0x0, 1) {
                Err(_) => test_failed_after_childs("TEST CREATE KEYSPACE: Fallo creacion de keyspace"),
                Ok(_) => {
                    std::thread::sleep(std::time::Duration::from_secs(20));
                    let text = format!("\"name\":\"KEYSPACES/Tests\",\"tables\":");
                    if contains_text_in_all_nodes("KEYSPACES/info",&text) && contains_dir_in_all_nodes("KEYSPACES/Tests") {
                        test_succeed()
                    } else {
                        test_failed_after_childs("TEST CREATE KEYSPACE: No se crearon todos los elementos del keyspace");
                    }
                }
            }
        }
    }
}
