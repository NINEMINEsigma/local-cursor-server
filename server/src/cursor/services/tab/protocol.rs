//! Tab's wire subset and Connect response framing.
use axum::{
    body::Body,
    http::{header, HeaderValue, Response},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use bytes::Bytes;
use prost::Message;

use crate::{
    cursor::protocol::connect::{self, ConnectCode, ConnectErrorDetail, ConnectStreamError},
    Error, Result,
};

include!(concat!(env!("OUT_DIR"), "/cursor.tab.v1.rs"));

pub fn unary(message: &impl Message) -> Response<Body> {
    response(Body::from(message.encode_to_vec()), "application/proto")
}

pub fn response(body: Body, content_type: &'static str) -> Response<Body> {
    let mut response = Response::new(body);
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub fn failure(error: &Error) -> Result<Bytes> {
    tracing::warn!(%error, "built-in TAB request failed");
    connect::encode_error_end_stream(&ConnectStreamError {
        code: if matches!(error, Error::Cancelled) {
            ConnectCode::Canceled
        } else {
            ConnectCode::Unavailable
        },
        message: error.to_string(),
        details: Vec::new(),
    })
}

pub fn missing_file() -> Response<Body> {
    // Cursor explicitly recognizes ErrorDetails.FILE_NOT_FOUND and retries with
    // the full document, including after switching from an external Tab server.
    let end = connect::encode_error_end_stream(&ConnectStreamError {
        code: ConnectCode::NotFound,
        message: "TAB file version is unavailable; resend the full document".into(),
        details: vec![ConnectErrorDetail {
            type_name: "aiserver.v1.ErrorDetails".into(),
            value: STANDARD.encode([0x08, 33]),
        }],
    })
    .expect("serializing a fixed Connect error");
    response(Body::from(end), "application/connect+proto")
}
