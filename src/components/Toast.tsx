import React from "react";
import { AlertTriangle, CheckCircle2, Info, X, XCircle } from "lucide-react";

export type ToastKind = "success" | "warning" | "error" | "info";

export interface ToastMessage {
  id: number;
  kind: ToastKind;
  title: string;
  description?: string;
}

interface ToastContainerProps {
  toasts: ToastMessage[];
  onDismiss: (id: number) => void;
}

const KIND_STYLES: Record<
  ToastKind,
  { icon: React.ComponentType<{ className?: string }>; color: string; tint: string }
> = {
  success: {
    icon: CheckCircle2,
    color: "var(--v-success)",
    tint: "color-mix(in srgb, var(--v-success) 14%, var(--v-surface))",
  },
  warning: {
    icon: AlertTriangle,
    color: "var(--v-warning)",
    tint: "color-mix(in srgb, var(--v-warning) 14%, var(--v-surface))",
  },
  error: {
    icon: XCircle,
    color: "var(--v-danger)",
    tint: "color-mix(in srgb, var(--v-danger) 14%, var(--v-surface))",
  },
  info: {
    icon: Info,
    color: "var(--v-accent-2)",
    tint: "color-mix(in srgb, var(--v-accent-2) 14%, var(--v-surface))",
  },
};

export const ToastContainer: React.FC<ToastContainerProps> = ({
  toasts,
  onDismiss,
}) => {
  if (toasts.length === 0) return null;

  return (
    <div
      className="fixed bottom-4 right-4 z-50 flex flex-col gap-2 w-[360px] max-w-[calc(100vw-2rem)] pointer-events-none"
      aria-live="polite"
      aria-atomic="false"
    >
      {toasts.map((toast) => {
        const meta = KIND_STYLES[toast.kind];
        const Icon = meta.icon;
        return (
          <div
            key={toast.id}
            role={toast.kind === "error" ? "alert" : "status"}
            className="v-toast-enter pointer-events-auto flex items-start gap-3 rounded-xl border px-3.5 py-3 shadow-xl"
            style={{
              backgroundColor: meta.tint,
              borderColor: `color-mix(in srgb, ${meta.color} 42%, var(--v-border))`,
            }}
          >
            <span style={{ color: meta.color }} className="shrink-0 mt-0.5 flex">
              <Icon className="w-4 h-4" />
            </span>
            <div className="flex-1 min-w-0">
              <p className="text-[13px] font-semibold text-text leading-snug">
                {toast.title}
              </p>
              {toast.description && (
                <p className="mt-0.5 text-[12px] text-muted leading-relaxed break-words">
                  {toast.description}
                </p>
              )}
            </div>
            <button
              type="button"
              onClick={() => onDismiss(toast.id)}
              className="p-0.5 rounded text-muted hover:text-text transition-colors shrink-0"
              aria-label="Fechar notificação"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
};
