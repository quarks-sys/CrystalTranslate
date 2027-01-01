import React, { useEffect, useState } from "react";
import { Button } from "./Button";

interface ConfirmButtonProps extends Omit<React.ComponentProps<typeof Button>, "onClick"> {
  /** Shown after the first click; must say what will be lost. */
  confirmLabel: string;
  onConfirm: () => void;
}

/** Needs a second click within 4 seconds, so one stray click cannot delete anything. */
export const ConfirmButton: React.FC<ConfirmButtonProps> = ({
  confirmLabel,
  onConfirm,
  children,
  variant,
  ...rest
}) => {
  const [armed, setArmed] = useState(false);

  useEffect(() => {
    if (!armed) return;
    const timer = window.setTimeout(() => setArmed(false), 4000);
    return () => window.clearTimeout(timer);
  }, [armed]);

  return (
    <Button
      {...rest}
      variant={armed ? "danger" : variant}
      onBlur={() => setArmed(false)}
      onClick={(e) => {
        // Ignore the second half of a double-click.
        if (!armed) {
          setArmed(true);
        } else if (e.detail <= 1) {
          setArmed(false);
          onConfirm();
        }
      }}
    >
      {armed ? confirmLabel : children}
    </Button>
  );
};
