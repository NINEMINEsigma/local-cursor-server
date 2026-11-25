import type { CallModel } from "../api";

export type UsageGrouping = "model" | "provider" | "tokens";

const colors = ["#0091ff", "#40c463", "#e7b40b", "#b285ed", "#f07891", "#46c5ca", "#f39b50", "#88a85a"];

export function usageGroup(model: CallModel, grouping: Exclude<UsageGrouping, "tokens">) {
  let address = model.provider_url;
  try {
    const url = new URL(address);
    address = url.protocol === "plugin:" ? `${url.host}${url.pathname}` : url.host;
  } catch { /* Keep the recorded address when it is not a URL. */ }
  const provider = model.provider_name ?? address;
  const providerKey = JSON.stringify([address, model.provider_name]);
  const key = grouping === "provider" ? providerKey : JSON.stringify([providerKey, model.model_hash, model.model_id]);
  const name = model.display_name === model.model_id ? model.display_name : `${model.display_name} (${model.model_id})`;
  const label = grouping === "provider" ? provider : `${name} · ${provider}`;
  return { key, label };
}

export function usageColor(index: number) {
  // zrender requires comma-separated HSL when deriving the hover color.
  return colors[index] ?? `hsl(${((index - colors.length) * 137.508 + 15) % 360}, 65%, 60%)`;
}

export function usagePercent(value: number, total: number) {
  return `${(total > 0 ? value / total * 100 : 0).toFixed(1)}%`;
}
