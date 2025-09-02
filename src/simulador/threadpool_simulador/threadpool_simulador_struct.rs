use chrono::NaiveTime;

use std::sync::{mpsc, Arc, Mutex};

use crate::{native_protocol::nperror_enum::NPError, simulador::simulador_utils::Vuelo};

use super::{
    sim_type::ReceiverMsg, simulador_job::SimuladorJob, simulador_worker::SimuladorWorker,
};

#[derive(Debug)]
pub struct ThreadPoolSimulador {
    workers: Vec<SimuladorWorker>,
    sender_job_stream: Option<mpsc::Sender<ReceiverMsg>>,
}

impl ThreadPoolSimulador {
    /// Create a new ThreadPoolSimulador.
    ///
    /// The size is the number of threads in the pool.
    ///
    /// The `new` function will panic if the size is zero.
    pub fn new(size: usize) -> Result<ThreadPoolSimulador, NPError> {
        if size < 1 {
            return Err(NPError::ConfigError(
                "Size must be greater than 0".to_string(),
            ));
        }

        let (sender_js, receiver_js) = mpsc::channel();

        let receiver_mutex = Arc::new(Mutex::new(receiver_js));

        let mut workers = Vec::with_capacity(size);

        for _ in 0..size {
            workers.push(SimuladorWorker::new(
                Arc::clone(&receiver_mutex) as Arc<Mutex<mpsc::Receiver<ReceiverMsg>>>
            ));
        }

        Ok(ThreadPoolSimulador {
            workers,
            sender_job_stream: Some(sender_js),
        })
    }

    pub fn sim_execute<F>(
        &self,
        f: F,
        vuelo: Vuelo,
        hora_salida: NaiveTime,
        hora_llegada: NaiveTime,
    ) where
        F: FnOnce(Vuelo, NaiveTime, NaiveTime) + 'static,
    {
        let job = SimuladorJob::new(Box::new(f));

        self.sender_job_stream
            .as_ref()
            .unwrap()
            .send((job, vuelo, hora_salida, hora_llegada))
            .unwrap();
    }
}

impl Drop for ThreadPoolSimulador {
    fn drop(&mut self) {
        drop(self.sender_job_stream.take());

        for worker in &mut self.workers {
            if let Some(thread) = worker.get_thread().take() {
                thread.join().unwrap();
            }
        }
    }
}
