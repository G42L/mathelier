//! Reads one JSON request per line on stdin, writes one JSON result per line
//! on stdout.

use cas_core::CasEngine;
use cas_giac::GiacEngine;
use cas_worker::Request;
use std::fs::File;
use std::io::Write;
use std::os::fd::FromRawFd;
use std::time::Duration;

fn main() {
    // Giac sometimes prints to stdout. Keep the real one for our protocol and
    // send everything else to stderr.
    // SAFETY: plain descriptor calls at startup, before any other thread.
    let mut out = unsafe {
        let fd = libc::dup(1);
        assert!(fd >= 0 && libc::dup2(2, 1) >= 0, "cannot redirect stdout");
        File::from_raw_fd(fd)
    };
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let Ok(request) = serde_json::from_str::<Request>(&line) else { break };
        let limit = Duration::from_millis(request.limit_millis);
        let result = GiacEngine.evaluate(&request.setup, &request.input, limit);
        let json = serde_json::to_string(&result).expect("always serializes");
        if writeln!(out, "{json}").is_err() {
            break;
        }
    }
}
