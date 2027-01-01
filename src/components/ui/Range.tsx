import React from "react";

interface RangeProps {
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (e: React.ChangeEvent<HTMLInputElement>) => void;
  ariaLabel?: string;
}

export const Range: React.FC<RangeProps> = ({ value, min, max, step, onChange, ariaLabel }) => (
  <input
    type="range"
    aria-label={ariaLabel}
    min={min}
    max={max}
    step={step}
    value={value}
    onChange={onChange}
    className="crystal-range"
    style={{ "--fill": `${((value - min) / (max - min)) * 100}%` } as React.CSSProperties}
  />
);
