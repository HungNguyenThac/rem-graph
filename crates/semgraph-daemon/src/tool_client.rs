//! One tool call on a running daemon, for short-lived callers (`semgraph
//! explore`, the prompt hook) that would otherwise open the project and load
//! the semantic model themselves. It speaks to the daemon exactly as a proxied
//! MCP session does: read the hello, `initialize`, `notifications/initialized`,
//! then one `tools/call`, and hang up.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
#[cfg(unix)]
use interprocess::local_socket::traits::Stream as _;
use serde_json::{Value, json};

use crate::proxy::{DaemonPeer, classify_daemon_hello};
use crate::session::read_daemon_hello;
use crate::transport::{Rendezvous, connect};

const CALL_ID: u64 = 2;

/// Call `tool` with `arguments` on the daemon at `socket_path` and return the
/// JSON-RPC `result` object. Fails when the daemon is another build, does not
/// answer within `timeout` (Unix; elsewhere the call waits), or answers with
/// a JSON-RPC error.
pub fn call_tool(
    socket_path: &Path,
    tool: &str,
    arguments: Value,
    timeout: Duration,
) -> Result<Value> {
    let mut stream = connect(&Rendezvous::from_socket_path(socket_path))
        .with_context(|| format!("connecting to daemon socket {}", socket_path.display()))?;
    let hello = read_daemon_hello(&mut stream)?;
    if classify_daemon_hello(&hello) != DaemonPeer::Same {
        bail!("daemon is another build: {hello}");
    }
    let frames = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                          "clientInfo": {"name": "semgraph-cli", "version": env!("CARGO_PKG_VERSION")}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": CALL_ID, "method": "tools/call",
               "params": {"name": tool, "arguments": arguments}}),
    ];
    let mut out = String::new();
    for frame in frames {
        out.push_str(&frame.to_string());
        out.push('\n');
    }
    (&stream).write_all(out.as_bytes())?;
    #[cfg(unix)]
    stream.set_recv_timeout(Some(timeout))?;
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    // The receive timeout bounds each read; the deadline bounds the whole call
    // when the daemon keeps sending frames that are not the answer.
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if std::time::Instant::now() >= deadline {
            bail!("daemon did not answer within {timeout:?}");
        }
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            bail!("daemon closed the session before answering");
        }
        let Ok(reply) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if reply.get("id").and_then(Value::as_u64) != Some(CALL_ID) {
            continue;
        }
        if let Some(error) = reply.get("error") {
            bail!("daemon answered with an error: {error}");
        }
        return reply
            .get("result")
            .cloned()
            .context("daemon reply has no result");
    }
}
