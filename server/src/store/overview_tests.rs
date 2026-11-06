//! Verify model/provider breakdowns against the complete persisted usage.
use super::Store;

#[tokio::test]
async fn model_breakdowns_preserve_provider_identity_totals_and_filters() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::connect(&format!(
        "sqlite://{}",
        directory.path().join("overview.db").display()
    ))
    .await
    .unwrap();
    let mut transaction = store.pool.begin().await.unwrap();
    // More calls than the desktop's recent-call limit, all with identical names.
    for (index, hash, provider, url, protocol, time) in (0..205)
        .map(|index| {
            (
                index,
                "model-a",
                Some("Provider A"),
                "https://a.example/v1/responses",
                "openai-responses",
                120_000,
            )
        })
        .chain([
            (
                205,
                "model-b",
                Some("Provider B"),
                "https://b.example/v1/messages",
                "anthropic",
                120_000,
            ),
            (
                206,
                "model-c",
                Some("Provider A"),
                "https://a.example/v1/responses",
                "openai-responses",
                180_000,
            ),
            (
                207,
                "deleted-model",
                None,
                "https://historical.example/v1/responses",
                "openai-responses",
                180_000,
            ),
            (
                208,
                "model-a",
                Some("Provider A"),
                "https://a.example/v1/responses",
                "openai-responses",
                119_999,
            ),
            (
                209,
                "model-a",
                Some("Provider A"),
                "https://a.example/v1/responses",
                "openai-responses",
                300_000,
            ),
        ])
    {
        sqlx::query(
            "INSERT INTO llm_calls (
            call_id, run_id, conversation_id, provider_call_index, model_hash,
            provider_name, provider_url, provider_type, request_type, request_url,
            model_id, display_name, status, created_at_ms, message_count, tool_count, detailed,
            input_tokens, cache_read_tokens, cache_write_tokens, output_tokens
        ) VALUES (?, 'run', 'conversation', 0, ?, ?, ?, ?, ?, ?, 'same-model', 'Same Model',
            'completed', ?, 1, 0, 0, 100, 60, 10, 20)",
        )
        .bind(format!("call-{index}"))
        .bind(hash)
        .bind(provider)
        .bind(url)
        .bind(protocol)
        .bind(protocol)
        .bind(url)
        .bind(time)
        .execute(&mut *transaction)
        .await
        .unwrap();
    }
    transaction.commit().await.unwrap();
    let overview = store
        .overview(Some(120_000), Some(300_000), None, None)
        .await
        .unwrap();
    assert_eq!(overview.metrics.llm_calls, 208);
    assert_eq!(overview.metrics.token_usage, 205 * 120 + 190 + 120 + 120);
    let buckets = &overview.token_usage_series;
    assert_eq!(buckets.len(), 3);
    assert_eq!(buckets[0].models.len(), 2);
    assert_eq!(buckets[0].total_tokens(), 205 * 120 + 190);
    let provider_b = buckets[0]
        .models
        .iter()
        .find(|model| model.model.provider_name.as_deref() == Some("Provider B"))
        .unwrap();
    assert_eq!(provider_b.total_tokens, 190);
    assert_eq!(provider_b.model.model_id, "same-model");
    let historical = buckets[1]
        .models
        .iter()
        .find(|model| model.model.provider_name.is_none())
        .unwrap();
    assert_eq!(
        historical.model.model_hash.as_deref(),
        Some("deleted-model")
    );
    assert_eq!(historical.total_tokens, 120);
    assert!(buckets[2].models.is_empty());
    assert_eq!(buckets[2].total_tokens(), 0);
    for bucket in buckets {
        assert_eq!(
            bucket.total_tokens(),
            bucket
                .models
                .iter()
                .map(|model| model.total_tokens)
                .sum::<i64>()
        );
    }
    let filtered = store
        .overview(Some(120_000), Some(300_000), Some("[\"model-b\"]"), None)
        .await
        .unwrap();
    assert_eq!(filtered.metrics.llm_calls, 1);
    assert_eq!(filtered.metrics.token_usage, 190);
    assert_eq!(filtered.token_usage_series[0].models.len(), 1);
    assert_eq!(
        filtered.token_usage_series[0].models[0]
            .model
            .provider_name
            .as_deref(),
        Some("Provider B")
    );
}
