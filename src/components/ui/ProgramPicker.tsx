import React, { useState } from "react";
import { Plus, X } from "lucide-react";
import { RunningApp } from "../../lib/types";
import { isTauriRuntime, listRunningApps } from "../../lib/tauriApi";
import { Button } from "./Button";

interface ProgramPickerProps {
  /** Program names such as "Photoshop.exe". */
  value: string[];
  onChange: (next: string[]) => void;
}

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

/** A list of programs. New ones are chosen from what is running, or typed by name. */
export const ProgramPicker: React.FC<ProgramPickerProps> = ({ value, onChange }) => {
  const [running, setRunning] = useState<RunningApp[] | null>(null);
  const [typed, setTyped] = useState("");

  const add = (name: string) => {
    const clean = name.trim();
    if (clean && !value.some((v) => same(v, clean))) onChange([...value, clean]);
  };

  const open = async () => {
    const preview = [{ processName: "Photoshop.exe", title: "海报.psd", elevated: false }];
    setRunning(isTauriRuntime() ? await listRunningApps().catch(() => []) : preview);
  };

  const choices = running?.filter((a) => !value.some((v) => same(v, a.processName)));

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center gap-1.5">
        {value.map((name) => (
          <span key={name} className="crystal-tag">
            <span className="font-mono">{name}</span>
            <button
              type="button"
              onClick={() => onChange(value.filter((v) => v !== name))}
              className="cursor-pointer hover:text-[var(--danger)]"
              aria-label={`移除 ${name}`}
            >
              <X size={12} />
            </button>
          </span>
        ))}
        <Button size="sm" icon={running ? undefined : <Plus size={13} />} onClick={() => (running ? setRunning(null) : void open())}>
          {running ? "收起" : "添加软件"}
        </Button>
      </div>

      {choices && (
        <div className="p-3 space-y-3" style={{ border: "1px solid var(--line)", borderRadius: "var(--r-input)" }}>
          <div className="crystal-scroll max-h-52 overflow-y-auto">
            {choices.length === 0 && <p className="type-caption p-2">没有其他正在运行的软件</p>}
            {choices.map((a) => (
              <button
                key={a.processName}
                type="button"
                onClick={() => add(a.processName)}
                className="w-full flex items-center justify-between gap-4 px-2 py-2 text-left cursor-pointer hover:bg-[var(--accent-soft)]"
                style={{ borderRadius: "var(--r-btn)" }}
              >
                <span className="type-label truncate">{a.title}</span>
                <span className="type-caption font-mono shrink-0">{a.processName}</span>
              </button>
            ))}
          </div>
          <form
            className="flex items-center gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              add(typed);
              setTyped("");
            }}
          >
            <input
              type="text"
              value={typed}
              onChange={(e) => setTyped(e.target.value)}
              placeholder="没有运行的软件，可以在这里写程序名"
              aria-label="程序名"
              className="crystal-input font-mono flex-1"
            />
            <Button type="submit" size="md" disabled={!typed.trim()}>
              添加
            </Button>
          </form>
        </div>
      )}
    </div>
  );
};
