//! Row accounting, on-disk byte accounting, cleanup, and explicit space reclamation
//! for disposable observability data.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sqlx::{Row, SqliteConnection};

use crate::{Error, Result};

use super::Store;

/// SQLite primary result codes meaning "locked by another connection".
/// Extended codes keep the primary code in the low byte.
const SQLITE_BUSY: i32 = 5;
const SQLITE_LOCKED: i32 = 6;

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct StatisticsStorage {
    /// `llm_calls` 行数。
    pub call_count: i64,
    /// `cursor_run_traces` 行数。
    pub trace_count: i64,
    /// 主数据库文件在磁盘上的实际字节数;不包含 WAL,内存库为 0。
    pub database_bytes: u64,
    /// SQLite 逻辑页数乘以页大小（含空闲页）,不等于实际文件字节数。
    pub logical_database_bytes: u64,
    /// 主库 WAL 边车文件(`<db>-wal`)在磁盘上的实际字节数。
    /// 非 WAL 日志模式或 `:memory:` 数据库时为 0。
    pub wal_bytes: u64,
    /// 可复用空闲页字节数:`PRAGMA freelist_count * PRAGMA page_size`。
    /// 这是空闲页估算,实际 VACUUM 回收量也受页内碎片和 WAL 合并影响。
    pub reclaimable_bytes: u64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum StatisticsStorageScope {
    #[default]
    Details,
    All,
}

impl Store {
    pub async fn statistics_storage(&self) -> Result<StatisticsStorage> {
        let (call_count, trace_count) = sqlx::query_as::<_, (i64, i64)>(
            "SELECT (SELECT COUNT(*) FROM llm_calls), (SELECT COUNT(*) FROM cursor_run_traces)",
        )
        .fetch_one(&self.pool)
        .await?;

        let page_size: i64 = sqlx::query_scalar("PRAGMA page_size")
            .fetch_one(&self.pool)
            .await?;
        let page_count: i64 = sqlx::query_scalar("PRAGMA page_count")
            .fetch_one(&self.pool)
            .await?;
        let freelist_count: i64 = sqlx::query_scalar("PRAGMA freelist_count")
            .fetch_one(&self.pool)
            .await?;
        // 真实主库路径来自 SQLite 自身;`:memory:` 数据库此处为空串。
        let database_path: String =
            sqlx::query_scalar("SELECT file FROM pragma_database_list WHERE name = 'main'")
                .fetch_one(&self.pool)
                .await?;

        let page_size = page_size.max(0) as u64;
        Ok(StatisticsStorage {
            call_count,
            trace_count,
            database_bytes: database_file_bytes(&database_path).await?,
            logical_database_bytes: page_count.max(0) as u64 * page_size,
            wal_bytes: wal_file_bytes(&database_path).await?,
            reclaimable_bytes: freelist_count.max(0) as u64 * page_size,
        })
    }

    pub async fn clear_statistics_storage(&self) -> Result<StatisticsStorage> {
        let _write = self.writes.lock().await;
        let mut transaction = self.pool.begin().await?;
        Self::clear_detail_storage_tx(&mut transaction).await?;
        transaction.commit().await?;
        self.statistics_storage().await
    }

    pub async fn clear_all_statistics_storage(&self) -> Result<StatisticsStorage> {
        let _write = self.writes.lock().await;
        let mut transaction = self.pool.begin().await?;
        Self::clear_trace_artifacts_tx(&mut transaction).await?;
        sqlx::query("DELETE FROM llm_calls")
            .execute(&mut *transaction)
            .await?;
        sqlx::query("DELETE FROM cursor_run_traces")
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        self.statistics_storage().await
    }

    /// 显式把统计数据的空闲空间归还给文件系统。
    ///
    /// 在现有 `writes` 锁下运行,保证本进程没有其它写事务并发:
    /// 1. `PRAGMA wal_checkpoint(TRUNCATE)` 把 WAL 合并回主库并截断 WAL;
    /// 2. `VACUUM` 重写主库,释放 `freelist_count` 统计的空闲页(不能在事务内执行);
    /// 3. 再次 `PRAGMA wal_checkpoint(TRUNCATE)` 截断 VACUUM 期间重新写入的 WAL。
    ///
    /// checkpoint/VACUUM/checkpoint 全部在同一条 pool 连接上完成,避免其它连接
    /// 持有快照导致 VACUUM 失败。数据库被其它连接占用时返回明确错误,绝不静默跳过。
    /// 本方法只回收空间,不删除任何模型、会话或配置,也不在已有 DELETE 接口上隐式触发。
    pub async fn compact_statistics_storage(&self) -> Result<StatisticsStorage> {
        let _write = self.writes.lock().await;
        let mut connection = self.pool.acquire().await?;
        let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&mut *connection)
            .await?;
        // `:memory:` 等非 WAL 数据库没有边车文件,跳过 checkpoint。
        let wal = journal_mode.eq_ignore_ascii_case("wal");
        if wal {
            wal_checkpoint_truncate(&mut connection).await?;
        }
        sqlx::query("VACUUM")
            .execute(&mut *connection)
            .await
            .map_err(|error| compaction_error("VACUUM", error))?;
        if wal {
            wal_checkpoint_truncate(&mut connection).await?;
        }
        drop(connection);
        self.statistics_storage().await
    }

    async fn clear_detail_storage_tx(
        transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    ) -> Result<()> {
        sqlx::query("DELETE FROM llm_call_requests")
            .execute(&mut **transaction)
            .await?;
        sqlx::query("DELETE FROM llm_call_response_chunks")
            .execute(&mut **transaction)
            .await?;
        Self::clear_trace_artifacts_tx(transaction).await
    }

    async fn clear_trace_artifacts_tx(
        transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    ) -> Result<()> {
        sqlx::query(
            "CREATE TEMP TABLE IF NOT EXISTS clear_statistics_blob_ids(
                blob_id BLOB PRIMARY KEY
             )",
        )
        .execute(&mut **transaction)
        .await?;
        sqlx::query("DELETE FROM clear_statistics_blob_ids")
            .execute(&mut **transaction)
            .await?;
        sqlx::query(
            "INSERT OR IGNORE INTO clear_statistics_blob_ids(blob_id)
             SELECT blob_id FROM cursor_run_trace_artifacts",
        )
        .execute(&mut **transaction)
        .await?;
        sqlx::query("DELETE FROM cursor_run_trace_artifacts")
            .execute(&mut **transaction)
            .await?;
        sqlx::query(
            "DELETE FROM blobs
             WHERE blob_id IN (SELECT blob_id FROM clear_statistics_blob_ids)
               AND NOT EXISTS (
                   SELECT 1 FROM cursor_run_trace_artifacts a WHERE a.blob_id = blobs.blob_id
               )
               AND NOT EXISTS (
                   SELECT 1 FROM blob_edges e
                   WHERE e.parent_blob_id = blobs.blob_id OR e.child_blob_id = blobs.blob_id
               )",
        )
        .execute(&mut **transaction)
        .await?;
        sqlx::query("DROP TABLE clear_statistics_blob_ids")
            .execute(&mut **transaction)
            .await?;
        Ok(())
    }
}

async fn database_file_bytes(database_path: &str) -> Result<u64> {
    if database_path.is_empty() {
        return Ok(0);
    }
    Ok(tokio::fs::metadata(database_path).await?.len())
}

/// WAL 边车文件的磁盘字节数。空路径(`:memory:`)或文件不存在时返回 0。
///
/// 用 `OsString` 追加后缀,不会把 Windows 反斜杠路径或非 UTF-8 分量误当字符串拼接。
async fn wal_file_bytes(database_path: &str) -> Result<u64> {
    if database_path.is_empty() {
        return Ok(0);
    }
    let mut path = PathBuf::from(database_path).into_os_string();
    path.push("-wal");
    match tokio::fs::metadata(PathBuf::from(path)).await {
        Ok(metadata) => Ok(metadata.len()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error.into()),
    }
}

/// 在给定连接上截断 WAL。SQLite 用 `busy` 标志表示无法取得排他锁。
async fn wal_checkpoint_truncate(connection: &mut SqliteConnection) -> Result<()> {
    let row = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| compaction_error("wal_checkpoint", error))?;
    let busy: i64 = row.try_get(0)?;
    if busy != 0 {
        return Err(Error::Store(format!(
            "database is busy during statistics compaction (wal_checkpoint); \
             retry when no other connection is reading or writing (busy = {busy})"
        )));
    }
    Ok(())
}

/// 把 compaction 阶段失败映射为明确错误:锁冲突返回 `Store`,
/// 其它数据库错误原样保留为 `Database`。
fn compaction_error(stage: &str, error: sqlx::Error) -> Error {
    if is_locked(&error) {
        Error::Store(format!(
            "database is busy during statistics compaction ({stage}); \
             retry when no other connection is reading or writing"
        ))
    } else {
        Error::Database(error)
    }
}

fn is_locked(error: &sqlx::Error) -> bool {
    let Some(database) = error.as_database_error() else {
        return false;
    };
    let Some(code) = database.code() else {
        return false;
    };
    let Ok(code) = code.parse::<i32>() else {
        return false;
    };
    matches!(code & 0xff, SQLITE_BUSY | SQLITE_LOCKED)
}

#[cfg(test)]
mod tests {
    use std::{path::Path, str::FromStr, time::Duration};

    use sqlx::sqlite::{
        SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous,
    };

    use crate::{
        model::{
            CanonicalMessage, ConversationId, ModelConfigInput, ModelType, NewLlmCall, Origin,
            ProviderType, Role, OPENAI_CHAT_ENDPOINT,
        },
        store::{migrations, writer::WriteCoordinator},
        Error,
    };

    use super::*;

    fn store_from(pool: sqlx::SqlitePool) -> Store {
        Store {
            pool,
            writes: WriteCoordinator::default(),
        }
    }

    /// 临时文件数据库,日志模式与 `Store::connect` 一致,但 busy 超时可调,
    /// 以便快速、确定地复现锁冲突。
    async fn connect_file(directory: &Path, busy_timeout: Duration) -> Store {
        let url = format!("sqlite://{}", directory.join("test.db").display());
        let options = SqliteConnectOptions::from_str(&url)
            .unwrap()
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Full)
            .busy_timeout(busy_timeout);
        let database_path = options.get_filename().to_owned();
        // 内存库必须单连接,否则每个连接各自持有一个独立的 :memory: 数据库。
        let pool = SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(options)
            .await
            .unwrap();
        migrations::run(&pool, &database_path).await.unwrap();
        store_from(pool)
    }

    async fn memory_store() -> Store {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        migrations::run(&pool, Path::new(":memory:")).await.unwrap();
        store_from(pool)
    }

    fn model_input() -> ModelConfigInput {
        ModelConfigInput {
            sort_order: 0,
            display_name: "Test Model".into(),
            group_name: None,
            model_type: ModelType::OpenAi,
            base_url: "https://example.com/v1/chat/completions".into(),
            use_full_url: true,
            api_key: "test-key".into(),
            tooltip_data: "Test Model".into(),
            model_id: "test-model".into(),
            reasoning_effort: None,
            openai_endpoint: OPENAI_CHAT_ENDPOINT.into(),
            openai_extra_params_enabled: false,
            openai_extra_params: serde_json::json!({}),
            custom_headers_enabled: false,
            custom_headers: serde_json::json!({}),
            anthropic_extra_params_enabled: false,
            anthropic_extra_params: serde_json::json!({}),
            context_window_tokens: None,
            max_completion_tokens: None,
            anthropic_max_tokens: None,
            anthropic_thinking_effort: None,
            thinking_budget_tokens: None,
        }
    }

    /// 写入足够大的可观测数据,确保删除后会留下多个空闲页。
    async fn seed_calls(store: &Store, count: usize) {
        for index in 0..count {
            let call_id = format!("call-{index}");
            store
                .start_llm_call(&NewLlmCall {
                    call_id: call_id.clone(),
                    run_id: format!("run-{index}"),
                    conversation_id: "conversation".into(),
                    provider_call_index: 0,
                    model_hash: "model".into(),
                    provider_name: "Test Provider".into(),
                    provider_type: ProviderType::Plugin,
                    provider_url: "plugin://test".into(),
                    request_type: ProviderType::Plugin,
                    request_url: "plugin://test".into(),
                    model_id: "test".into(),
                    display_name: "Test".into(),
                    reasoning_effort: None,
                    fast: false,
                    message_count: 1,
                    tool_count: 0,
                    detailed: true,
                })
                .await
                .unwrap();
            store
                .record_llm_request(
                    &call_id,
                    &serde_json::json!({}),
                    &serde_json::json!({ "filler": "x".repeat(2048) }),
                    true,
                )
                .await
                .unwrap();
            store
                .finish_llm_call(&call_id, "completed", None, 1, None, None)
                .await
                .unwrap();
        }
    }

    async fn seed_traces(store: &Store, count: usize) {
        for index in 0..count {
            sqlx::query(
                "INSERT INTO cursor_run_traces(request_id, route, status, received_at_ms)
                 VALUES (?, 'local_byok', 'completed', 0)",
            )
            .bind(format!("trace-{index}"))
            .execute(store.pool())
            .await
            .unwrap();
        }
    }

    #[tokio::test]
    async fn statistics_report_database_and_wal_bytes() {
        let directory = tempfile::tempdir().unwrap();
        let store = connect_file(directory.path(), Duration::from_secs(5)).await;
        seed_calls(&store, 20).await;
        seed_traces(&store, 3).await;

        let stats = store.statistics_storage().await.unwrap();
        assert_eq!(stats.call_count, 20);
        assert_eq!(stats.trace_count, 3);
        assert_eq!(
            stats.database_bytes,
            tokio::fs::metadata(directory.path().join("test.db"))
                .await
                .unwrap()
                .len(),
            "database_bytes reports the actual main file, not its logical page size"
        );
        assert!(stats.logical_database_bytes > 0);
        assert!(
            stats.wal_bytes > 0,
            "uncheckpointed WAL frames must be reported"
        );
        assert_eq!(
            stats.reclaimable_bytes, 0,
            "a database without deletions has no free pages"
        );
    }

    #[tokio::test]
    async fn deleting_statistics_leaves_free_pages_reclaimable() {
        let directory = tempfile::tempdir().unwrap();
        let store = connect_file(directory.path(), Duration::from_secs(5)).await;
        seed_calls(&store, 100).await;
        seed_traces(&store, 10).await;

        store.clear_all_statistics_storage().await.unwrap();

        let stats = store.statistics_storage().await.unwrap();
        assert_eq!(stats.call_count, 0);
        assert_eq!(stats.trace_count, 0);
        assert!(
            stats.reclaimable_bytes > 0,
            "DELETE alone must not shrink the file, so the space stays reclaimable"
        );
    }

    #[tokio::test]
    async fn compaction_reclaims_space_without_losing_durable_data() {
        let directory = tempfile::tempdir().unwrap();
        let store = connect_file(directory.path(), Duration::from_secs(5)).await;

        let model = store.create_model(&model_input()).await.unwrap();
        let pricing = crate::store::TokenPricingSettings {
            input_per_million: 3.0,
            output_per_million: 15.0,
            cache_read_per_million: 0.3,
            cache_write_per_million: 3.75,
        };
        store.set_pricing_settings(pricing).await.unwrap();

        let conversation_id = ConversationId::new("conversation");
        let message = CanonicalMessage::text("msg-1", Role::User, Origin::User, "hello");
        let checkpoint = store
            .import_checkpoint(&conversation_id, std::slice::from_ref(&message))
            .await
            .unwrap();

        seed_calls(&store, 100).await;
        seed_traces(&store, 10).await;
        store.clear_all_statistics_storage().await.unwrap();

        let before = store.statistics_storage().await.unwrap();
        assert!(before.reclaimable_bytes > 0);

        let after = store.compact_statistics_storage().await.unwrap();
        assert_eq!(after.call_count, 0);
        assert_eq!(after.trace_count, 0);
        assert_eq!(
            after.reclaimable_bytes, 0,
            "VACUUM must return free pages to the filesystem"
        );
        assert_eq!(
            after.wal_bytes, 0,
            "the trailing checkpoint truncates the WAL"
        );
        assert!(
            after.database_bytes + after.wal_bytes <= before.database_bytes + before.wal_bytes,
            "compaction must not increase total on-disk database storage"
        );
        assert!(after.logical_database_bytes <= before.logical_database_bytes);

        // 统计之外的关键数据必须原样保留。
        let models = store.models().await.unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].model_hash, model.model_hash);
        assert_eq!(store.pricing_settings().await.unwrap(), pricing);
        assert!(store
            .conversation(&conversation_id)
            .await
            .unwrap()
            .is_some());
        assert_eq!(
            store.load_checkpoint_messages(checkpoint).await.unwrap(),
            vec![message]
        );
    }

    #[tokio::test]
    async fn memory_database_reports_pages_without_a_wal_and_compacts() {
        let store = memory_store().await;
        seed_calls(&store, 30).await;

        let stats = store.statistics_storage().await.unwrap();
        assert_eq!(stats.call_count, 30);
        assert_eq!(
            stats.database_bytes, 0,
            "an in-memory database has no disk file"
        );
        assert!(stats.logical_database_bytes > 0);
        assert_eq!(
            stats.wal_bytes, 0,
            "an in-memory database has no WAL sidecar file"
        );

        store.clear_all_statistics_storage().await.unwrap();
        let after = store.compact_statistics_storage().await.unwrap();
        assert_eq!(after.call_count, 0);
        assert_eq!(after.wal_bytes, 0);
        assert_eq!(after.reclaimable_bytes, 0);
    }

    #[tokio::test]
    async fn compaction_reports_a_busy_database_instead_of_skipping_it() {
        let directory = tempfile::tempdir().unwrap();
        // busy 超时归零,让锁冲突立刻返回而不是重试数秒。
        let store = connect_file(directory.path(), Duration::from_millis(0)).await;

        // 另一条连接持有写锁,模拟同进程并发的写事务。
        let blocker = store.pool().begin_with("BEGIN IMMEDIATE").await.unwrap();

        let result = store.compact_statistics_storage().await;
        assert!(
            matches!(result, Err(Error::Store(_))),
            "busy compaction must fail loudly, got {result:?}"
        );

        blocker.rollback().await.unwrap();

        // 释放锁后可正常完成。
        store.compact_statistics_storage().await.unwrap();
    }
}
