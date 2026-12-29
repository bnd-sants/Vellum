import React, { useEffect } from "react";
import { X } from "lucide-react";

interface ModalProps {
  open: boolean;
  onClose: () => void;
  title: React.ReactNode;
  maxWidthClass?: string;
  children: React.ReactNode;
}

/** Accessible reusable modal dialog with Escape key handling and backdrop close. */
export const Modal: React.FC<ModalProps> = ({
  open,
  onClose,
  title,
  maxWidthClass = "max-w-lg",
  children,
}) => {
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4"
      style={{ backgroundColor: "rgba(10, 10, 18, 0.72)", backdropFilter: "blur(4px)" }}
      role="dialog"
      aria-modal="true"
      onClick={onClose}
    >
      <div
        className={`v-card w-full ${maxWidthClass} p-5 shadow-2xl space-y-4`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0">{title}</div>
          <button
            type="button"
            onClick={onClose}
            className="text-muted hover:text-text p-1 rounded-md shrink-0"
            aria-label="Fechar"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
        {children}
      </div>
    </div>
  );
};
