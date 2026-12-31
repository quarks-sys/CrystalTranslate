import React, { useEffect, useState } from "react";
import {
  Clock,
  Copy,
  Download,
  Search,
  Star,
  Trash2,
} from "lucide-react";
import { HistoryRecord } from "../lib/types";
import {
  clearHistory,
  copyToClipboard,
  deleteHistoryItem,
  getHistory,
  isTauriRuntime,
  toggleFavorite,
} from "../lib/tauriApi";
import { Button } from "../components/ui/Button";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { EmptyState } from "../components/ui/EmptyState";

interface HistoryPageProps {
  onToast: (message: string, tone?: "accent" | "success" | "warning" | "danger") => void;
  onJumpToWorkspace: (text: string) => void;
  onStatsChanged: () => void;
}

export const HistoryPage: React.FC<HistoryPageProps> = ({
  onToast,
  onJumpToWorkspace,
  onStatsChanged,
}) => {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<"all" | "fav">("all");
  const [items, setItems] = useState<HistoryRecord[]>([]);
  const [loading, setLoading] = useState(false);

  const load = async () => {
    if (!isTauriRuntime()) {
      setItems([]);
      return;
    }
    setLoading(true);
    try {
      const list = await getHistory({
        query,
        favoritesOnly: filter === "fav",
        limit: 200,
      });
      setItems(list);
    } catch (e) {
      onToast(`加载历史失败：${String(e)}`, "danger");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    const timer = setTimeout(() => {
      void load();
    }, 150);
    return () => clearTimeout(timer);
  }, [query, filter]);

  const handleToggleFav = async (id: string) => {
    if (!isTauriRuntime()) return;
    try {
      const next = await toggleFavorite(id);
      setItems((prev) =>
        prev
          .map((item) => (item.id === id ? { ...item, isFavorite: next } : item))
          .filter((item) => (filter === "fav" ? item.isFavorite : true))
      );
      onStatsChanged();
      onToast(next ? "已加入收藏词句" : "已取消收藏", "accent");
    } catch (e) {
      onToast(String(e), "danger");
    }
  };

  const handleDelete = async (id: string) => {
    if (!isTauriRuntime()) return;
    try {
      await deleteHistoryItem(id);
      setItems((prev) => prev.filter((item) => item.id !== id));
      onStatsChanged();
    } catch (e) {
      onToast(String(e), "danger");
    }
  };

  const handleClearNonFavorites = async () => {
    if (!isTauriRuntime()) return;
    try {
      await clearHistory(true);
      await load();
      onStatsChanged();
      onToast("已清理普通历史记录（已保留收藏词句）", "success");
    } catch (e) {
      onToast(String(e), "danger");
    }
  };

  const handleExportJson = () => {
    if (items.length === 0) {
      onToast("当前没有可导出的记录", "warning");
      return;
    }
    const blob = new Blob([JSON.stringify(items, null, 2)], {
      type: "application/json;charset=utf-8",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `crystal-translate-history-${new Date().toISOString().slice(0, 10)}.json`;
    a.click();
    URL.revokeObjectURL(url);
    onToast(`已导出 ${items.length} 条翻译记录`, "success");
  };

  const handleCopy = async (text: string) => {
    try {
      if (isTauriRuntime()) await copyToClipboard(text);
      else await navigator.clipboard.writeText(text);
      onToast("已复制译文", "success");
    } catch {
      onToast("复制失败", "danger");
    }
  };

  return (
    <div className="space-y-4 pb-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="type-page-title">翻译历史</h1>
          <p className="type-caption mt-0.5">全部记录保存在本机 SQLite，支持即时全文检索与收藏筛选</p>
        </div>
        <div className="flex items-center gap-2">
          <Button size="sm" variant="secondary" icon={<Download size={13} />} onClick={handleExportJson}>
            导出 JSON
          </Button>
          <Button size="sm" variant="danger" icon={<Trash2 size={13} />} onClick={handleClearNonFavorites}>
            清空非收藏
          </Button>
        </div>
      </div>

      {/* Filter & Search Bar */}
      <div className="crystal-surface p-3.5 flex flex-wrap items-center justify-between gap-3">
        <div className="relative flex-1 min-w-[240px]">
          <Search
            size={14}
            className="absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none"
            style={{ color: "var(--text3)" }}
          />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="搜索原文或译文关键词..."
            className="crystal-input pl-9"
          />
        </div>
        <SegmentedControl<"all" | "fav">
          size="xs"
          value={filter}
          onChange={setFilter}
          options={[
            { value: "all", label: "全部记录" },
            { value: "fav", label: "仅看收藏" },
          ]}
        />
      </div>

      {/* Hairline Borderless List (Crystal UI Spec 6.2) */}
      <div className="crystal-surface overflow-hidden">
        {loading ? (
          <div className="p-6 space-y-3 animate-shimmer-pulse">
            <div className="h-10 rounded-lg" style={{ background: "var(--line)" }} />
            <div className="h-10 rounded-lg" style={{ background: "var(--line)" }} />
          </div>
        ) : items.length === 0 ? (
          <EmptyState
            icon={<Clock size={20} />}
            title={filter === "fav" ? "暂无收藏的翻译词句" : "还没有翻译历史"}
            description={
              filter === "fav"
                ? "在历史记录中点击星标即可收藏高频表达与生词"
                : "在任意软件中按住快捷键划选文字，或在工作台试译后会自动记录在这里"
            }
            actions={
              <Button
                variant="primary"
                size="sm"
                onClick={() => onJumpToWorkspace("按住快捷键并选取文字，即可体验极速划词翻译。")}
              >
                去工作台试译一句
              </Button>
            }
          />
        ) : (
          <div>
            {items.map((item) => (
              <div
                key={item.id}
                className="px-5 py-3.5 flex items-start justify-between gap-4 transition-colors hover:bg-[color-mix(in_srgb,var(--text)_3.5%,transparent)]"
                style={{ borderBottom: "1px solid var(--line-subtle)" }}
              >
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex flex-wrap items-center gap-2 text-[11.5px]" style={{ color: "var(--text3)" }}>
                    <span
                      className="px-1.5 py-0.5 font-medium"
                      style={{
                        borderRadius: "var(--r-pill)",
                        background: "var(--accent-soft)",
                        color: "var(--accent-text)",
                      }}
                    >
                      {item.detectedLang} → {item.targetLang}
                    </span>
                    <span>{item.engineLabel}</span>
                    {item.sourceApp && <span>· {item.sourceApp}</span>}
                    <span className="tabular-nums">
                      · {new Date(item.createdAt).toLocaleString("zh-CN", { hour12: false })}
                    </span>
                  </div>
                  <p className="selectable-text text-[12.5px] line-clamp-2" style={{ color: "var(--text2)" }}>
                    {item.sourceText}
                  </p>
                  <p className="selectable-text text-[13.5px] font-medium leading-relaxed" style={{ color: "var(--text)" }}>
                    {item.translatedText}
                  </p>
                </div>

                <div className="flex items-center gap-1 shrink-0 pt-1">
                  <button
                    type="button"
                    onClick={() => void handleToggleFav(item.id)}
                    className="w-7 h-7 flex items-center justify-center cursor-pointer hover:bg-[var(--accent-soft)]"
                    style={{
                      borderRadius: "var(--r-pill)",
                      color: item.isFavorite ? "var(--warning)" : "var(--text3)",
                    }}
                    title={item.isFavorite ? "取消收藏" : "收藏"}
                  >
                    <Star size={14} fill={item.isFavorite ? "currentColor" : "none"} />
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleCopy(item.translatedText)}
                    className="w-7 h-7 flex items-center justify-center cursor-pointer hover:bg-[var(--accent-soft)]"
                    style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
                    title="复制译文"
                  >
                    <Copy size={13} />
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleDelete(item.id)}
                    className="w-7 h-7 flex items-center justify-center cursor-pointer hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                    style={{ borderRadius: "var(--r-pill)", color: "var(--text3)" }}
                    title="删除记录"
                  >
                    <Trash2 size={13} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
