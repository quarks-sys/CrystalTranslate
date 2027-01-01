import React from "react";
import { Range } from "./Range";
import { Switch } from "./Switch";

interface SettingRowProps {
  title: string;
  description?: React.ReactNode;
  /** The control, right-aligned so every row in a section lines up. */
  children: React.ReactNode;
}

export const SettingRow: React.FC<SettingRowProps> = ({ title, description, children }) => (
  <div className="setting-row flex items-center justify-between gap-6 py-3">
    <div className="min-w-0">
      <div className="type-label">{title}</div>
      {description && <div className="type-caption mt-1">{description}</div>}
    </div>
    <div className="shrink-0">{children}</div>
  </div>
);

interface SettingToggleRowProps {
  title: string;
  description?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

export const SettingToggleRow: React.FC<SettingToggleRowProps> = ({
  title,
  description,
  checked,
  onChange,
}) => (
  <SettingRow title={title} description={description}>
    <Switch checked={checked} onChange={onChange} ariaLabel={title} />
  </SettingRow>
);

interface SettingRangeRowProps {
  title: string;
  description?: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (value: number) => void;
}

export const SettingRangeRow: React.FC<SettingRangeRowProps> = ({
  title,
  description,
  value,
  onChange,
  ...range
}) => (
  <SettingRow title={title} description={description}>
    <div className="w-[240px] flex items-center gap-3">
      <Range {...range} ariaLabel={title} value={value} onChange={(e) => onChange(Number(e.target.value))} />
      <span className="type-label tabular-nums w-12 text-right shrink-0">{value}px</span>
    </div>
  </SettingRow>
);
