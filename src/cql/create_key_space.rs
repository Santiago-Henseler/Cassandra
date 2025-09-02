use crate::cql::query;
use crate::cql::utils_cql::get_name_keyortable;
use query::TypeError;

///
/// Estrategias de replicacion
///
#[derive(Debug, PartialEq, Clone)]
enum ReplicationStrategy {
    SimpleStrategy,
    NetworkTopologyStrategy,
}

///
/// Replicacion de la base de datos
///
#[derive(Debug, PartialEq, Clone)]
pub struct Replication {
    datacenter: String,
    replication_factor: u8,
}

impl Replication {
    ///
    /// Retorna una referencia al datacenter de la replicacion
    ///
    pub fn get_datacenter(&self) -> &str {
        &self.datacenter
    }

    ///
    /// Retorna el factor de replicacion
    ///
    pub fn get_replication_factor(&self) -> u8 {
        self.replication_factor
    }
}

///
/// La representación e implementación del comando CreateKeySpace de CQL
///
#[derive(Debug, PartialEq, Clone)]
pub struct CreateKeySpace {
    name: String,
    strategy: ReplicationStrategy,
    replication_map: Vec<Replication>,
    not_exist: bool,
    durable_writes: bool,
}

impl CreateKeySpace {
    /// Crea la representación del comando CreateKeySpace de cql
    ///
    /// Devuelve CreateKeySpace o InvalidSintax si la query no es valida
    ///
    pub fn new(query: &str) -> Result<Self, TypeError> {
        if !query.contains(" WITH REPLICATION ") {
            return Err(TypeError::InvalidSyntax);
        }
        let data: Vec<&str> = query.split('=').collect::<Vec<&str>>();
        if data.len() < 2 {
            return Err(TypeError::InvalidSyntax);
        }
        let (strategy, replication_map) = get_replication(data[1])?;
        let mut durable_writes = false;

        if data.len() == 3 {
            durable_writes = data[2].to_lowercase().contains("true");
        }

        Ok(Self {
            name: get_name_keyortable(query, 2)?,
            strategy,
            replication_map,
            not_exist: query.contains(" IF NOT EXISTS"),
            durable_writes,
        })
    }

    ///
    /// Devuelve el nombre del KeySpace
    ///
    pub fn get_name(&self) -> &str {
        &self.name
    }

    ///
    /// Retorna una referencia a un vector
    /// que representa el mapa de replicacion
    ///
    pub fn get_replication_map(&self) -> &Vec<Replication> {
        &self.replication_map
    }

    ///
    /// Retorna booleano not existe que es
    /// true cuando la query contiene IF NOT EXISTS
    ///
    pub fn get_not_exist(&self) -> bool {
        self.not_exist
    }

    ///
    /// Retorna durable_writes del keyspace
    ///
    pub fn get_durable_writes(&self) -> bool {
        self.durable_writes
    }
}

///
/// Obtiene la estrategia de replicación y un vector de los Replication
/// Si la estrategia de replicación es SimpleStrategy el Replication va a ser (replication_factor,replication_factor)
/// Devuelve error en caso de no poder obtenerlos
///
fn get_replication(data: &str) -> Result<(ReplicationStrategy, Vec<Replication>), TypeError> {
    let data_cls = data
        .replace(['{', '}', ';'], "")
        .replace("AND DURABLE_WRITES", "")
        .replace(" IF NOT EXISTS", "");
    let data_vec = data_cls.split(',').collect::<Vec<&str>>();
    if data_vec.len() < 2 {
        return Err(TypeError::InvalidSyntax);
    }

    if data_vec[0].contains("'SimpleStrategy'") {
        Ok((
            ReplicationStrategy::SimpleStrategy,
            get_replication_factor(&[data_vec[1]])?,
        ))
    } else if data_vec[0].contains("'NetworkTopologyStrategy'") {
        Ok((
            ReplicationStrategy::NetworkTopologyStrategy,
            get_replication_factor(&data_vec[1..])?,
        ))
    } else {
        Err(TypeError::InvalidSyntax)
    }
}

///
/// Crea un vector con los pares (Distrito, replication_factor)
/// Devuelve error en caso de no poder crearla
///
fn get_replication_factor(replics_vec: &[&str]) -> Result<Vec<Replication>, TypeError> {
    let mut vec: Vec<Replication> = Vec::new();

    for replica in replics_vec {
        let rep = replica.split(':').collect::<Vec<&str>>();
        if rep.len() != 2 {
            return Err(TypeError::InvalidSyntax);
        }

        let num_cls = rep[1].replace(' ', "");
        let n: u8 = num_cls
            .parse::<u8>()
            .map_err(|_| TypeError::InvalidSyntax)?;
        let name_cls = rep[0].replace(['\'', ' '], "");

        vec.push(Replication {
            datacenter: name_cls,
            replication_factor: n,
        });
    }

    Ok(vec)
}

#[test]
fn test_sintaxis() {
    let comand = String::from("CREATE KEYSPACE KeySpace1 WITH REPLICATION = {'class' : 'SimpleStrategy', 'replication_factor' : 1 };");
    let createkeyspace = CreateKeySpace::new(&comand).unwrap();

    let mut rep = Vec::new();

    rep.push(Replication {
        datacenter: "replication_factor".to_string(),
        replication_factor: 1,
    });

    assert_eq!(
        createkeyspace,
        CreateKeySpace {
            name: "KeySpace1".to_string(),
            strategy: ReplicationStrategy::SimpleStrategy,
            replication_map: rep,
            not_exist: false,
            durable_writes: false
        }
    );
}

#[test]
fn test_sintaxis2() {
    let comand = String::from("CREATE KEYSPACE KeySpace1 WITH REPLICATION = {'class' : 'NetworkTopologyStrategy', 'boston' : 2, 'seattle' : 4 , 'tokyo'   : 2  } AND DURABLE_WRITES = true ;");
    let createkeyspace = CreateKeySpace::new(&comand).unwrap();

    let mut rep = Vec::new();

    rep.push(Replication {
        datacenter: "boston".to_string(),
        replication_factor: 2,
    });

    rep.push(Replication {
        datacenter: "seattle".to_string(),
        replication_factor: 4,
    });

    rep.push(Replication {
        datacenter: "tokyo".to_string(),
        replication_factor: 2,
    });

    assert_eq!(
        createkeyspace,
        CreateKeySpace {
            name: "KeySpace1".to_string(),
            strategy: ReplicationStrategy::NetworkTopologyStrategy,
            replication_map: rep,
            not_exist: false,
            durable_writes: true
        }
    );
}
