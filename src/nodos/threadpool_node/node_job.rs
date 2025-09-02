use std::{net::TcpStream, sync::Arc};

use crate::nodos::locks::Locks;
use crate::{keyspace::Keyspace, native_protocol::frame_struct::Frame};

pub type Job = Box<dyn FnOnce(TcpStream, Frame, Arc<Option<Keyspace>>, Arc<Locks>)>;

pub struct NodeJob {
    job: Job,
}
unsafe impl Send for NodeJob {}

impl NodeJob {
    pub fn new(j: Job) -> NodeJob {
        NodeJob { job: j }
    }

    pub fn execute(
        self,
        stream: TcpStream,
        frame_res: Frame,
        ks: Arc<Option<Keyspace>>,
        locks: Arc<Locks>,
    ) {
        (self.job)(stream, frame_res, ks, locks)
    }
}
