import React from "react";

interface ToggleProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label?: string;
  description?: string;
  disabled?: boolean;
  codeHint?: string;
  id?: string;
}

export const Toggle: React.FC<ToggleProps> = ({
  checked,
  onChange,
  label,
  description,
  disabled = false,
  codeHint,
  id,
}) => {
  const generatedId = React.useId();
  const buttonId = id ?? generatedId;

  const switchEl = (
    <button
      id={buttonId}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label ?? "Alternar opção"}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="relative inline-flex h-[22px] w-[40px] shrink-0 items-center rounded-full border transition-all duration-150 disabled:opacity-45 disabled:cursor-not-allowed"
      style={{
        backgroundColor: checked ? "var(--v-accent)" : "var(--v-surface-alt)",
        borderColor: checked ? "var(--v-accent)" : "var(--v-border)",
      }}
    >
      <span
        className="inline-block h-[16px] w-[16px] rounded-full shadow-sm transition-transform duration-150"
        style={{
          backgroundColor: checked ? "var(--v-bg)" : "var(--v-muted)",
          transform: checked ? "translateX(20px)" : "translateX(2px)",
        }}
      />
    </button>
  );

  if (!label && !description) {
    return switchEl;
  }

  return (
    <div
      className={`flex items-start justify-between gap-4 rounded-xl border border-transparent px-3 py-2.5 transition-colors ${
        disabled ? "opacity-60" : "hover:bg-surface-alt"
      }`}
    >
      <label
        htmlFor={buttonId}
        className={`flex-1 min-w-0 ${disabled ? "cursor-not-allowed" : "cursor-pointer"}`}
      >
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-[13.5px] font-medium text-text leading-snug">
            {label}
          </span>
          {codeHint && (
            <code className="font-mono text-[11px] px-1.5 py-0.5 rounded bg-canvas border border-border text-accent-2">
              {codeHint}
            </code>
          )}
        </div>
        {description && (
          <p className="mt-0.5 text-[12px] text-muted leading-relaxed">
            {description}
          </p>
        )}
      </label>
      <div className="pt-0.5">{switchEl}</div>
    </div>
  );
};
