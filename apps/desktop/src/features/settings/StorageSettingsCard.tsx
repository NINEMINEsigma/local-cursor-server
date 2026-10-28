import { useEffect, useState } from "react";
import { api, type StatisticsStorage, type StatisticsStorageScope, type StorageLocation } from "../../shared/api";
import { chooseDataDirectory, hasNativeAppLifecycle } from "../../shared/native/appLifecycle";
import { appStore } from "../../shared/store/appStore";
import { Button } from "../../shared/ui/Button";
import { ConfirmDialog } from "../../shared/ui/ConfirmDialog";
import { TextInput } from "../../shared/ui/FormControls";
import { Select } from "../../shared/ui/Select";
import { TitledCard } from "../../shared/ui/TitledCard";
import { useMessage } from "../../shared/ui/message";
import styles from "./StorageSettingsCard.module.scss";

function errorText(cause: unknown) {
  return cause instanceof Error ? cause.message : String(cause);
}

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KiB", "MiB", "GiB", "TiB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value < 10 ? value.toFixed(1) : value.toFixed(0)} ${units[unit]}`;
}

export function StorageSettingsCard() {
  const message = useMessage();
  const native = hasNativeAppLifecycle();
  const [storage, setStorage] = useState<StatisticsStorage | null>(null);
  const [confirmClear, setConfirmClear] = useState(false);
  const [clearScope, setClearScope] = useState<StatisticsStorageScope>("details");
  const [clearing, setClearing] = useState(false);
  const [confirmCompact, setConfirmCompact] = useState(false);
  const [compacting, setCompacting] = useState(false);
  const [location, setLocation] = useState<StorageLocation | null>(null);
  const [locationDraft, setLocationDraft] = useState("");
  const [editingLocation, setEditingLocation] = useState(false);
  const [confirmSaveLocation, setConfirmSaveLocation] = useState(false);
  const [savingLocation, setSavingLocation] = useState(false);
  const [choosingDirectory, setChoosingDirectory] = useState(false);
  const busy = clearing || compacting || savingLocation || choosingDirectory;

  useEffect(() => {
    let active = true;
    const report = (cause: unknown) => { if (active) message(errorText(cause)); };
    void api.statisticsStorage().then((next) => { if (active) setStorage(next); }).catch(report);
    void api.storageLocation().then((next) => {
      if (!active) return;
      setLocation(next);
      setLocationDraft(next.next_dir);
    }).catch(report);
    return () => { active = false; };
  }, [message]);

  const clearStorage = async () => {
    if (busy) return;
    setClearing(true);
    try {
      setStorage(await api.clearStatisticsStorage(clearScope));
      setConfirmClear(false);
      await appStore.refresh();
      message(clearScope === "all" ? t("全部统计数据已清理") : t("详细记录已清理"));
    } catch (cause) {
      message(errorText(cause));
    } finally {
      setClearing(false);
    }
  };

  const compactStorage = async () => {
    if (busy) return;
    setCompacting(true);
    try {
      setStorage(await api.compactStatisticsStorage());
      setConfirmCompact(false);
      message(t("数据库空间已回收"));
    } catch (cause) {
      message(errorText(cause));
    } finally {
      setCompacting(false);
    }
  };

  const editLocation = () => {
    if (!location) return;
    setLocationDraft(location.next_dir);
    setEditingLocation(true);
  };

  const cancelLocationEdit = () => {
    if (location) setLocationDraft(location.next_dir);
    setEditingLocation(false);
  };

  const requestSaveLocation = () => {
    if (busy || location?.source === "environment") return;
    if (!locationDraft.trim()) {
      message(t("数据目录不能为空"));
      return;
    }
    setConfirmSaveLocation(true);
  };

  const saveLocation = async () => {
    if (busy || location?.source === "environment") return;
    setSavingLocation(true);
    try {
      const next = await api.setStorageLocation(locationDraft.trim());
      setLocation(next);
      setLocationDraft(next.next_dir);
      setEditingLocation(false);
      setConfirmSaveLocation(false);
      message(t("已保存下次启动使用的数据目录"));
    } catch (cause) {
      message(errorText(cause));
    } finally {
      setSavingLocation(false);
    }
  };

  const chooseDirectory = async () => {
    if (busy) return;
    setChoosingDirectory(true);
    try {
      const picked = await chooseDataDirectory();
      if (picked) setLocationDraft(picked);
    } catch (cause) {
      message(errorText(cause));
    } finally {
      setChoosingDirectory(false);
    }
  };

  const envOverridden = location?.source === "environment";
  const pendingRestart = location?.restart_required ?? false;
  const clearTitle = clearScope === "all" ? t("确定要清理全部统计数据吗？") : t("确定要清理详细记录吗？");
  const clearDescription = clearScope === "all"
    ? t("所有调用汇总、详细内容和追踪记录都会被删除。模型配置、CA 和应用设置不会受到影响，此操作无法撤销。")
    : t("仅删除请求、响应和追踪附件等详细内容，保留调用汇总、统计指标和配置。");
  const action = editingLocation ? (
    <div className={styles.actionGroup}>
      <Button size="small" disabled={busy} onClick={cancelLocationEdit}>{t("取消")}</Button>
      <Button variant="primary" size="small" disabled={busy} onClick={requestSaveLocation}>{t("保存")}</Button>
    </div>
  ) : (
    <button type="button" className={styles.textButton} disabled={!location || envOverridden || busy} onClick={editLocation}>{t("编辑")}</button>
  );

  return <>
    <TitledCard title={t("存储管理")} action={action}>
      <div className={styles.content}>
        <div className={styles.row}>
          <div className={styles.details}>
            <strong>{t("统计数据")}</strong>
            <small>
              {storage
                ? t("调用记录 {calls} 条 · 追踪记录 {traces} 条", { calls: storage.call_count, traces: storage.trace_count })
                : t("计算中…")}
            </small>
          </div>
          <button
            type="button"
            className={styles.textButton}
            disabled={!storage || busy}
            onClick={() => { setClearScope("details"); setConfirmClear(true); }}
          >
            {t("清理存储空间")}
          </button>
        </div>
        <div className={styles.row}>
          <div className={styles.details}>
            <strong>{t("数据库文件")}</strong>
            <small>
              {storage
                ? t("数据库 {database} · WAL {wal} · 空闲页 {reclaimable}", {
                  database: formatBytes(storage.database_bytes),
                  wal: formatBytes(storage.wal_bytes),
                  reclaimable: formatBytes(storage.reclaimable_bytes),
                })
                : t("计算中…")}
            </small>
          </div>
          <button
            type="button"
            className={styles.textButton}
            disabled={!storage || busy}
            onClick={() => setConfirmCompact(true)}
          >
            {t("回收数据库空间")}
          </button>
        </div>
        <small className={styles.hint}>
          {t("删除记录后文件可能不会缩小；可使用回收数据库空间归还空闲页。")}
        </small>
        <div className={styles.valueRow}>
          <strong>{t("当前数据目录")}</strong>
          <span>{location?.current_dir ?? t("加载中…")}</span>
        </div>
        <div className={styles.valueRow}>
          <strong>{t("下次启动目录")}</strong>
          <span>{location?.next_dir ?? t("加载中…")}</span>
        </div>
        <div className={styles.valueRow}>
          <strong>{t("配置文件")}</strong>
          <span>{location?.settings_file ?? t("加载中…")}</span>
        </div>
        <div className={styles.valueRow}>
          <strong>{t("搜索缓存目录")}</strong>
          <span>{location?.search_cache_dir ?? t("加载中…")}</span>
        </div>
        {pendingRestart && <small className={styles.hint}>
          {t("已保存的下次启动目录与当前目录不同，需重启应用后才会使用新目录。把下次启动目录改回当前目录并保存即可取消此次更改。")}
        </small>}
        {editingLocation && <div className={styles.editRow}>
          <TextInput
            value={locationDraft}
            placeholder={"E:\\LocalCursorServerData"}
            disabled={busy}
            aria-label={t("数据根目录")}
            onChange={(event) => setLocationDraft(event.target.value)}
            onKeyDown={(event) => { if (event.key === "Enter") requestSaveLocation(); }}
          />
          <Button size="small" disabled={!native || busy} onClick={() => void chooseDirectory()}>{t("选择目录")}</Button>
        </div>}
        <small className={styles.hint}>
          {t("保存只记录下次启动使用的数据目录，不会在线复制、搬移或删除任何数据。")}
        </small>
        {envOverridden && <small className={styles.warning}>
          {t("数据根目录由环境变量 CURSOR_DATA_DIR 指定，无法在此修改。请清除该环境变量后再使用此项设置。")}
        </small>}
        {location?.database_overridden && <small className={styles.warning}>
          {t("数据库位置由 CURSOR_DATABASE_URL 单独指定，不会随数据根目录一起变更。")}
        </small>}
        {!native && editingLocation && <small className={styles.hint}>
          {t("当前环境不支持原生目录选择，可手动输入绝对路径。")}
        </small>}
      </div>
    </TitledCard>
    <ConfirmDialog
      open={confirmClear}
      title={clearTitle}
      busy={clearing}
      cancelLabel={t("取消")}
      confirmLabel={t("确认清理")}
      onCancel={() => setConfirmClear(false)}
      onConfirm={() => void clearStorage()}
    >
      <div className={styles.confirmContent}>
        <Select
          value={clearScope}
          ariaLabel={t("清理范围")}
          options={[
            { value: "details", label: t("仅清理详细记录") },
            { value: "all", label: t("清理全部统计数据") },
          ]}
          onChange={(value) => setClearScope(value as StatisticsStorageScope)}
        />
        <small>{clearDescription}</small>
      </div>
    </ConfirmDialog>
    <ConfirmDialog
      open={confirmCompact}
      title={t("确定要回收数据库空间吗？")}
      busy={compacting}
      cancelLabel={t("取消")}
      confirmLabel={t("确认回收")}
      onCancel={() => setConfirmCompact(false)}
      onConfirm={() => void compactStorage()}
    >
      <div className={styles.confirmContent}>
        <small>{t("回收不会删除记录。请先停止模型请求；操作可能耗时较长，并需要额外的临时磁盘空间。")}</small>
      </div>
    </ConfirmDialog>
    <ConfirmDialog
      open={confirmSaveLocation}
      title={t("确定保存数据目录更改吗？")}
      busy={savingLocation}
      cancelLabel={t("取消")}
      confirmLabel={t("确认保存")}
      onCancel={() => setConfirmSaveLocation(false)}
      onConfirm={() => void saveLocation()}
    >
      <div className={styles.confirmContent}>
        <div className={styles.valueRow}>
          <strong>{t("当前数据目录")}</strong>
          <span>{location?.current_dir}</span>
        </div>
        <div className={styles.valueRow}>
          <strong>{t("下次启动目录")}</strong>
          <span>{locationDraft.trim()}</span>
        </div>
        <small>{t("这里只记录下次启动使用的数据目录，不会在线复制、搬移或删除任何数据。")}</small>
        <small>{t("保存后请彻底退出托盘中的应用，把整个源目录复制到目标目录，再重新启动。若未复制就启动，应用会在新目录创建空白配置，看起来像数据丢失。确认新目录数据正常前，请保留旧目录。")}</small>
      </div>
    </ConfirmDialog>
  </>;
}
