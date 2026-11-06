//! Aggregate all live calls and the last thirty minute buckets in one read snapshot.
use sqlx::Row;

use super::Store;
use crate::{
    model::{ActivityBucket, ActivityCall, ActivityModel, ActivitySnapshot, CallModel},
    Result,
};

impl Store {
    pub async fn activity(&self, now: i64) -> Result<ActivitySnapshot> {
        let start = now.div_euclid(60_000) * 60_000 - 29 * 60_000;
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT
                COALESCE(SUM(status = 'running'), 0) AS running,
                COALESCE(SUM(created_at_ms >= ?), 0) AS requests_last_minute,
                COALESCE(SUM(created_at_ms >= ? AND status = 'completed'), 0) AS completed,
                COALESCE(SUM(created_at_ms >= ? AND status NOT IN ('running', 'completed')), 0) AS failed,
                COALESCE(SUM(CASE WHEN created_at_ms >= ? THEN MAX(0, COALESCE(output_tokens, 0)) ELSE 0 END), 0) AS output_tokens
             FROM llm_calls WHERE created_at_ms <= ? AND (created_at_ms >= ? OR status = 'running')",
        )
        .bind(now - 60_000).bind(start).bind(start).bind(start).bind(now).bind(start)
        .fetch_one(&mut *tx).await?;
        let rows = sqlx::query(
            "SELECT (created_at_ms / 60000) * 60000 AS start_ms, COUNT(*) AS requests
             FROM llm_calls WHERE created_at_ms >= ? AND created_at_ms <= ?
             GROUP BY start_ms",
        )
        .bind(start)
        .bind(now)
        .fetch_all(&mut *tx)
        .await?;
        let mut buckets: Vec<_> = (0..30)
            .map(|index| ActivityBucket {
                start_ms: start + index * 60_000,
                requests: 0,
            })
            .collect();
        for row in rows {
            let bucket_start: i64 = row.try_get("start_ms")?;
            if let Some(bucket) = buckets.get_mut(((bucket_start - start) / 60_000) as usize) {
                bucket.requests = row.try_get("requests")?;
            }
        }
        let models = sqlx::query(
            "SELECT model_hash, model_id, MAX(display_name) AS display_name, provider_name, provider_url,
                SUM(status = 'running') AS running,
                SUM(created_at_ms >= ?) AS requests
             FROM llm_calls WHERE created_at_ms <= ? AND (created_at_ms >= ? OR status = 'running')
             GROUP BY model_hash, model_id, provider_name, provider_url
             ORDER BY running DESC, requests DESC, display_name ASC, provider_url ASC",
        )
        .bind(start)
        .bind(now)
        .bind(start)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|row| {
            Ok(ActivityModel {
                model: CallModel {
                    model_hash: row.try_get("model_hash")?,
                    model_id: row.try_get("model_id")?,
                    display_name: row.try_get("display_name")?,
                    provider_name: row.try_get("provider_name")?,
                    provider_url: row.try_get("provider_url")?,
                },
                running: row.try_get("running")?,
                requests: row.try_get("requests")?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
        let recent_calls = sqlx::query(
            "SELECT call_id, model_hash, model_id, display_name, provider_name, provider_url,
                status, created_at_ms, duration_ms, output_tokens
             FROM llm_calls WHERE created_at_ms <= ? AND (created_at_ms >= ? OR status = 'running')
             ORDER BY (status = 'running') DESC, created_at_ms DESC, call_id DESC LIMIT 8",
        )
        .bind(now)
        .bind(start)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|row| {
            Ok(ActivityCall {
                call_id: row.try_get("call_id")?,
                model: CallModel {
                    model_hash: row.try_get("model_hash")?,
                    model_id: row.try_get("model_id")?,
                    display_name: row.try_get("display_name")?,
                    provider_name: row.try_get("provider_name")?,
                    provider_url: row.try_get("provider_url")?,
                },
                status: row.try_get("status")?,
                created_at_ms: row.try_get("created_at_ms")?,
                duration_ms: row.try_get("duration_ms")?,
                output_tokens: row.try_get("output_tokens")?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
        tx.commit().await?;
        Ok(ActivitySnapshot {
            sampled_at_ms: now,
            window_start_ms: start,
            running: row.try_get("running")?,
            requests_last_minute: row.try_get("requests_last_minute")?,
            completed: row.try_get("completed")?,
            failed: row.try_get("failed")?,
            output_tokens: row.try_get("output_tokens")?,
            buckets,
            models,
            recent_calls,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn insert(store: &Store, id: &str, time: i64, status: &str, tokens: Option<i64>) {
        sqlx::query(
            "INSERT INTO llm_calls (call_id, run_id, conversation_id, provider_call_index,
                provider_type, provider_url, request_type, request_url, model_id, display_name,
                status, created_at_ms, output_tokens, message_count, tool_count, detailed)
             VALUES (?, 'run', 'conversation', 0, 'plugin', 'plugin://test', 'plugin',
                'plugin://test', 'test-model', 'Test model', ?, ?, ?, 0, 0, 0)",
        )
        .bind(id)
        .bind(status)
        .bind(time)
        .bind(tokens)
        .execute(&store.pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn activity_counts_all_running_calls_and_respects_time_boundaries() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::connect(&format!(
            "sqlite://{}",
            directory.path().join("activity.db").display()
        ))
        .await
        .unwrap();
        let now = 1_800_000_030_000;
        let empty = store.activity(now).await.unwrap();
        assert_eq!(empty.running, 0);
        assert_eq!(empty.output_tokens, 0);
        assert_eq!(empty.buckets.len(), 30);
        assert!(empty.models.is_empty());
        assert!(empty.recent_calls.is_empty());
        let start = empty.window_start_ms;

        // Old long-running calls must survive both the time window and the UI list limit.
        for index in 0..205 {
            insert(
                &store,
                &format!("old-{index}"),
                start - 1,
                "running",
                Some(100),
            )
            .await;
        }
        insert(&store, "boundary", start, "completed", Some(10)).await;
        insert(&store, "minute", now - 60_000, "completed", Some(20)).await;
        insert(&store, "before-minute", now - 60_001, "failed", None).await;
        insert(&store, "current", now, "running", Some(5)).await;
        insert(&store, "outside", start - 1, "completed", Some(999)).await;
        insert(&store, "future", now + 1, "running", Some(999)).await;

        let snapshot = store.activity(now).await.unwrap();
        assert_eq!(snapshot.running, 206);
        assert_eq!(snapshot.requests_last_minute, 2);
        assert_eq!(snapshot.completed, 2);
        assert_eq!(snapshot.failed, 1);
        assert_eq!(snapshot.output_tokens, 35);
        assert_eq!(
            snapshot
                .buckets
                .iter()
                .map(|bucket| bucket.requests)
                .sum::<i64>(),
            4
        );
        assert_eq!(snapshot.buckets[0].requests, 1);
        assert_eq!(snapshot.models[0].running, 206);
        assert_eq!(snapshot.models[0].requests, 4);
        assert_eq!(snapshot.recent_calls.len(), 8);
        assert_eq!(snapshot.recent_calls[0].call_id, "current");
        assert!(snapshot
            .recent_calls
            .iter()
            .all(|call| call.status == "running"));

        // Same model name at seven other providers must retain all identities;
        // provider shares cannot be calculated from a truncated top-six result.
        for index in 0..7 {
            let id = format!("provider-{index}");
            insert(&store, &id, now, "running", Some(1)).await;
            sqlx::query(
                "UPDATE llm_calls SET provider_name = ?, provider_url = ? WHERE call_id = ?",
            )
            .bind(format!("Provider {index}"))
            .bind(format!("https://provider-{index}.example/v1/responses"))
            .bind(id)
            .execute(&store.pool)
            .await
            .unwrap();
        }
        let snapshot = store.activity(now).await.unwrap();
        assert_eq!(snapshot.models.len(), 8);
        assert_eq!(
            snapshot
                .models
                .iter()
                .map(|model| model.requests)
                .sum::<i64>(),
            11
        );
        let provider = snapshot
            .models
            .iter()
            .find(|model| model.model.provider_name.as_deref() == Some("Provider 6"))
            .unwrap();
        assert_eq!(provider.requests, 1);
        assert_eq!(provider.running, 1);
        assert_eq!(provider.model.model_id, "test-model");
        let call = snapshot
            .recent_calls
            .iter()
            .find(|call| call.call_id == "provider-6")
            .unwrap();
        assert_eq!(call.model.provider_name.as_deref(), Some("Provider 6"));
        assert_eq!(
            call.model.provider_url,
            "https://provider-6.example/v1/responses"
        );
    }
}
