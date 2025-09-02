use chrono::NaiveTime;

use crate::simulador::simulador_utils::Vuelo;

pub type Job = Box<dyn FnOnce(Vuelo, NaiveTime, NaiveTime)>;

pub struct SimuladorJob {
    job: Job,
}
unsafe impl Send for SimuladorJob {}

impl SimuladorJob {
    pub fn new(j: Job) -> SimuladorJob {
        SimuladorJob { job: j }
    }

    pub fn execute(self, vuelo: Vuelo, hora_salida: NaiveTime, hora_llegada: NaiveTime) {
        (self.job)(vuelo, hora_salida, hora_llegada)
    }
}
