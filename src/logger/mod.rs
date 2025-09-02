use std::fmt::Display;
use std::io::Write;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

pub struct Logger {
    sender: Sender<LoggerMessage>,
    receiver: Receiver<LoggerMessage>,
    outputs: Vec<Box<dyn Write + Send>>,
}

#[derive(Debug)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

impl Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Severity::Info => write!(f, "INFO"),
            Severity::Warning => write!(f, "WARNING"),
            Severity::Error => write!(f, "ERROR"),
        }
    }
}

#[derive(Debug)]
pub struct LoggerMessage {
    pub severity: Severity,
    pub message: String,
}

impl Default for Logger {
    fn default() -> Self {
        Self::new()
    }
}

impl Logger {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            sender: tx,
            receiver: rx,
            outputs: Vec::new(),
        }
    }

    pub fn get_sender(&self) -> Sender<LoggerMessage> {
        mpsc::Sender::clone(&self.sender)
    }

    pub fn add_output(&mut self, output: Box<dyn Write + Send>) {
        self.outputs.push(output);
    }

    pub fn write_to_outputs(self, content: String) {
        for mut output in self.outputs {
            let _ = writeln!(output, "{}", content);
        }
    }

    pub fn start(self) -> JoinHandle<()> {
        let mut outputs = self.outputs;

        thread::spawn(move || {
            for received in self.receiver {
                for output in &mut outputs {
                    let _ = writeln!(output, "[{}]: {}", received.severity, received.message);
                }
            }
        })
    }
}
