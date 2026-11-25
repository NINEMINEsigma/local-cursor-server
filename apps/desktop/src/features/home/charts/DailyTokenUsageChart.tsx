import { format, type EChartsCoreOption } from "echarts/core";
import { useMemo, useState } from "react";
import type { OverviewTokenUsageBucket, TokenUsageGranularity } from "../../../shared/api";
import { formatCompactInteger } from "../../../shared/utils/numberFormat";
import { usageColor, usageGroup, usagePercent, type UsageGrouping } from "../../../shared/utils/usageGroups";
import { EChart } from "./EChart";
import styles from "./DailyTokenUsageChart.module.scss";
import { useI18n } from "../../../i18n/store";

type TooltipItem = {
  dataIndex: number;
};

const seriesColors = {
  input: "#0091ff",
  cacheRead: "#40c463",
  cacheWrite: "#3A62BA",
  output: "#E7B40B",
} as const;
const levelLineColor = "#E7B40B";
const emptyBarColor = "rgba(139, 148, 158, 0.20)";
const EMPTY_BAR_RATIO = 1;
const DATA_HEIGHT_RATIO = 1;

const seriesFocus = {
  emphasis: { focus: "series" },
  blur: { itemStyle: { opacity: 0.2 } },
} as const;

function formatDay(value: Date) {
  return `${value.getUTCMonth() + 1}/${value.getUTCDate()}`;
}

function pad(value: number) {
  return String(value).padStart(2, "0");
}

function formatAxisLabel(bucket_start_ms: number, granularity: TokenUsageGranularity) {
  const value = new Date(bucket_start_ms);
  if (granularity === "minute") return `${pad(value.getHours())}:${pad(value.getMinutes())}`;
  if (granularity === "hour") return `${pad(value.getHours())}:00`;
  const day = value.getUTCDay();
  if (day === 6) return t("周六");
  if (day === 0) return t("周日");
  return formatDay(value);
}

function formatTooltipTime(bucket_start_ms: number, granularity: TokenUsageGranularity) {
  const value = new Date(bucket_start_ms);
  if (granularity === "day") return formatDay(value);
  const time = `${pad(value.getHours())}:${pad(value.getMinutes())}`;
  return `${value.getMonth() + 1}/${value.getDate()} ${time}`;
}

function totalTokens(day: OverviewTokenUsageBucket) {
  return day.input_tokens + day.cache_read_tokens + day.cache_write_tokens + day.output_tokens;
}

export function DailyTokenUsageChart({
  data,
  granularity,
  grouping,
}: {
  data: OverviewTokenUsageBucket[];
  granularity: TokenUsageGranularity;
  grouping: UsageGrouping;
}) {
  const [hovered, setHovered] = useState(false);
  const [hiddenGroups, setHiddenGroups] = useState<Set<string>>(new Set());
  const { locale } = useI18n();
  const maximumTotal = data.reduce((maximum, day) => Math.max(maximum, totalTokens(day)), 0);
  const axisMaximum = Math.max(1, maximumTotal / DATA_HEIGHT_RATIO);
  const emptyBarHeight = axisMaximum * EMPTY_BAR_RATIO;
  const nonZeroTotals = data.map(totalTokens).filter((total) => total !== 0);
  const averageLevel = nonZeroTotals.length === 0
    ? 0
    : nonZeroTotals.reduce((sum, total) => sum + total, 0) / nonZeroTotals.length;

  const groups = useMemo(() => {
    if (grouping === "tokens") return [
      { key: "input", label: t("输入（非缓存）"), color: seriesColors.input, values: data.map(day => day.input_tokens) },
      { key: "cache-read", label: t("缓存输入"), color: seriesColors.cacheRead, values: data.map(day => day.cache_read_tokens) },
      { key: "cache-write", label: t("缓存写入"), color: seriesColors.cacheWrite, values: data.map(day => day.cache_write_tokens) },
      { key: "output", label: t("模型输出"), color: seriesColors.output, values: data.map(day => day.output_tokens) },
    ];
    const recorded = new Map<string, { key: string; label: string; values: number[] }>();
    data.forEach((bucket, index) => bucket.models.forEach(model => {
      const identity = usageGroup(model, grouping);
      let group = recorded.get(identity.key);
      if (!group) {
        group = { ...identity, values: data.map(() => 0) };
        recorded.set(identity.key, group);
      }
      group.values[index] += model.total_tokens;
    }));
    return [...recorded.values()].sort((a, b) => a.key.localeCompare(b.key)).map((group, index) => ({ ...group, color: usageColor(index) }));
  }, [data, grouping, locale]);
  const rangeTotal = data.reduce((sum, day) => sum + totalTokens(day), 0);

  const option = useMemo<EChartsCoreOption>(() => ({
    animationDuration: 450,
    animationEasing: "cubicOut",
    grid: { top: 8, right: 0, bottom: 32, left: 0 },
    legend: {
      show: false,
      data: groups.map(group => group.key),
      selected: Object.fromEntries(groups.map(group => [group.key, !hiddenGroups.has(`${grouping}:${group.key}`)])),
    },
    tooltip: {
      trigger: "axis", confine: true,
      backgroundColor: "var(--vscode-editorHoverWidget-background)",
      borderColor: "var(--vscode-editorHoverWidget-border)",
      textStyle: { color: "var(--vscode-foreground)", fontFamily: "PingFang-Medium" },
      extraCssText: "border-radius: 8px; font-size: var(--daily-token-tooltip-font-size); line-height: 1.5;",
      axisPointer: { type: "shadow", shadowStyle: { color: "rgba(139, 148, 158, 0.14)" } },
      formatter: (params: unknown) => {
        const first = (params as TooltipItem[])[0];
        if (!first) return "";
        const day = data[first.dataIndex];
        const total = totalTokens(day);
        return [
          formatTooltipTime(day.bucket_start_ms, granularity),
          `${t("总请求")}：${formatCompactInteger(total)}`,
          ...groups.filter(group => !hiddenGroups.has(`${grouping}:${group.key}`) && group.values[first.dataIndex] > 0).map(group => {
            const value = group.values[first.dataIndex];
            return `<span style="color:${group.color}">●</span> ${format.encodeHTML(group.label)}：${formatCompactInteger(value)} (${usagePercent(value, total)})`;
          }),
        ].join("<br/>");
      },
    },
    xAxis: {
      type: "category",
      data: data.map(day => day.bucket_start_ms),
      axisTick: { show: false },
      axisLine: { lineStyle: { color: "rgba(139, 148, 158, 0.32)" } },
      axisLabel: {
        interval: "auto", hideOverlap: true,
        formatter: (_value: string, index: number) => formatAxisLabel(data[index].bucket_start_ms, granularity),
        color: "#8c8c8c", fontFamily: "HFKos", margin: 14,
      },
    },
    yAxis: { type: "value", show: false, min: 0, max: axisMaximum },
    series: [
      {
        name: t("无用量"), type: "bar", stack: "empty-placeholder",
        data: data.map(day => totalTokens(day) === 0 ? emptyBarHeight : 0),
        barMaxWidth: 18, barGap: "-100%", silent: true, z: 0,
        itemStyle: { color: emptyBarColor, borderRadius: [2, 2, 0, 0] },
        emphasis: { disabled: true },
      },
      ...groups.map((group, index) => ({
        name: group.key, type: "bar", stack: "tokens", data: group.values,
        barMaxWidth: 18, barGap: "-100%",
        itemStyle: { color: group.color },
        ...(index === groups.length - 1 ? {
          markLine: {
            silent: true, symbol: "none",
            lineStyle: { color: levelLineColor, opacity: hovered ? 1 : 0, type: "dashed", width: 2 },
            label: { show: hovered, position: "insideStartTop", formatter: t("平均"), color: levelLineColor, distance: 8 },
            data: [{ yAxis: averageLevel }],
          },
        } : {}),
        ...seriesFocus,
      })),
    ],
  }), [averageLevel, axisMaximum, data, emptyBarHeight, granularity, grouping, groups, hiddenGroups, hovered, locale]);

  const legendGroups = groups
    .map(group => ({ ...group, total: group.values.reduce((sum, value) => sum + value, 0) }))
    .filter(group => group.total > 0);

  return <div className={styles.root}>
    <EChart
      option={option}
      className={styles.chart}
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
    />
    {legendGroups.length > 0 && <div className={styles.legend}>
      {legendGroups.map(group => {
        const key = `${grouping}:${group.key}`;
        const selected = !hiddenGroups.has(key);
        const share = usagePercent(group.total, rangeTotal);
        return <button type="button" key={key} className={styles.legendItem} aria-pressed={selected} onClick={() => setHiddenGroups(current => {
          const next = new Set(current);
          if (next.has(key)) next.delete(key); else next.add(key);
          return next;
        })}>
          <span className={styles.swatch} style={{ backgroundColor: group.color }} />
          <span className={styles.label}>{group.label}</span>
          <span className={styles.share}>{share === "0.0%" ? "<0.1%" : share}</span>
        </button>;
      })}
    </div>}
  </div>;
}
