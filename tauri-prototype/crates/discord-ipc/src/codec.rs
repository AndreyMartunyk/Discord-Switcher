//! Wire format of Discord's local IPC: `[op: u32 LE][len: u32 LE][payload: len bytes of JSON]`.
//!
//! The decoder is a streaming one: bytes may arrive split across reads *or* several
//! frames may arrive coalesced in a single read; both are handled. (The unmaintained
//! `discord-rpc` npm package drops everything after the first frame of a coalesced read.)

use serde_json::Value;

/// Upper bound for a single frame. Real frames are a few KB; this only exists so that a
/// corrupt length prefix can't make us buffer gigabytes.
pub const MAX_FRAME_LEN: usize = 8 * 1024 * 1024;

const HEADER_LEN: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Op {
    Handshake = 0,
    Frame = 1,
    Close = 2,
    Ping = 3,
    Pong = 4,
}

impl Op {
    fn from_u32(v: u32) -> Option<Op> {
        Some(match v {
            0 => Op::Handshake,
            1 => Op::Frame,
            2 => Op::Close,
            3 => Op::Ping,
            4 => Op::Pong,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub op: Op,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn json(&self) -> Result<Value, serde_json::Error> {
        serde_json::from_slice(&self.payload)
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CodecError {
    #[error("unknown opcode {0}")]
    UnknownOp(u32),
    #[error("frame length {0} exceeds the {MAX_FRAME_LEN} byte limit")]
    TooLarge(usize),
}

pub fn encode(op: Op, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    out.extend_from_slice(&(op as u32).to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

pub fn encode_json(op: Op, value: &Value) -> Vec<u8> {
    // Serializing a `Value` cannot fail (all map keys are strings).
    let payload = serde_json::to_vec(value).expect("serde_json::Value is always serializable");
    encode(op, &payload)
}

#[derive(Debug, Default)]
pub struct FrameDecoder {
    buf: Vec<u8>,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    /// Bytes buffered but not yet returned as a frame (useful for tests/diagnostics).
    pub fn buffered(&self) -> usize {
        self.buf.len()
    }

    /// Returns the next complete frame, `Ok(None)` if more bytes are needed.
    /// After an `Err` the stream is desynchronised and the connection must be dropped.
    pub fn next_frame(&mut self) -> Result<Option<Frame>, CodecError> {
        if self.buf.len() < HEADER_LEN {
            return Ok(None);
        }
        let raw_op = u32::from_le_bytes(self.buf[0..4].try_into().unwrap());
        let len = u32::from_le_bytes(self.buf[4..8].try_into().unwrap()) as usize;

        let op = Op::from_u32(raw_op).ok_or(CodecError::UnknownOp(raw_op))?;
        if len > MAX_FRAME_LEN {
            return Err(CodecError::TooLarge(len));
        }
        if self.buf.len() < HEADER_LEN + len {
            return Ok(None);
        }

        let payload = self.buf[HEADER_LEN..HEADER_LEN + len].to_vec();
        self.buf.drain(..HEADER_LEN + len);
        Ok(Some(Frame { op, payload }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn frame(n: &str) -> Vec<u8> {
        encode_json(Op::Frame, &json!({ "nonce": n }))
    }

    fn drain(dec: &mut FrameDecoder) -> Vec<String> {
        let mut out = vec![];
        while let Some(f) = dec.next_frame().unwrap() {
            out.push(f.json().unwrap()["nonce"].as_str().unwrap().to_string());
        }
        out
    }

    #[test]
    fn roundtrip() {
        let mut dec = FrameDecoder::new();
        dec.push(&frame("a"));
        assert_eq!(drain(&mut dec), ["a"]);
        assert_eq!(dec.buffered(), 0);
    }

    #[test]
    fn coalesced_frames_are_all_delivered() {
        // Regression: discord-rpc (npm) delivered only "a" here.
        let mut dec = FrameDecoder::new();
        let mut bytes = frame("a");
        bytes.extend(frame("b"));
        bytes.extend(frame("c"));
        dec.push(&bytes);
        assert_eq!(drain(&mut dec), ["a", "b", "c"]);
    }

    #[test]
    fn frame_split_at_every_byte_boundary() {
        let mut bytes = frame("first");
        bytes.extend(frame("second"));
        for split in 0..=bytes.len() {
            let mut dec = FrameDecoder::new();
            dec.push(&bytes[..split]);
            let mut got = drain(&mut dec);
            dec.push(&bytes[split..]);
            got.extend(drain(&mut dec));
            assert_eq!(got, ["first", "second"], "split at {split}");
        }
    }

    #[test]
    fn byte_by_byte() {
        let bytes = frame("x");
        let mut dec = FrameDecoder::new();
        let mut got = vec![];
        for b in &bytes {
            dec.push(std::slice::from_ref(b));
            got.extend(drain(&mut dec));
        }
        assert_eq!(got, ["x"]);
    }

    #[test]
    fn rejects_unknown_opcode() {
        let mut dec = FrameDecoder::new();
        let mut bad = 99u32.to_le_bytes().to_vec();
        bad.extend(0u32.to_le_bytes());
        dec.push(&bad);
        assert_eq!(dec.next_frame(), Err(CodecError::UnknownOp(99)));
    }

    #[test]
    fn rejects_absurd_length_without_buffering_it() {
        let mut dec = FrameDecoder::new();
        let mut bad = (Op::Frame as u32).to_le_bytes().to_vec();
        bad.extend(u32::MAX.to_le_bytes());
        dec.push(&bad);
        assert!(matches!(dec.next_frame(), Err(CodecError::TooLarge(_))));
    }

    #[test]
    fn empty_payload_frame() {
        let mut dec = FrameDecoder::new();
        dec.push(&encode(Op::Close, b""));
        let f = dec.next_frame().unwrap().unwrap();
        assert_eq!(f.op, Op::Close);
        assert!(f.payload.is_empty());
    }
}
