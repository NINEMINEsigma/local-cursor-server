import { useMemo } from "react";
import { EChart } from "../home/charts/EChart";
import styles from "./ActivityPage.module.scss";

export function ActivityChart({ values, labels, label, color = "#d5c9f5", colors, line = false }: {
  values: Array<number | null>; labels: string[]; label: string; color?: string; colors?: string[]; line?: boolean;
}) {
  const option = useMemo(() => ({
    animation: false,
    grid: { left: 3, right: 3, top: 10, bottom: 5 },
    tooltip: { trigger: "axis", confine: true, renderMode: "richText", textStyle: { fontSize: parseFloat(getComputedStyle(document.body).fontSize) } },
    xAxis: { type: "category", show: false, data: labels },
    yAxis: { type: "value", show: false, min: 0, minInterval: 1 },
    series: [{
      name: label, type: line ? "line" : "bar", data: values.map((value, index) => ({ value, itemStyle: { color: colors?.[index] ?? color } })), barMaxWidth: 14,
      showSymbol: false, connectNulls: false, lineStyle: { color, width: 1 },
      itemStyle: { color }, areaStyle: line ? { color, opacity: 0.035 } : undefined,
      showBackground: !line, backgroundStyle: { color: "rgba(210,208,225,0.035)" },
    }],
  }), [values, labels, label, color, colors, line]);
  return <div className={styles.chartWrap} role="img" aria-label={`${label}: ${values.map(value => value ?? "—").join(", ")}`}>
    <EChart option={option} className={styles.chart} />
  </div>;
}
