//! Desktop counterpart of Android's `CasService`: Giac runs in a child
//! process that is killed when it overruns, and restarted on the next call.

use cas_core::{validate, CasEngine, CasError, Evaluation};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

/// Extra time for Giac to stop on its own before the process is killed.
const GRACE: Duration = Duration::from_secs(2);

#[derive(Serialize, Deserialize)]
pub struct Request {
    pub setup: Vec<String>,
    pub input: String,
    pub limit_millis: u64,
}

struct Process {
    child: Child,
    stdin: ChildStdin,
    answers: Receiver<String>,
}

pub struct IsolatedEngine {
    program: PathBuf,
    process: Option<Process>,
}

impl IsolatedEngine {
    /// `program` is the path of the `cas-worker` executable.
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self { program: program.into(), process: None }
    }

    fn start(&self) -> std::io::Result<Process> {
        let mut child = Command::new(&self.program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take().expect("piped");
        let stdout = child.stdout.take().expect("piped");
        let (tx, answers) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Process { child, stdin, answers })
    }

    fn kill(&mut self) {
        if let Some(mut p) = self.process.take() {
            let _ = p.child.kill();
            let _ = p.child.wait();
        }
    }

    pub fn process_id(&self) -> Option<u32> {
        self.process.as_ref().map(|p| p.child.id())
    }
}

impl CasEngine for IsolatedEngine {
    fn evaluate(
        &mut self,
        setup: &[String],
        input: &str,
        limit: Duration,
    ) -> Result<Evaluation, CasError> {
        let request = Request {
            setup: setup.to_vec(),
            input: validate(input)?.to_owned(),
            limit_millis: limit.as_millis() as u64,
        };
        let line = serde_json::to_string(&request).expect("always serializes");
        if self.process.is_none() {
            self.process = Some(self.start().map_err(|_| CasError::Crashed)?);
        }
        let p = self.process.as_mut().expect("just started");
        let answer = match writeln!(p.stdin, "{line}") {
            Ok(()) => p.answers.recv_timeout(limit + GRACE),
            Err(_) => Err(RecvTimeoutError::Disconnected),
        };
        match answer {
            Ok(json) => serde_json::from_str(&json).unwrap_or(Err(CasError::Crashed)),
            Err(e) => {
                self.kill();
                Err(match e {
                    RecvTimeoutError::Timeout => CasError::Timeout,
                    RecvTimeoutError::Disconnected => CasError::Crashed,
                })
            }
        }
    }
}

impl Drop for IsolatedEngine {
    fn drop(&mut self) {
        self.kill();
    }
}
