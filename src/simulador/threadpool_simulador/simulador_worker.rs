use std::{
    sync::{mpsc, Arc, Mutex},
    thread,
};

use super::sim_type::ReceiverMsg;

#[derive(Debug)]
pub(super) struct SimuladorWorker {
    thread: Option<thread::JoinHandle<()>>,
}

impl SimuladorWorker {
    pub fn new(receiver: Arc<Mutex<mpsc::Receiver<ReceiverMsg>>>) -> SimuladorWorker {
        let thread = thread::spawn(move || loop {
            let message = receiver.lock().unwrap().recv();

            match message {
                Ok((job, vuelo, hora_salida, hora_llegada)) => {
                    job.execute(vuelo, hora_salida, hora_llegada);
                }
                Err(_) => {
                    break;
                }
            }
        });

        SimuladorWorker {
            thread: Some(thread),
        }
    }

    pub(super) fn get_thread(&mut self) -> &mut Option<thread::JoinHandle<()>> {
        &mut self.thread
    }
}
