use std::{net::TcpStream, sync::Arc};

use crate::nodos::locks::Locks;
use crate::{keyspace::Keyspace, native_protocol::frame_struct::Frame};

use super::node_job::NodeJob;

pub type ReceiverMsg = (NodeJob, TcpStream, Frame, Arc<Option<Keyspace>>, Arc<Locks>);
