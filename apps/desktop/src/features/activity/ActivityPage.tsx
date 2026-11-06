import { useEffect, useRef, useState } from "react";
import { PageActions } from "../../shell/PageActions";
import { PageContent } from "../../shell/layout/PageContent";
import { Button } from "../../shared/ui/Button";
import { useMessage } from "../../shared/ui/message";
import { appStore } from "../../shared/store/appStore";
import { formatCompactInteger } from "../../shared/utils/numberFormat";
import { UsageGrouping } from "../../shared/ui/UsageGrouping";
import type { UsageGrouping as Grouping } from "../../shared/utils/usageGroups";
import { ActivityHalo } from "./ActivityHalo";
import { ActivityPanels } from "./ActivityPanels";
import { useActivity } from "./useActivity";
import halofluxLicense from "./halo/haloflux/LICENSE.txt?url";
import styles from "./ActivityPage.module.scss";

export function ActivityPage() {
  const { snapshot, error, loading, active, refresh } = useActivity();
  const [paused, setPaused] = useState(false);
  const [grouping, setGrouping] = useState<Grouping>("model");
  const [fullscreen, setFullscreen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const showMessage = useMessage();
  useEffect(() => {
    const change = () => setFullscreen(document.fullscreenElement === root.current);
    document.addEventListener("fullscreenchange", change);
    return () => document.removeEventListener("fullscreenchange", change);
  }, []);
  const toggleFullscreen = async () => {
    try {
      if (document.fullscreenElement === root.current) await document.exitFullscreen();
      else await root.current?.requestFullscreen();
    } catch { showMessage(t("无法进入全屏模式")); }
  };
  const ended = (snapshot?.completed ?? 0) + (snapshot?.failed ?? 0);
  const number = (value: number | undefined) => value === undefined ? "—" : formatCompactInteger(value);
  const status = error ? t("连接中断") : !snapshot ? t("正在连接") : snapshot.running ? t("正在处理") : t("等待调用");
  const controls = <>
    <UsageGrouping value={grouping} onChange={setGrouping} />
    <Button size="small" onClick={() => setPaused(value => !value)} aria-pressed={paused}>{paused ? t("恢复动画") : t("暂停动画")}</Button>
    <Button size="small" onClick={refresh} disabled={loading}>{t("刷新")}</Button>
    {document.fullscreenEnabled && <Button size="small" onClick={() => void toggleFullscreen()}>{fullscreen ? t("退出全屏") : t("全屏大盘")}</Button>}
  </>;
  const metrics = [
    [t("进行中调用"), number(snapshot?.running)],
    [t("近一分钟请求"), number(snapshot?.requests_last_minute)],
    [t("输出 Token"), number(snapshot?.output_tokens)],
    [t("成功率"), ended ? `${(snapshot!.completed / ended * 100).toFixed(1)}%` : "—"],
    [t("异常"), number(snapshot?.failed)],
  ];
  const board = <div className={styles.board}>
    <header className={styles.boardHeader}>
      <div className={styles.identity}><strong>{t("BYOK 活跃控制台")}</strong><span>{t("实时调用 / 模型调度 / 请求观测")}</span></div>
      <div className={styles.metrics}>{metrics.map(([label, value]) => <div className={styles.metric} key={label}><span>{label}</span><strong>{value}</strong></div>)}</div>
    </header>
    {error && <div className={styles.error} role="alert">{error}{snapshot && ` · ${t("当前显示上次成功获取的数据")}`}</div>}
    <div className={styles.scene}>
      <ActivityHalo snapshot={snapshot} animate={active && !paused && !error && !!snapshot} />
      <div className={styles.sceneTop}>
        <span className={styles.connection} data-offline={!!error || undefined} role="status"><i />{error ? t("连接中断 · 自动重试中") : snapshot ? t("每 2 秒更新") : t("正在连接")}</span>
        {fullscreen && <div className={styles.fullscreenActions}>{controls}</div>}
      </div>
      <div className={styles.sceneStatus}><strong>{t("{count} 个进行中", { count: number(snapshot?.running) })} / {status}</strong><span>{t("BYOK 调用 · 近 30 分钟，含当前分钟")}</span></div>
      <div className={styles.sceneCaption}>{t("实时数据驱动 · 光场为活动示意")}</div>
    </div>
    <ActivityPanels snapshot={snapshot} grouping={grouping === "provider" ? "provider" : "model"} onCall={id => void appStore.openCallDetails(id)} />
    <div className={styles.attribution}>
      <span>{t("基于 HALOFLUX 修改")} · <a href="https://github.com/Ryder191/haloflux" target="_blank" rel="noreferrer">HALOFLUX by Ryder191 (RYDER CODE / Ms MAIKEBAIs CAT)</a></span>
      <a href={halofluxLicense} target="_blank" rel="noreferrer">{t("仅限非商业用途 · 许可证")}</a>
    </div>
    <footer className={styles.boardFooter}><span>{paused ? t("动画已暂停，数据继续更新") : t("光环随并发调用变化，光束随请求活跃度增强")}</span><span>{snapshot ? t("更新于 {time}", { time: new Date(snapshot.sampled_at_ms).toLocaleTimeString() }) : "—"}</span></footer>
  </div>;

  return <div className={styles.page} ref={root}>
    {!fullscreen && <PageActions>{controls}</PageActions>}
    <PageContent title={fullscreen ? undefined : t("活跃大盘")} sections={[{ key: "console", estimatedHeight: 880, content: board }]} />
  </div>;
}
