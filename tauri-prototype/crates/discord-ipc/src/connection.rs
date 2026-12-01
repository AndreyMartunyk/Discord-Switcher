//! A single live connection to Discord's IPC endpoint.
//!
//! * One reader task owns the read half and dispatches frames; it never blocks on anything
//!   the rest of the program does, so responses can't be starved by slow event consumers.
//! * Every request has a timeout and cleans up after itself, so nothing hangs forever and
//!   nothing leaks if Discord never answers.
//! * When the connection dies, every in-flight request is failed immediately and a single
//!   [`Incoming::Closed`] is emitted.

use crate::codec::{encode, encode_json, Frame, FrameDecoder, Op};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{split, AsyncReadExt, AsyncWriteExt, ReadHalf, WriteHalf};
use tokio::sync::{mpsc, oneshot, Mutex as AsyncMutex};
use tokio::task::JoinHandle;
use tokio::time::timeout;

pub trait Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static {}
impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static> Io for T {}
pub type BoxIo = Box<dyn Io>;

const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, thiserror::Error)]
pub enum RpcError {
    #[error("request timed out after {0:?}")]
    Timeout(Duration),
    #[error("connection closed")]
    Closed,
    #[error("not connected to Discord")]
    NotConnected,
    #[error("Discord error {code}: {message}")]
    Discord { code: i64, message: String },
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("i/o error: {0}")]
    Io(String),
}

/// Something that arrived from Discord that was not the answer to one of our requests.
#[derive(Debug, Clone)]
pub enum Incoming {
    Event { evt: String, data: Value },
    Closed { reason: String },
}

type Reply = Result<Value, RpcError>;
type Pending = Arc<Mutex<HashMap<String, oneshot::Sender<Reply>>>>;

pub struct Connection {
    writer: Arc<AsyncMutex<WriteHalf<BoxIo>>>,
    pending: Pending,
    closed: Arc<AtomicBool>,
    next_nonce: AtomicU64,
    reader: JoinHandle<()>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    evt: Option<String>,
    #[serde(default)]
    nonce: Option<String>,
    #[serde(default)]
    data: Value,
}

impl Connection {
    /// Wraps an already-connected byte stream and starts the reader task.
    pub fn open(io: BoxIo) -> (Arc<Connection>, mpsc::UnboundedReceiver<Incoming>) {
        let (rd, wr) = split(io);
        let writer = Arc::new(AsyncMutex::new(wr));
        let pending: Pending = Arc::default();
        let closed = Arc::new(AtomicBool::new(false));
        // Unbounded on purpose: the reader must never wait for the consumer, otherwise a slow
        // consumer would delay the *responses* to its own requests (deadlock).
        let (tx, rx) = mpsc::unbounded_channel();

        let reader = tokio::spawn(reader_task(
            rd,
            writer.clone(),
            pending.clone(),
            closed.clone(),
            tx,
        ));

        let conn = Arc::new(Connection {
            writer,
            pending,
            closed,
            next_nonce: AtomicU64::new(1),
            reader,
        });
        (conn, rx)
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    async fn write_raw(&self, bytes: Vec<u8>) -> Result<(), RpcError> {
        let mut w = self.writer.lock().await;
        let res = timeout(WRITE_TIMEOUT, async {
            w.write_all(&bytes).await?;
            w.flush().await
        })
        .await;
        match res {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => Err(RpcError::Io(e.to_string())),
            Err(_) => Err(RpcError::Timeout(WRITE_TIMEOUT)),
        }
    }

    /// Sends the initial handshake. The answer arrives as a `READY` [`Incoming::Event`].
    pub async fn handshake(&self, client_id: &str) -> Result<(), RpcError> {
        let bytes = encode_json(Op::Handshake, &json!({ "v": 1, "client_id": client_id }));
        self.write_raw(bytes).await
    }

    /// Sends a command and waits for its answer, at most `wait`.
    pub async fn request(
        &self,
        cmd: &str,
        args: Value,
        evt: Option<&str>,
        wait: Duration,
    ) -> Result<Value, RpcError> {
        if self.is_closed() {
            return Err(RpcError::Closed);
        }
        let nonce = self.next_nonce.fetch_add(1, Ordering::Relaxed).to_string();
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(nonce.clone(), tx);

        // The reader may have shut down between the check above and the insert.
        if self.is_closed() {
            self.pending.lock().unwrap().remove(&nonce);
            return Err(RpcError::Closed);
        }

        let mut body = json!({ "cmd": cmd, "args": args, "nonce": nonce });
        if let Some(evt) = evt {
            body["evt"] = json!(evt);
        }
        if let Err(e) = self.write_raw(encode_json(Op::Frame, &body)).await {
            self.pending.lock().unwrap().remove(&nonce);
            return Err(e);
        }

        match timeout(wait, rx).await {
            Ok(Ok(reply)) => reply,
            Ok(Err(_)) => Err(RpcError::Closed),
            Err(_) => {
                self.pending.lock().unwrap().remove(&nonce);
                Err(RpcError::Timeout(wait))
            }
        }
    }
}

fn fail_all(pending: &Pending, err: RpcError) {
    let drained: Vec<_> = pending.lock().unwrap().drain().collect();
    for (_, tx) in drained {
        let _ = tx.send(Err(err.clone()));
    }
}

async fn reader_task(
    mut rd: ReadHalf<BoxIo>,
    writer: Arc<AsyncMutex<WriteHalf<BoxIo>>>,
    pending: Pending,
    closed: Arc<AtomicBool>,
    tx: mpsc::UnboundedSender<Incoming>,
) {
    let mut decoder = FrameDecoder::new();
    let mut chunk = vec![0u8; 16 * 1024];

    let reason: String = 'outer: loop {
        let n = match rd.read(&mut chunk).await {
            Ok(0) => break "connection closed by Discord".to_string(),
            Ok(n) => n,
            Err(e) => break format!("read error: {e}"),
        };
        decoder.push(&chunk[..n]);

        loop {
            match decoder.next_frame() {
                Ok(Some(frame)) => {
                    if let Some(reason) = handle_frame(frame, &writer, &pending, &tx).await {
                        break 'outer reason;
                    }
                }
                Ok(None) => break,
                Err(e) => break 'outer format!("protocol error: {e}"),
            }
        }
    };

    closed.store(true, Ordering::SeqCst);
    fail_all(&pending, RpcError::Closed);
    let _ = tx.send(Incoming::Closed { reason });
}

/// Returns `Some(reason)` if the connection must be closed.
async fn handle_frame(
    frame: Frame,
    writer: &Arc<AsyncMutex<WriteHalf<BoxIo>>>,
    pending: &Pending,
    tx: &mpsc::UnboundedSender<Incoming>,
) -> Option<String> {
    match frame.op {
        Op::Ping => {
            let mut w = writer.lock().await;
            let _ = timeout(WRITE_TIMEOUT, async {
                w.write_all(&encode(Op::Pong, &frame.payload)).await?;
                w.flush().await
            })
            .await;
            None
        }
        Op::Pong | Op::Handshake => None,
        Op::Close => {
            let detail = frame
                .json()
                .ok()
                .map(|v| v.to_string())
                .unwrap_or_default();
            Some(format!("Discord closed the connection {detail}"))
        }
        Op::Frame => {
            let msg: Message = match frame.json().and_then(serde_json::from_value) {
                Ok(m) => m,
                Err(e) => {
                    // One malformed message must not take the whole connection down.
                    tracing::warn!("ignoring undecodable frame: {e}");
                    return None;
                }
            };

            if let Some(nonce) = msg.nonce.as_deref() {
                let waiter = pending.lock().unwrap().remove(nonce);
                match waiter {
                    Some(tx) => {
                        let reply = if msg.evt.as_deref() == Some("ERROR") {
                            Err(RpcError::Discord {
                                code: msg.data.get("code").and_then(Value::as_i64).unwrap_or(-1),
                                message: msg
                                    .data
                                    .get("message")
                                    .and_then(Value::as_str)
                                    .unwrap_or("unknown error")
                                    .to_string(),
                            })
                        } else {
                            Ok(msg.data)
                        };
                        let _ = tx.send(reply);
                    }
                    None => tracing::debug!("reply for unknown/expired nonce {nonce}"),
                }
                return None;
            }

            match msg.evt {
                Some(evt) if evt == "ERROR" => {
                    tracing::warn!("unsolicited error from Discord: {}", msg.data);
                }
                Some(evt) => {
                    let _ = tx.send(Incoming::Event { evt, data: msg.data });
                }
                None => {}
            }
            None
        }
    }
}
