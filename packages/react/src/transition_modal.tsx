"use client";

import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import type { SheetDetent } from "./transition.js";

export type AdaptiveFallback = "sheet" | "full_screen" | "alert";

export interface ModalBaseProps {
  open: boolean;
  onDismiss: () => void;
  children?: ReactNode;
  labelledBy?: string;
  ariaLabel?: string;
  "aria-label"?: string;
}

export interface TransitionSheetProps extends ModalBaseProps {
  detents?: SheetDetent[];
  interactiveDismiss?: boolean;
}

export interface TransitionFullScreenModalProps extends ModalBaseProps {}

export interface TransitionPopoverProps extends ModalBaseProps {
  anchorKey: string;
  adaptiveFallback?: AdaptiveFallback;
  detents?: SheetDetent[];
  interactiveDismiss?: boolean;
}

export interface TransitionAlertDialogProps extends ModalBaseProps {}

const FOCUSABLE_SELECTOR =
  'a[href], button:not([disabled]), textarea:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])';

export function detentHeightPx(detent: SheetDetent, viewportHeight: number): number {
  switch (detent.kind) {
    case "medium":
      return viewportHeight * 0.5;
    case "large":
      return viewportHeight * 0.9;
    case "fraction":
      return (viewportHeight * detent.basis_points) / 10000;
    case "fixed_height":
      return detent.points;
  }
}

export function viewportHeight(): number {
  const height = typeof window !== "undefined" ? window.innerHeight : undefined;
  return typeof height === "number" && Number.isFinite(height) && height > 0 ? height : 800;
}

export function prefersReducedMotion(): boolean {
  try {
    return (
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    );
  } catch {
    return false;
  }
}

function resolveLabel(
  props: Pick<ModalBaseProps, "labelledBy" | "ariaLabel" | "aria-label">,
): { ariaLabelledBy?: string; ariaLabel?: string } {
  const ariaLabel = props.ariaLabel ?? props["aria-label"];
  return {
    ariaLabelledBy: props.labelledBy,
    ariaLabel: ariaLabel ?? (props.labelledBy ? undefined : "Dialog"),
  };
}

function focusableElements(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
    (el) => !el.hasAttribute("disabled") && el.offsetParent !== null || el === document.activeElement || true,
  );
}

function useModalBehavior(
  open: boolean,
  onDismiss: () => void,
  containerRef: React.RefObject<HTMLElement | null>,
  options: { dismissOnEscape?: boolean } = {},
) {
  const dismissOnEscape = options.dismissOnEscape ?? true;
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const onDismissRef = useRef(onDismiss);
  onDismissRef.current = onDismiss;
  const [reducedMotion, setReducedMotion] = useState(false);

  useEffect(() => {
    if (!open) return;
    setReducedMotion(prefersReducedMotion());
    previousFocusRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const container = containerRef.current;
    if (container) {
      const focusables = focusableElements(container);
      const target = focusables[0] ?? container;
      target.focus();
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && dismissOnEscape) {
        event.preventDefault();
        onDismissRef.current();
        return;
      }
      if (event.key !== "Tab" || !container) return;
      const focusables = focusableElements(container);
      if (focusables.length === 0) {
        event.preventDefault();
        container.focus();
        return;
      }
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const active = document.activeElement as HTMLElement | null;
      if (event.shiftKey) {
        if (!active || active === first || !container.contains(active)) {
          event.preventDefault();
          last.focus();
        }
      } else if (!active || active === last || !container.contains(active)) {
        event.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", onKeyDown, true);
    return () => {
      document.removeEventListener("keydown", onKeyDown, true);
      const previous = previousFocusRef.current;
      if (previous && document.contains(previous)) previous.focus();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, dismissOnEscape]);

  // Restore focus when open transitions true -> false, not only on unmount.
  // The main effect's cleanup also restores focus; this is idempotent.
  useEffect(() => {
    if (!open) {
      const previous = previousFocusRef.current;
      if (previous && document.contains(previous)) previous.focus();
    }
  }, [open]);

  const handleKeyDown = useCallback(
    (event: ReactKeyboardEvent) => {
      // Document listener handles Tab/Escape; this keeps behaviour when
      // events are dispatched directly on the container in tests.
      if (event.key === "Escape" && dismissOnEscape) {
        event.preventDefault();
        onDismiss();
      }
    },
    [dismissOnEscape, onDismiss],
  );

  return { reducedMotion, handleKeyDown };
}

function shellStyle(reducedMotion: boolean, extra: CSSProperties = {}): CSSProperties {
  return {
    colorScheme: "light dark",
    color: "currentColor",
    backgroundColor: "Canvas",
    transition: reducedMotion ? "opacity 100ms linear" : "transform 200ms ease-in-out, opacity 200ms ease-in-out",
    ...extra,
  };
}

function Backdrop({
  onOutside,
  testId,
}: {
  onOutside?: () => void;
  testId: string;
}) {
  return (
    <div
      data-testid={testId}
      aria-hidden="true"
      onMouseDown={(e: ReactMouseEvent) => {
        if (e.target === e.currentTarget && onOutside) onOutside();
      }}
      onClick={(e: ReactMouseEvent) => {
        if (e.target === e.currentTarget && onOutside) onOutside();
      }}
      style={{
        position: "fixed",
        inset: 0,
        backgroundColor: "rgba(0, 0, 0, 0.4)",
        colorScheme: "light dark",
      }}
    />
  );
}

export function TransitionSheet({
  open,
  onDismiss,
  detents = [{ kind: "medium" }, { kind: "large" }],
  interactiveDismiss = true,
  children,
  ...labelProps
}: TransitionSheetProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [detentIndex, setDetentIndex] = useState(0);
  const [dragOffset, setDragOffset] = useState(0);
  const dragStartRef = useRef<number | null>(null);
  const dragOffsetRef = useRef(0);
  const detentIndexRef = useRef(0);
  const { reducedMotion, handleKeyDown } = useModalBehavior(open, onDismiss, containerRef);

  useEffect(() => {
    if (open) {
      setDetentIndex(0);
      detentIndexRef.current = 0;
      setDragOffset(0);
      dragOffsetRef.current = 0;
      dragStartRef.current = null;
    }
  }, [open]);

  const vh = viewportHeight();
  const heights = detents.map((d) => detentHeightPx(d, vh));
  const currentHeight = (heights[detentIndex] ?? vh * 0.5) - dragOffset;
  const smallest = heights.length > 0 ? Math.min(...heights) : vh * 0.5;
  const { ariaLabelledBy, ariaLabel } = resolveLabel(labelProps);

  const finishDrag = useCallback(() => {
    if (dragStartRef.current === null) return;
    dragStartRef.current = null;
    // Read the ref: state may not have flushed when mouseup fires in the
    // same turn as mousemove.
    const offset = dragOffsetRef.current;
    dragOffsetRef.current = 0;
    setDragOffset(0);
    const current = heights[detentIndexRef.current] ?? smallest;
    if (interactiveDismiss && offset > 0 && current - offset < smallest - 40) {
      onDismiss();
      return;
    }
    const projected = current - offset;
    let best = 0;
    let bestDist = Infinity;
    heights.forEach((h, i) => {
      const dist = Math.abs(h - projected);
      if (dist < bestDist) {
        bestDist = dist;
        best = i;
      }
    });
    detentIndexRef.current = best;
    setDetentIndex(best);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [heights, smallest, interactiveDismiss, onDismiss]);

  const startDrag = (clientY: number) => {
    dragStartRef.current = clientY;
    dragOffsetRef.current = 0;
    setDragOffset(0);
  };
  const moveDrag = (clientY: number) => {
    if (dragStartRef.current !== null) {
      const offset = clientY - dragStartRef.current;
      dragOffsetRef.current = offset;
      setDragOffset(offset);
    }
  };

  if (!open) return null;

  return (
    <>
      <Backdrop
        testId="transition-modal-backdrop"
        onOutside={interactiveDismiss ? onDismiss : undefined}
      />
      <div
        ref={containerRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={ariaLabelledBy}
        aria-label={ariaLabel}
        tabIndex={-1}
        data-testid="transition-sheet"
        onKeyDown={handleKeyDown}
        style={shellStyle(reducedMotion, {
          position: "fixed",
          left: 0,
          right: 0,
          bottom: 0,
          height: `${Math.max(0, currentHeight)}px`,
          transform: reducedMotion ? undefined : dragOffset ? `translateY(${dragOffset}px)` : undefined,
          opacity: 1,
          borderTopLeftRadius: 16,
          borderTopRightRadius: 16,
          boxShadow: "0 -4px 24px rgba(0,0,0,0.25)",
          overflow: "auto",
          zIndex: 1000,
        })}
      >
        <div
          data-testid="transition-sheet-handle"
          aria-label="Drag to resize sheet"
          tabIndex={0}
          onPointerDown={(e: ReactPointerEvent) => startDrag(e.clientY)}
          onPointerMove={(e: ReactPointerEvent) => moveDrag(e.clientY)}
          onPointerUp={finishDrag}
          onMouseDown={(e: ReactMouseEvent) => startDrag(e.clientY)}
          onMouseMove={(e: ReactMouseEvent) => moveDrag(e.clientY)}
          onMouseUp={finishDrag}
          style={{
            width: 48,
            height: 6,
            margin: "10px auto",
            borderRadius: 3,
            backgroundColor: "currentColor",
            opacity: 0.4,
            cursor: "grab",
            touchAction: "none",
          }}
        />
        {children}
      </div>
    </>
  );
}

export function TransitionFullScreenModal({
  open,
  onDismiss,
  children,
  ...labelProps
}: TransitionFullScreenModalProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const { reducedMotion, handleKeyDown } = useModalBehavior(open, onDismiss, containerRef);
  if (!open) return null;
  const { ariaLabelledBy, ariaLabel } = resolveLabel(labelProps);
  return (
    <>
      <Backdrop testId="transition-modal-backdrop" />
      <div
        ref={containerRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={ariaLabelledBy}
        aria-label={ariaLabel}
        tabIndex={-1}
        data-testid="transition-full-screen-modal"
        onKeyDown={handleKeyDown}
        style={shellStyle(reducedMotion, {
          position: "fixed",
          inset: 0,
          overflow: "auto",
          zIndex: 1000,
        })}
      >
        {children}
      </div>
    </>
  );
}

export function TransitionAlertDialog({
  open,
  onDismiss,
  children,
  ...labelProps
}: TransitionAlertDialogProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const { reducedMotion, handleKeyDown } = useModalBehavior(open, onDismiss, containerRef);
  if (!open) return null;
  const { ariaLabelledBy, ariaLabel } = resolveLabel(labelProps);
  return (
    <>
      <Backdrop testId="transition-modal-backdrop" />
      <div
        ref={containerRef}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby={ariaLabelledBy}
        aria-label={ariaLabel}
        tabIndex={-1}
        data-testid="transition-alert-dialog"
        onKeyDown={handleKeyDown}
        style={shellStyle(reducedMotion, {
          position: "fixed",
          inset: 0,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          zIndex: 1000,
        })}
      >
        <div style={{ backgroundColor: "Canvas", color: "currentColor", padding: 24, maxWidth: 480, width: "90%" }}>
          {children}
        </div>
      </div>
    </>
  );
}

function escapeCssValue(value: string): string {
  if (typeof CSS !== "undefined" && typeof CSS.escape === "function") {
    return CSS.escape(value);
  }
  return value.replace(/[^a-zA-Z0-9_-]/g, (ch) => `\\${ch}`);
}

export function TransitionPopover({
  open,
  onDismiss,
  anchorKey,
  adaptiveFallback = "sheet",
  detents,
  interactiveDismiss = true,
  children,
  ...labelProps
}: TransitionPopoverProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const { reducedMotion, handleKeyDown } = useModalBehavior(open, onDismiss, containerRef);
  const [anchorRect, setAnchorRect] = useState<{ top: number; left: number } | null>(null);
  const [anchorMissing, setAnchorMissing] = useState(false);

  useEffect(() => {
    if (!open) return;
    const anchor =
      document.querySelector(`[data-aid-anchor="${escapeCssValue(anchorKey)}"]`) ??
      document.getElementById(anchorKey);
    if (!anchor) {
      setAnchorMissing(true);
      return;
    }
    setAnchorMissing(false);
    const rect = anchor.getBoundingClientRect();
    setAnchorRect({ top: rect.bottom, left: rect.left });
  }, [open, anchorKey]);

  if (!open) return null;
  if (anchorMissing) {
    if (adaptiveFallback === "full_screen") {
      return (
        <TransitionFullScreenModal open onDismiss={onDismiss} {...labelProps}>
          {children}
        </TransitionFullScreenModal>
      );
    }
    if (adaptiveFallback === "alert") {
      return (
        <TransitionAlertDialog open onDismiss={onDismiss} {...labelProps}>
          {children}
        </TransitionAlertDialog>
      );
    }
    return (
      <TransitionSheet open onDismiss={onDismiss} detents={detents} interactiveDismiss={interactiveDismiss} {...labelProps}>
        {children}
      </TransitionSheet>
    );
  }
  const { ariaLabelledBy, ariaLabel } = resolveLabel(labelProps);
  return (
    <>
      <Backdrop testId="transition-modal-backdrop" onOutside={onDismiss} />
      <div
        ref={containerRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={ariaLabelledBy}
        aria-label={ariaLabel}
        tabIndex={-1}
        data-testid="transition-popover"
        onKeyDown={handleKeyDown}
        style={shellStyle(reducedMotion, {
          position: "fixed",
          top: anchorRect ? anchorRect.top + 8 : 16,
          left: anchorRect ? anchorRect.left : 16,
          minWidth: 200,
          maxWidth: 360,
          zIndex: 1000,
          boxShadow: "0 8px 24px rgba(0,0,0,0.25)",
          borderRadius: 12,
          padding: 16,
        })}
      >
        {children}
      </div>
    </>
  );
}
