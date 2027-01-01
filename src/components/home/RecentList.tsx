import React, { useEffect, useState } from "react";
import { HistoryRecord } from "../../lib/types";
import { copyToClipboard, getHistory, isTauriRuntime } from "../../lib/tauriApi";
import { Button } from "../ui/Button";

interface RecentListProps {
  saveHistory: boolean;
  onShowAll: () => void;
  onToast: (message: string, tone?: "success" | "danger") => void;
}

export const RecentList: React.FC<RecentListProps> = ({ saveHistory, onShowAll, onToast }) => {
  const [items, setItems] = useState<HistoryRecord[]>([]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const load = () => void getHistory({ limit: 5 }).then(setItems).catch(() => {});
    load();
    // Translations happen in other programs, so refresh when the user comes back
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, []);

  const copy = async (text: string) => {
    try {
      await copyToClipboard(text);
      onToast("已复制原文", "success");
    } catch {
      onToast("复制失败，请再试一次", "danger");
    }
  };

  return (
    <section className="crystal-surface px-5 pt-4 pb-1">
      <div className="flex items-center justify-between pb-2">
        <h2 className="type-section-title">最近翻译</h2>
        {items.length > 0 && (
          <Button size="xs" variant="ghost" onClick={onShowAll}>
            全部记录
          </Button>
        )}
      </div>
      {items.length === 0 ? (
        <p className="type-caption pb-4">
          {saveHistory ? "翻译过的内容会出现在这里" : "已关闭保存历史，可以在高级设置里打开"}
        </p>
      ) : (
        items.map((item) => (
          <div key={item.id} className="setting-row flex items-center justify-between gap-4 py-3">
            <div className="min-w-0">
              <p className="type-label truncate">{item.sourceText}</p>
              <p className="type-caption truncate mt-1">{item.translatedText}</p>
            </div>
            <Button size="xs" className="shrink-0" onClick={() => void copy(item.sourceText)}>
              复制原文
            </Button>
          </div>
        ))
      )}
    </section>
  );
};
