import { useEffect, useMemo, useState } from "react";
import { api, pluginText, type TabSettings as Settings } from "../../shared/api";
import { useI18n } from "../../i18n/store";
import { useAppStore } from "../../shared/store/appStore";
import type { ModelSelectOption } from "../../shared/ui/ModelSelect";
import { claudeIcon, flatColorOrganizationIcon, openAiIcon } from "../../shared/ui/icons";
import { useMessage } from "../../shared/ui/message";
import { modelProviderName } from "../../shared/utils/modelProvider";
import { TabSettingsCard } from "./TabSettingsCard";

export function TabSettings() {
  const { models, plugins } = useAppStore();
  const { locale } = useI18n();
  const message = useMessage();
  const [settings, setSettings] = useState<Settings | null>(null);
  const [draft, setDraft] = useState<Settings>({ mode: "direct", address: "", model_id: null });
  const [editing, setEditing] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let active = true;
    void api.tabSettings().then((loaded) => {
      if (active) { setSettings(loaded); setDraft(loaded); }
    }).catch((cause: unknown) => {
      if (active) message(cause instanceof Error ? cause.message : String(cause));
    });
    return () => { active = false; };
  }, [message]);

  const options = useMemo(() => {
    const options: ModelSelectOption[] = [
      { value: "direct", label: t("官方直连"), group: "Cursor" },
      { value: "custom", label: t("自定义 TAB 服务器"), group: "Cursor" },
    ];
    for (const model of models) {
      options.push({
        value: model.model_hash,
        label: model.display_name && model.display_name !== model.model_id
          ? `${model.display_name}（${model.model_id}）` : model.display_name || model.model_id,
        group: modelProviderName(model),
        icon: model.type === "anthropic" ? claudeIcon : openAiIcon,
      });
    }
    for (const plugin of plugins) {
      for (const provider of plugin.providers) {
        if (!provider.configured) continue;
        const group = pluginText(provider.displayName, locale) || plugin.name;
        for (const model of provider.models.filter((model) => model.enabled)) {
          options.push({ value: model.id, label: model.displayName, group,
            iconSrc: model.icon || undefined, icon: model.icon ? undefined : flatColorOrganizationIcon });
        }
      }
    }
    return options;
  }, [models, plugins, locale]);

  const save = async () => {
    try {
      if (draft.mode === "custom" && !draft.address.trim()) throw new Error(t("TAB 服务地址不能为空"));
      if (draft.mode === "builtin" && !options.some((option) => option.value === draft.model_id)) {
        throw new Error(t("请选择可用的 TAB 模型"));
      }
      setSaving(true);
      const saved = await api.setTabSettings({ ...draft, address: draft.address.trim() });
      setSettings(saved);
      setDraft(saved);
      setEditing(false);
      message(t("TAB 设置已保存"));
    } catch (cause) {
      message(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  return <TabSettingsCard settings={settings} draft={draft} options={options}
    editing={editing} saving={saving} onDraftChange={setDraft}
    onEdit={() => { if (settings) { setDraft(settings); setEditing(true); } }}
    onCancel={() => { if (settings) setDraft(settings); setEditing(false); }}
    onSave={() => void save()} />;
}
