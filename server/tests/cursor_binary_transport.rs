//! Exercises Cursor 3.29 Bidi binary payloads through the HTTP transport.
#[path = "support/fake_provider.rs"]
mod fake_provider;
#[path = "support/fixtures.rs"]
mod fixtures;

use std::{io::Write, sync::Arc, time::Duration};

use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
    Router,
};
use cursor_server::{
    api::cursor::{self, bidi},
    cursor::{
        prompting::{PromptAssets, PromptCompiler},
        protocol::{connect, proto::agent::v1 as pb, proto::aiserver::v1 as ai},
        transport::TransportRegistry,
    },
    network::NetworkClients,
    provider::{FinishReason, ModelEvent},
};
use flate2::{write::GzEncoder, Compression};
use prost::Message;
use tower::ServiceExt;

fn envelope() -> ai::BidiAppendRequest {
    ai::BidiAppendRequest {
        request_id: Some(ai::BidiRequestId {
            request_id: "binary-request".into(),
        }),
        append_seqno: 7,
        ..Default::default()
    }
}

#[test]
fn binary_payload_decodes_without_hex_or_connect_envelope() {
    // AgentClientMessage.kv_client_message { id: 1, set_blob_result: {} }.
    let request = ai::BidiAppendRequest {
        data_binary: vec![0x1a, 0x04, 0x08, 0x01, 0x1a, 0x00],
        ..envelope()
    };
    let decoded = bidi::decode(&request).unwrap();
    assert_eq!(decoded.request_id, "binary-request");
    assert_eq!(decoded.seqno, 7);
    let Some(pb::agent_client_message::Message::KvClientMessage(kv)) = decoded.message.message
    else {
        panic!("expected binary KV acknowledgement")
    };
    assert_eq!(kv.id, 1);
    assert!(matches!(
        kv.message,
        Some(pb::kv_client_message::Message::SetBlobResult(_))
    ));
}

#[test]
fn current_client_hex_encoding_decodes_to_the_same_message() {
    let binary = ai::BidiAppendRequest {
        data_binary: vec![0x3a, 0x00], // client_heartbeat {}
        ..envelope()
    };
    let hex = ai::BidiAppendRequest {
        data: "3a00".into(),
        ..envelope()
    };
    assert_eq!(
        bidi::decode(&binary).unwrap().message,
        bidi::decode(&hex).unwrap().message
    );
}

#[test]
fn binary_payload_is_authoritative_when_both_fields_are_present() {
    let request = ai::BidiAppendRequest {
        data_binary: vec![0x3a, 0x00],
        data: "not hex".into(),
        ..envelope()
    };
    assert!(matches!(
        bidi::decode(&request).unwrap().message.message,
        Some(pb::agent_client_message::Message::ClientHeartbeat(_))
    ));
}

#[test]
fn malformed_binary_is_rejected_without_retrying_the_hex_field() {
    let request = ai::BidiAppendRequest {
        data_binary: vec![0xff],
        data: "3a00".into(),
        ..envelope()
    };
    assert!(matches!(
        bidi::decode(&request),
        Err(cursor_server::Error::Decode(_))
    ));
}

#[test]
fn missing_payload_bad_hex_and_missing_request_id_remain_errors() {
    assert!(bidi::decode(&envelope())
        .err()
        .unwrap()
        .to_string()
        .contains("contains no AgentClientMessage"));
    let request = ai::BidiAppendRequest {
        data: "zz".into(),
        ..envelope()
    };
    assert!(bidi::decode(&request)
        .err()
        .unwrap()
        .to_string()
        .contains("invalid BidiAppend hex"));
    let request = ai::BidiAppendRequest {
        request_id: None,
        data_binary: vec![0x3a, 0x00],
        ..envelope()
    };
    assert!(bidi::decode(&request)
        .err()
        .unwrap()
        .to_string()
        .contains("request_id is required"));
}

async fn append(app: &Router, message: pb::AgentClientMessage, seqno: i64, gzip: bool) {
    let mut wire = ai::BidiAppendRequest {
        append_seqno: seqno,
        data_binary: message.encode_to_vec(),
        ..envelope()
    }
    .encode_to_vec();
    let mut request = Request::post("/aiserver.v1.BidiService/BidiAppend")
        .header(header::CONTENT_TYPE, "application/proto");
    if gzip {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&wire).unwrap();
        wire = encoder.finish().unwrap();
        request = request.header(header::CONTENT_ENCODING, "gzip");
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(wire)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let content_type = response.headers()[header::CONTENT_TYPE].clone();
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(content_type, "application/proto");
    assert!(
        body.is_empty(),
        "BidiAppendResponse must be bare empty protobuf"
    );
}

#[tokio::test]
async fn gzip_binary_run_and_binary_kv_acks_complete_over_run_sse() {
    let (_directory, store) = fixtures::temp_store().await;
    let model = store
        .create_model(
            &serde_json::from_value(serde_json::json!({
                "display_name": "Binary transport test",
                "type": "openai",
                "base_url": "https://example.invalid",
                "api_key": "test-key",
                "tooltip_data": "Isolated protocol regression model",
                "model_id": "test-model"
            }))
            .unwrap(),
        )
        .await
        .unwrap();
    let provider = fake_provider::FakeProvider::default();
    provider.push(vec![
        ModelEvent::Start {
            model_call_id: "binary-call".into(),
        },
        ModelEvent::TextStart,
        ModelEvent::TextDelta("binary transport works".into()),
        ModelEvent::TextEnd,
        ModelEvent::Done(FinishReason::Stop),
    ]);
    let assets =
        PromptAssets::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("prompt/cursor"))
            .unwrap();
    let registry = TransportRegistry::new(
        store.clone(),
        Arc::new(provider.clone()),
        PromptCompiler::new(assets),
    );
    let app = cursor::router(registry.clone(), NetworkClients::new(store.clone())).unwrap();
    let message = pb::AgentClientMessage {
        message: Some(pb::agent_client_message::Message::RunRequest(
            pb::AgentRunRequest {
                conversation_id: Some("binary-conversation".into()),
                requested_model: Some(pb::RequestedModel {
                    model_id: model.model_hash,
                    ..Default::default()
                }),
                action: Some(pb::ConversationAction {
                    action: Some(pb::conversation_action::Action::UserMessageAction(
                        pb::UserMessageAction {
                            user_message: Some(pb::UserMessage {
                                text: "hello".into(),
                                message_id: "binary-user".into(),
                                mode: pb::AgentMode::Agent as i32,
                                ..Default::default()
                            }),
                            ..Default::default()
                        },
                    )),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )),
    };
    append(&app, message, 0, true).await;
    let response = app
        .clone()
        .oneshot(
            Request::post("/agent.v1.AgentService/RunSSE")
                .header(header::CONTENT_TYPE, "application/connect+proto")
                .body(Body::from(
                    connect::encode_message(&pb::BidiRequestId {
                        request_id: "binary-request".into(),
                    })
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/event-stream"
    );
    let mut stream = response.into_body().into_data_stream();
    use futures_util::StreamExt;
    let mut text = String::new();
    let mut acknowledgements = 0;
    let mut turn_ended = false;
    tokio::time::timeout(Duration::from_secs(10), async {
        while let Some(chunk) = stream.next().await {
            for (flags, payload) in connect::decode_frames(&chunk.unwrap()).unwrap() {
                if flags & connect::END_STREAM_FLAG != 0 {
                    assert_eq!(payload.as_ref(), b"{}");
                    return;
                }
                let server = pb::AgentServerMessage::decode(payload).unwrap();
                match server.message {
                    Some(pb::agent_server_message::Message::KvServerMessage(kv)) => {
                        assert!(matches!(
                            kv.message,
                            Some(pb::kv_server_message::Message::SetBlobArgs(_))
                        ));
                        acknowledgements += 1;
                        append(
                            &app,
                            pb::AgentClientMessage {
                                message: Some(pb::agent_client_message::Message::KvClientMessage(
                                    pb::KvClientMessage {
                                        id: kv.id,
                                        message: Some(
                                            pb::kv_client_message::Message::SetBlobResult(
                                                pb::SetBlobResult { error: None },
                                            ),
                                        ),
                                    },
                                )),
                            },
                            acknowledgements,
                            false,
                        )
                        .await;
                    }
                    Some(pb::agent_server_message::Message::InteractionUpdate(update)) => {
                        match update.message {
                            Some(pb::interaction_update::Message::TextDelta(delta)) => {
                                text.push_str(&delta.text)
                            }
                            Some(pb::interaction_update::Message::TurnEnded(_)) => {
                                turn_ended = true
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }
        panic!("RunSSE closed before EndStream");
    })
    .await
    .unwrap();
    assert_eq!(text, "binary transport works");
    assert!(turn_ended);
    assert!(
        acknowledgements > 0,
        "checkpoint blobs must be acknowledged over BidiAppend"
    );
    assert_eq!(provider.requests().len(), 1);
    let messages = store
        .load_current_messages(&cursor_server::model::ConversationId::new(
            "binary-conversation",
        ))
        .await
        .unwrap();
    assert!(messages
        .iter()
        .any(|message| message.role == cursor_server::model::Role::Assistant));
    registry.shutdown().await;
}
