import type { CSSProperties, ReactNode } from "react";
import type { ActivitySnapshot } from "../../shared/api";
import { formatCompactInteger as compact } from "../../shared/utils/numberFormat";
import { ActivityChart } from "./ActivityChart";
import styles from "./ActivityPage.module.scss";

function Panel({ title, children, note }: { title: string; children: ReactNode; note?: string }) {
  return <section className={styles.panel} aria-label={title}>
    <h2>{title}</h2><div className={styles.panelBody}>{children}</div>
    {note && <div className={styles.panelNote}>{note}</div>}
  </section>;
}

export function ActivityPanels({ snapshot, onCall }: { snapshot: ActivitySnapshot | null; onCall: (id: string) => void }) {
  const calls = snapshot?.recent_calls ?? [];
  const buckets = snapshot?.buckets ?? [];
  const models = snapshot?.models ?? [];
  const completed = calls.filter(call => call.status !== "running").reverse();
  const elapsed = (call: ActivitySnapshot["recent_calls"][number]) => call.status === "running"
    ? Math.max(0, (snapshot!.sampled_at_ms - call.created_at_ms) / 1000)
    : call.duration_ms == null ? null : call.duration_ms / 1000;
  const statusLabel = (value: string) => value === "running" ? t("进行中") : value === "completed" ? t("已完成") : value === "cancelled" ? t("已取消") : t("异常");
  const empty = <div className={styles.empty}>{snapshot ? t("暂无调用，发起一次 BYOK 请求即可看到活动") : t("正在连接")}</div>;
  const peak = Math.max(1, ...buckets.map(bucket => bucket.requests));
  const modelPeak = Math.max(1, ...models.map(model => model.requests));
  const times = buckets.map(bucket => new Date(bucket.start_ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
  const total = buckets.reduce((sum, bucket) => sum + bucket.requests, 0);
  const recentNote = t("最近 {count} 条调用", { count: calls.length });

  return <div className={styles.panels}>
    <Panel title={t("调用事件流")} note={recentNote}>
      {calls.length ? calls.map(call => <button className={styles.feedRow} key={call.call_id} onClick={() => onCall(call.call_id)} aria-label={t("查看 {name} 的调用详情", { name: call.name })}>
        <time>{new Date(call.created_at_ms).toLocaleTimeString([], { hour12: false })}</time>
        <span data-status={call.status}>{statusLabel(call.status)}</span>
        <span title={call.name}>{call.name}</span>
      </button>) : empty}
    </Panel>
    <Panel title={t("请求脉冲")} note={t("近 30 分钟 · 每分钟请求量")}>
      <ActivityChart values={buckets.map(bucket => bucket.requests)} labels={times} label={t("请求量")} color="#dedce5" />
      <div className={styles.chartLegend}><span>{times[0] ?? "—"}</span><span>{t("峰值 {count}", { count: compact(peak === 1 && !total ? 0 : peak) })}</span><span>{t("现在")}</span></div>
    </Panel>
    <Panel title={t("调用工作区")} note={t("调用 ID / 模型 / 已用秒数")}>
      {calls.length ? calls.slice(0, 5).map(call => <div className={styles.workspaceRow} key={call.call_id}>
        <span className={styles.callId}>{call.call_id.slice(0, 8)}</span>
        <span title={call.name}>{call.name}</span>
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
    <Panel title={t("模型调度")} note={t("活跃模型 · 前 6")}>
      {models.length ? models.map((model, index) => <div className={styles.modelRow} key={index}>
        <span title={model.name}>{model.name}</span>
        <div className={styles.meter}><i style={{ width: `${model.requests / modelPeak * 100}%` }} /></div>
        <b>{model.running}</b>
      </div>) : <div className={styles.empty}>{t("暂无模型活动")}</div>}
    </Panel>
    <Panel title={t("完成耗时")} note={t("最近已结束调用 · 秒")}>
      {completed.length ? <ActivityChart values={completed.map(elapsed)} labels={completed.map(call => call.name)} label={t("耗时")} color="#e5e3e9" line /> : empty}
      <div className={styles.chartLegend}><span>{t("最近已结束调用 · 秒")}</span><span>{completed.length}</span></div>
    </Panel>
    <Panel title={t("输出 Token")} note={recentNote}>
      {calls.length ? <ActivityChart values={calls.map(call => call.output_tokens)} labels={calls.map(call => call.name)} label={t("输出 Token")} color="#d9a2c0" /> : empty}
      <div className={styles.chartLegend}><span>{t("近 30 分钟合计")}</span><span>{snapshot ? compact(snapshot.output_tokens) : "—"}</span></div>
    </Panel>
    <Panel title={t("调用状态矩阵")} note={recentNote}>
      {calls.length ? <div className={styles.stateMatrix}>
        <div className={styles.matrixLabels}><span>{t("模型")}</span><span>{t("进行中")}</span><span>{t("已完成")}</span><span>{t("异常")}</span></div>
        {calls.map(call => <div key={call.call_id} className={styles.matrixRow}>
          <span title={call.name}>{call.name}</span>
          {["running", "completed", "failed"].map(status => <i key={status} data-kind={status} data-on={(status === "failed" ? !["running", "completed"].includes(call.status) : call.status === status) || undefined} />)}
        </div>)}
      </div> : empty}
    </Panel>
  </div>;
}
