import type { CSSProperties, ReactNode } from "react";
import type { ActivitySnapshot } from "../../shared/api";
import { formatCompactInteger as compact } from "../../shared/utils/numberFormat";
import { usageColor, usageGroup, usagePercent } from "../../shared/utils/usageGroups";
import { ActivityChart } from "./ActivityChart";
import styles from "./ActivityPage.module.scss";

function Panel({ title, children, note }: { title: string; children: ReactNode; note?: string }) {
  return <section className={styles.panel} aria-label={title}>
    <h2>{title}</h2><div className={styles.panelBody}>{children}</div>
    {note && <div className={styles.panelNote}>{note}</div>}
  </section>;
}

export function ActivityPanels({ snapshot, grouping, onCall }: { snapshot: ActivitySnapshot | null; grouping: "model" | "provider"; onCall: (id: string) => void }) {
  const calls = snapshot?.recent_calls ?? [];
  const buckets = snapshot?.buckets ?? [];
  const grouped = new Map<string, ReturnType<typeof usageGroup> & { running: number; requests: number; color: string }>();
  for (const model of snapshot?.models ?? []) {
    const identity = usageGroup(model, grouping);
    const group = grouped.get(identity.key) ?? { ...identity, running: 0, requests: 0, color: "" };
    group.running += model.running;
    group.requests += model.requests;
    grouped.set(identity.key, group);
  }
  const models = [...grouped.values()].sort((a, b) => a.key.localeCompare(b.key));
  models.forEach((model, index) => { model.color = usageColor(index); });
  models.sort((a, b) => b.running - a.running || b.requests - a.requests || a.key.localeCompare(b.key));
  const callName = (call: ActivitySnapshot["recent_calls"][number]) => usageGroup(call, "model").label;
  const callIdentity = (call: ActivitySnapshot["recent_calls"][number]) => <span className={styles.callIdentity} title={callName(call)}>
    <span>{call.display_name}</span><span>{usageGroup(call, "provider").label}</span>
  </span>;
  const completed = calls.filter(call => call.status !== "running").reverse();
  const elapsed = (call: ActivitySnapshot["recent_calls"][number]) => call.status === "running"
    ? Math.max(0, (snapshot!.sampled_at_ms - call.created_at_ms) / 1000)
    : call.duration_ms == null ? null : call.duration_ms / 1000;
  const statusLabel = (value: string) => value === "running" ? t("进行中") : value === "completed" ? t("已完成") : value === "cancelled" ? t("已取消") : t("异常");
  const empty = <div className={styles.empty}>{snapshot ? t("暂无调用，发起一次 BYOK 请求即可看到活动") : t("正在连接")}</div>;
  const peak = Math.max(1, ...buckets.map(bucket => bucket.requests));
  const modelTotal = models.reduce((sum, model) => sum + model.requests, 0);
  const times = buckets.map(bucket => new Date(bucket.start_ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
  const total = buckets.reduce((sum, bucket) => sum + bucket.requests, 0);
  const recentNote = t("最近 {count} 条调用", { count: calls.length });

  return <div className={styles.panels}>
    <Panel title={t("调用事件流")} note={recentNote}>
      {calls.length ? calls.map(call => <button className={styles.feedRow} key={call.call_id} onClick={() => onCall(call.call_id)} aria-label={t("查看 {name} 的调用详情", { name: callName(call) })}>
        <time>{new Date(call.created_at_ms).toLocaleTimeString([], { hour12: false })}</time>
        <span data-status={call.status}>{statusLabel(call.status)}</span>
        {callIdentity(call)}
      </button>) : empty}
    </Panel>
    <Panel title={t("请求脉冲")} note={t("近 30 分钟 · 每分钟请求量")}>
      <ActivityChart values={buckets.map(bucket => bucket.requests)} labels={times} label={t("请求量")} color="#dedce5" />
      <div className={styles.chartLegend}><span>{times[0] ?? "—"}</span><span>{t("峰值 {count}", { count: compact(peak === 1 && !total ? 0 : peak) })}</span><span>{t("现在")}</span></div>
    </Panel>
    <Panel title={t("调用工作区")} note={t("调用 ID / 模型与服务商 / 已用秒数")}>
      {calls.length ? calls.slice(0, 5).map(call => <div className={styles.workspaceRow} key={call.call_id}>
        <span className={styles.callId}>{call.call_id.slice(0, 8)}</span>
        {callIdentity(call)}
        <b>{elapsed(call)?.toFixed(1) ?? "—"}</b>
      </div>) : empty}
    </Panel>
    <Panel title={t("请求密度")} note={t("每格代表一分钟，亮度表示请求量")}>
      <div className={styles.density}>
        {buckets.map((bucket, index) => <div key={bucket.start_ms} title={`${times[index]} · ${bucket.requests}`} style={{ "--density": bucket.requests / peak } as CSSProperties}>
          <span>{bucket.requests}</span>
        </div>)}
      </div>
      <div className={styles.chartLegend}><span>{t("低")}</span><div className={styles.densityScale} /><span>{t("高")}</span></div>
    </Panel>
    <Panel title={grouping === "provider" ? t("服务商调度") : t("模型调度")} note={t("近 30 分钟请求占比 · 前 6，包含窗口外仍进行中的调用")}>
      {models.length ? models.slice(0, 6).map(model => <div className={styles.modelRow} key={model.key} title={t("{name} · 请求 {requests} · 进行中 {running}", { name: model.label, requests: model.requests, running: model.running })}>
        <span>{model.label}</span>
        <div className={styles.meter}><i style={{ width: usagePercent(model.requests, modelTotal), background: model.color }} /></div>
        <b>{usagePercent(model.requests, modelTotal)}</b>
      </div>) : <div className={styles.empty}>{t("暂无模型活动")}</div>}
    </Panel>
    <Panel title={t("完成耗时")} note={t("最近已结束调用 · 秒")}>
      {completed.length ? <ActivityChart values={completed.map(elapsed)} labels={completed.map(callName)} label={t("耗时")} color="#e5e3e9" line /> : empty}
      <div className={styles.chartLegend}><span>{t("最近已结束调用 · 秒")}</span><span>{completed.length}</span></div>
    </Panel>
    <Panel title={t("输出 Token")} note={recentNote}>
      {calls.length ? <ActivityChart values={calls.map(call => call.output_tokens)} labels={calls.map(callName)} colors={calls.map(call => grouped.get(usageGroup(call, grouping).key)!.color)} label={t("输出 Token")} color="#d9a2c0" /> : empty}
      <div className={styles.chartLegend}><span>{t("近 30 分钟合计")}</span><span>{snapshot ? compact(snapshot.output_tokens) : "—"}</span></div>
    </Panel>
    <Panel title={t("调用状态矩阵")} note={recentNote}>
      {calls.length ? <div className={styles.stateMatrix}>
        <div className={styles.matrixLabels}><span>{t("模型")}</span><span>{t("进行中")}</span><span>{t("已完成")}</span><span>{t("异常")}</span></div>
        {calls.map(call => <div key={call.call_id} className={styles.matrixRow}>
          {callIdentity(call)}
          {["running", "completed", "failed"].map(status => <i key={status} data-kind={status} data-on={(status === "failed" ? !["running", "completed"].includes(call.status) : call.status === status) || undefined} />)}
        </div>)}
      </div> : empty}
    </Panel>
  </div>;
}
