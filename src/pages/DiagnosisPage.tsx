import React, { useEffect, useState } from "react";
import { AlertTriangle, Check, Copy, RefreshCw, X } from "lucide-react";
import { DiagnosisCheck } from "../lib/types";
import { copyToClipboard, isTauriRuntime, runDiagnosis } from "../lib/tauriApi";
import { Button } from "../components/ui/Button";

interface DiagnosisPageProps {
  version: string;
  onToast: (message: string, tone?: "accent" | "success" | "warning" | "danger") => void;
}

const MARKS = {
  ok: { icon: <Check size={16} />, color: "var(--success)", word: "正常" },
  warn: { icon: <AlertTriangle size={16} />, color: "var(--warning)", word: "注意" },
  bad: { icon: <X size={16} />, color: "var(--danger)", word: "有问题" },
};

const PREVIEW: DiagnosisCheck[] = [
  { title: "总开关", status: "ok", message: "已开启" },
  { title: "快捷键", status: "bad", message: "Alt+Q 被其他软件占用，请到「划词与语言」换一个" },
  { title: "管理员权限的软件", status: "warn", message: "这些软件用了管理员权限，按了不会有反应：Taskmgr.exe" },
];

/** "I press the key and nothing happens": finds out why, in plain words. */
export const DiagnosisPage: React.FC<DiagnosisPageProps> = ({ version, onToast }) => {
  const [checks, setChecks] = useState<DiagnosisCheck[] | null>(null);
  const [running, setRunning] = useState(false);

  const run = async () => {
    setRunning(true);
    try {
      setChecks(isTauriRuntime() ? await runDiagnosis() : PREVIEW);
    } catch (e) {
      onToast(`检查没有完成：${String(e)}`, "danger");
    } finally {
      setRunning(false);
    }
  };

  useEffect(() => {
    void run();
  }, []);

  const copyReport = async () => {
    if (!checks) return;
    const lines = checks.map((c) => `[${MARKS[c.status].word}] ${c.title}：${c.message}`);
    const report = [`晶译 ${version} 自检`, ...lines].join("\n");
    try {
      if (isTauriRuntime()) await copyToClipboard(report);
      else await navigator.clipboard.writeText(report);
      onToast("已复制，可以发给帮你解决问题的人", "success");
    } catch {
      onToast("复制失败", "danger");
    }
  };

  const problems = checks?.filter((c) => c.status === "bad").length ?? 0;
  const warnings = checks?.filter((c) => c.status === "warn").length ?? 0;
  const summary = running
    ? "正在检查，大约需要几秒…"
    : !checks
      ? "还没有检查"
      : problems > 0
        ? `找到 ${problems} 个问题，照下面说的做就能解决`
        : warnings > 0
          ? "可以正常使用，有几点要留意"
          : "一切正常。请先选中文字，再按一下快捷键";

  return (
    <div className="space-y-4 pb-6">
      <div className="flex flex-wrap items-start justify-between gap-3 pb-2">
        <div>
          <h1 className="type-page-title">按了没反应？</h1>
          <p className="type-body mt-1" role="status">
            {summary}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button size="sm" variant="ghost" icon={<Copy size={14} />} disabled={!checks || running} onClick={() => void copyReport()}>
            复制结果
          </Button>
          <Button
            size="sm"
            icon={<RefreshCw size={14} className={running ? "animate-spin" : ""} />}
            disabled={running}
            onClick={() => void run()}
          >
            重新检查
          </Button>
        </div>
      </div>

      {checks && (
        <section className="crystal-surface px-5 py-1" style={{ opacity: running ? 0.5 : 1 }}>
          {checks.map((c) => (
            <div key={c.title} className="setting-row flex items-start gap-3 py-3">
              <span className="mt-0.5 shrink-0" style={{ color: MARKS[c.status].color }} title={MARKS[c.status].word}>
                {MARKS[c.status].icon}
              </span>
              <div className="min-w-0">
                <div className="type-label">{c.title}</div>
                <div className="type-caption mt-1 selectable-text">{c.message}</div>
              </div>
            </div>
          ))}
        </section>
      )}

      <p className="type-caption">
        还是不行？在同一个软件里先选中文字，再按快捷键，看看右下角有没有弹出通知，通知里会写原因。复制的结果里没有你翻译过的内容。
      </p>
    </div>
  );
};
