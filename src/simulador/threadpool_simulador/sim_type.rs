use chrono::NaiveTime;

use crate::simulador::simulador_utils::Vuelo;

use super::simulador_job::SimuladorJob;

pub type ReceiverMsg = (SimuladorJob, Vuelo, NaiveTime, NaiveTime);
