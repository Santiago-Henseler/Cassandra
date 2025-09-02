use std::{
    sync::{mpsc, Arc, Mutex},
    thread,
};

use super::msg_type::ReceiverMsg;
#[derive(Debug)]
pub(super) struct NodeWorker {
    thread: Option<thread::JoinHandle<()>>,
}

impl NodeWorker {
    pub fn new(receiver: Arc<Mutex<mpsc::Receiver<ReceiverMsg>>>) -> NodeWorker {
        let thread = thread::spawn(move || loop {
            let message = receiver.lock().unwrap().recv();

            match message {
                Ok((job, stream, res_frame, ks, locks)) => {
                    job.execute(stream, res_frame, ks, locks);
                }
                Err(_) => {
                    break;
                }
            }
        });

        NodeWorker {
            thread: Some(thread),
        }
    }

    pub(super) fn get_thread(&mut self) -> &mut Option<thread::JoinHandle<()>> {
        &mut self.thread
    }
}
