//! Encodes and decodes Connect protocol frames.
use std::io::Read;

use axum::http::HeaderMap;
use bytes::{BufMut, Bytes, BytesMut};
use flate2::read::GzDecoder;
use prost::Message;
use serde::Serialize;

use crate::{Error, Result};

pub const END_STREAM_FLAG: u8 = 0x02;
const COMPRESSED_FLAG: u8 = 0x01;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectCode {
    Canceled,
    InvalidArgument,
    NotFound,
    Unavailable,
    Internal,
}

impl ConnectCode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Canceled => "canceled",
            Self::InvalidArgument => "invalid_argument",
            Self::NotFound => "not_found",
            Self::Unavailable => "unavailable",
            Self::Internal => "internal",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConnectErrorDetail {
    #[serde(rename = "type")]
    pub type_name: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectStreamError {
    pub code: ConnectCode,
    pub message: String,
    pub details: Vec<ConnectErrorDetail>,
}

#[derive(Serialize)]
struct EndStreamResponse<'a> {
    error: WireError<'a>,
}

#[derive(Serialize)]
struct WireError<'a> {
    code: &'static str,
    #[serde(skip_serializing_if = "str::is_empty")]
    message: &'a str,
    #[serde(skip_serializing_if = "details_are_empty")]
    details: &'a [ConnectErrorDetail],
}

fn details_are_empty(details: &&[ConnectErrorDetail]) -> bool {
    details.is_empty()
}

pub fn encode_message<M: Message>(message: &M) -> Result<Bytes> {
    let len = message.encoded_len();
    let mut output = BytesMut::with_capacity(5 + len);
    output.put_u8(0);
    output.put_u32(len as u32);
    message.encode(&mut output)?;
    Ok(output.freeze())
}

pub fn encode_end_stream() -> Bytes {
    encode_end_stream_payload(b"{}")
}

pub fn encode_error_end_stream(error: &ConnectStreamError) -> Result<Bytes> {
    let payload = serde_json::to_vec(&EndStreamResponse {
        error: WireError {
            code: error.code.as_str(),
            message: &error.message,
            details: &error.details,
        },
    })?;
    Ok(encode_end_stream_payload(&payload))
}

fn encode_end_stream_payload(payload: &[u8]) -> Bytes {
    let mut output = BytesMut::with_capacity(5 + payload.len());
    output.put_u8(END_STREAM_FLAG);
    output.put_u32(payload.len() as u32);
    output.extend_from_slice(payload);
    output.freeze()
}

pub fn decode_unary<M: Message + Default>(body: &[u8]) -> Result<M> {
    if let Some((0, payload)) = single_envelope(body) {
        return Ok(M::decode(payload)?);
    }
    Ok(M::decode(body)?)
}

pub(crate) fn decode_stream_request<M: Message + Default>(
    body: &[u8],
    headers: &HeaderMap,
    max_payload_bytes: usize,
) -> Result<M> {
    let (flags, payload) = single_envelope(body)
        .ok_or_else(|| Error::Protocol("expected one Connect request envelope".into()))?;
    if flags == 0 {
        return Ok(M::decode(payload)?);
    }
    if flags != COMPRESSED_FLAG {
        return Err(Error::Protocol("invalid Connect request flags".into()));
    }
    if !headers
        .get("connect-content-encoding")
        .is_some_and(|encoding| encoding == "gzip")
    {
        return Err(Error::Protocol(
            "compressed Connect request requires gzip encoding".into(),
        ));
    }

    let mut decoded = Vec::new();
    GzDecoder::new(payload)
        .take(max_payload_bytes as u64 + 1)
        .read_to_end(&mut decoded)
        .map_err(|error| Error::Protocol(format!("invalid Connect gzip payload: {error}")))?;
    if decoded.len() > max_payload_bytes {
        return Err(Error::Protocol("Connect request payload too large".into()));
    }
    Ok(M::decode(decoded.as_slice())?)
}

fn single_envelope(body: &[u8]) -> Option<(u8, &[u8])> {
    let (&[flags, a, b, c, d], payload) = body.split_first_chunk()?;
    let length = u32::from_be_bytes([a, b, c, d]) as usize;
    (length == payload.len()).then_some((flags, payload))
}

pub fn decode_frames(mut body: &[u8]) -> Result<Vec<(u8, Bytes)>> {
    let mut frames = Vec::new();
    while !body.is_empty() {
        if body.len() < 5 {
            return Err(Error::Protocol("truncated Connect envelope".into()));
        }
        let flags = body[0];
        let length = u32::from_be_bytes([body[1], body[2], body[3], body[4]]) as usize;
        body = &body[5..];
        if body.len() < length {
            return Err(Error::Protocol("truncated Connect payload".into()));
        }
        frames.push((flags, Bytes::copy_from_slice(&body[..length])));
        body = &body[length..];
    }
    Ok(frames)
}
