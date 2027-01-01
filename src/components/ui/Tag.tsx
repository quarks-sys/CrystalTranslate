import React from "react";

interface TagProps {
  tone?: "neutral" | "success";
  children: React.ReactNode;
}

/** Small label. Neutral by default; colour only when it reports a state. */
export const Tag: React.FC<TagProps> = ({ tone = "neutral", children }) => (
  <span className={`crystal-tag ${tone === "success" ? "crystal-tag-success" : ""}`}>{children}</span>
);
