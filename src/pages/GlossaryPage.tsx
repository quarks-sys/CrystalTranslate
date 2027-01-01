import React, { useEffect, useState } from "react";
import { BookMarked, Plus, Trash2 } from "lucide-react";
import { GlossaryItem } from "../lib/types";
import {
  deleteGlossaryItem,
  getGlossary,
  isTauriRuntime,
  upsertGlossaryItem,
} from "../lib/tauriApi";
import { formatLang } from "../lib/defaults";
import { Button } from "../components/ui/Button";
import { PortalSelect } from "../components/ui/PortalSelect";
import { Tag } from "../components/ui/Tag";
import { EmptyState } from "../components/ui/EmptyState";

interface GlossaryPageProps {
  onToast: (message: string, tone?: "accent" | "success" | "warning" | "danger") => void;
  onStatsChanged: () => void;
}

export const GlossaryPage: React.FC<GlossaryPageProps> = ({
  onToast,
  onStatsChanged,
}) => {
  const [items, setItems] = useState<GlossaryItem[]>([]);
  const [sourceTerm, setSourceTerm] = useState("");
  const [targetTerm, setTargetTerm] = useState("");
  const [targetLang, setTargetLang] = useState("all");
  const [note, setNote] = useState("");

  const load = async () => {
    if (!isTauriRuntime()) return;
    try {
      setItems(await getGlossary());
    } catch (e) {
      onToast(String(e), "danger");
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!sourceTerm.trim() || !targetTerm.trim()) {
      onToast("请填写原文术语与期望译文", "warning");
      return;
    }
    if (!isTauriRuntime()) {
      setItems((prev) => [
        {
          id: String(Date.now()),
          sourceTerm: sourceTerm.trim(),
          targetTerm: targetTerm.trim(),
          targetLang,
          note: note.trim(),
          createdAt: Date.now(),
        },
        ...prev,
      ]);
      setSourceTerm("");
      setTargetTerm("");
      setNote("");
      return;
    }
    try {
      const created = await upsertGlossaryItem({
        sourceTerm: sourceTerm.trim(),
        targetTerm: targetTerm.trim(),
        targetLang,
        note: note.trim(),
      });
      setItems((prev) => [created, ...prev]);
      setSourceTerm("");
      setTargetTerm("");
      setNote("");
      onStatsChanged();
      onToast("已添加自定义术语规则", "success");
    } catch (err) {
      onToast(String(err), "danger");
    }
  };

  const handleDelete = async (id: string) => {
    if (!isTauriRuntime()) {
      setItems((prev) => prev.filter((x) => x.id !== id));
      return;
    }
    try {
      await deleteGlossaryItem(id);
      setItems((prev) => prev.filter((x) => x.id !== id));
      onStatsChanged();
      onToast("已移除术语", "accent");
    } catch (err) {
      onToast(String(err), "danger");
    }
  };

  return (
    <div className="space-y-4 pb-6">
      <div className="pb-2">
        <h1 className="type-page-title">术语库</h1>
        <p className="type-body mt-1">规定某个词必须怎么翻译，例如人名、产品名</p>
      </div>

      {/* Add Term Form */}
      <form onSubmit={handleAdd} className="crystal-surface px-5 py-4 space-y-3">
        <h2 className="type-section-title">添加术语</h2>

        <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
          <input
            type="text"
            value={sourceTerm}
            onChange={(e) => setSourceTerm(e.target.value)}
            placeholder="原文，如 液态玻璃"
            className="crystal-input"
          />
          <input
            type="text"
            value={targetTerm}
            onChange={(e) => setTargetTerm(e.target.value)}
            placeholder="译文，如 Liquid Glass"
            className="crystal-input"
          />
          <PortalSelect
            value={targetLang}
            onChange={setTargetLang}
            options={[
              { value: "all", label: "全部目标语言" },
              { value: "en", label: "仅译为英文时" },
              { value: "zh-TW", label: "仅译为台湾繁体时" },
              { value: "zh-Hans", label: "仅译为简体中文时" },
            ]}
          />
          <div className="flex items-center gap-2">
            <input
              type="text"
              value={note}
              onChange={(e) => setNote(e.target.value)}
              placeholder="备注（可选）"
              className="crystal-input flex-1"
            />
            <Button type="submit" variant="primary" size="md" icon={<Plus size={14} />}>
              添加
            </Button>
          </div>
        </div>
      </form>

      {/* Glossary Table */}
      <div className="crystal-surface overflow-hidden">
        {items.length === 0 ? (
          <EmptyState
            icon={<BookMarked size={20} />}
            title="术语库还是空的"
            description="添加后，翻译时会按你写的来"
            actions={
              <Button
                variant="secondary"
                size="sm"
                onClick={() => {
                  setSourceTerm("液态玻璃");
                  setTargetTerm("Liquid Glass");
                  setTargetLang("en");
                  setNote("设计术语");
                }}
              >
                填入示例术语
              </Button>
            }
          />
        ) : (
          <div>
            {items.map((item) => (
              <div
                key={item.id}
                className="setting-row px-5 py-3 flex items-center justify-between gap-4 transition-colors hover:bg-[color-mix(in_srgb,var(--text)_3.5%,transparent)]"
              >
                <div className="flex flex-wrap items-center gap-3 min-w-0">
                  <span className="text-[14px]" style={{ color: "var(--text2)" }}>
                    {item.sourceTerm}
                  </span>
                  <span className="text-[12px]" style={{ color: "var(--text3)" }}>
                    →
                  </span>
                  <span className="text-[14px] font-semibold" style={{ color: "var(--text)" }}>
                    {item.targetTerm}
                  </span>
                  <Tag>{formatLang(item.targetLang)}</Tag>
                  {item.note && (
                    <span className="text-[12px]" style={{ color: "var(--text3)" }}>
                      {item.note}
                    </span>
                  )}
                </div>

                <button
                  type="button"
                  onClick={() => void handleDelete(item.id)}
                  className="w-7 h-7 flex items-center justify-center cursor-pointer hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                  style={{ borderRadius: "var(--r-pill)", color: "var(--text3)" }}
                  title="删除术语"
                  aria-label="删除术语"
                >
                  <Trash2 size={13} />
                </button>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
