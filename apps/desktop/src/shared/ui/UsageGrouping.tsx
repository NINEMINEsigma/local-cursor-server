import type { UsageGrouping as Grouping } from "../utils/usageGroups";
import styles from "./UsageGrouping.module.scss";

export function UsageGrouping({ value, onChange, tokenTypes = false }: {
  value: Grouping;
  onChange: (value: Grouping) => void;
  tokenTypes?: boolean;
}) {
  const options: Array<{ value: Grouping; label: string }> = [
    { value: "model", label: t("按模型") },
    { value: "provider", label: t("按服务商") },
    ...(tokenTypes ? [{ value: "tokens" as const, label: t("按 Token 类型") }] : []),
  ];
  return <div className={styles.root} role="group" aria-label={t("统计分组")}>
    {options.map(option => <button type="button" key={option.value} aria-pressed={value === option.value} onClick={() => onChange(option.value)}>{option.label}</button>)}
  </div>;
}
