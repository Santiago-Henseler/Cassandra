use crate::{
    keyspace::Keyspace,
    native_protocol::{frame_struct::Frame, nperror_enum::NPError},
    nodos::{
        locks::Locks,
        threadpool_node::{node_job::NodeJob, node_worker::NodeWorker},
    },
};
use std::{
    net::TcpStream,
    sync::{mpsc, Arc, Mutex},
};

use super::msg_type::ReceiverMsg;

#[derive(Debug)]
pub struct ThreadPoolNode {
    workers: Vec<NodeWorker>,
    sender_job_stream: Option<mpsc::Sender<ReceiverMsg>>,
}

impl ThreadPoolNode {
    /// Create a new ThreadPoolNode.
    ///
    /// The size is the number of threads in the pool.
    ///
    /// The `new` function will panic if the size is zero.
    pub fn new(size: usize) -> Result<ThreadPoolNode, NPError> {
        if size < 1 {
            return Err(NPError::ConfigError(
                "Size must be greater than 0".to_string(),
            ));
        }

        let (sender_js, receiver_js) = mpsc::channel();

        let receiver_mutex = Arc::new(Mutex::new(receiver_js));

        let mut workers = Vec::with_capacity(size);

        for _ in 0..size {
            workers.push(NodeWorker::new(
                Arc::clone(&receiver_mutex) as Arc<Mutex<mpsc::Receiver<ReceiverMsg>>>
            ));
        }

        Ok(ThreadPoolNode {
            workers,
            sender_job_stream: Some(sender_js),
        })
    }

    pub fn node_execute<F>(
        &self,
        f: F,
        stream: TcpStream,
        res_frame: Frame,
        ks: Arc<Option<Keyspace>>,
        locks: Arc<Locks>,
    ) where
        F: FnOnce(TcpStream, Frame, Arc<Option<Keyspace>>, Arc<Locks>) + 'static,
    {
        let job = NodeJob::new(Box::new(f));

        self.sender_job_stream
            .as_ref()
            .unwrap()
            .send((job, stream, res_frame, ks, locks))
            .unwrap();
    }
}

impl Drop for ThreadPoolNode {
    fn drop(&mut self) {
        drop(self.sender_job_stream.take());

        for worker in &mut self.workers {
            if let Some(thread) = worker.get_thread().take() {
                thread.join().unwrap();
            }
        }
    }
}
