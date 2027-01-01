export interface SwipeBackOptions {
  enabled?: boolean;
  clientRendered?: boolean;
  rtl?: boolean;
  onSwipeBack: () => void;
}

interface PointerLikeEvent {
  pointerType?: string;
  clientX: number;
  clientY: number;
  defaultPrevented?: boolean;
  pointerId?: number;
}

type Listener = (event: PointerLikeEvent) => void;

export function attachSwipeBack(
  element: HTMLElement | EventTarget,
  options: SwipeBackOptions,
): () => void {
  if (options.enabled === false || options.clientRendered === false) {
    return () => {};
  }

  let start: { x: number; y: number; pointerId?: number } | null = null;

  const isEdgeStart = (clientX: number): boolean => {
    if (clientX < 20) return true;
    const width =
      typeof window !== "undefined" && typeof window.innerWidth === "number"
        ? window.innerWidth
        : 1024;
    return clientX >= width - 20;
  };

  const onPointerDown: Listener = (event) => {
    if (event.pointerType !== "touch") return;
    if (event.defaultPrevented) return;
    if (isEdgeStart(event.clientX)) return;
    start = { x: event.clientX, y: event.clientY, pointerId: event.pointerId };
  };

  const onPointerUp: Listener = (event) => {
    if (event.pointerType !== "touch") return;
    if (!start) return;
    if (event.pointerId !== undefined && start.pointerId !== undefined && event.pointerId !== start.pointerId) return;
    const dx = event.clientX - start.x;
    const dy = event.clientY - start.y;
    start = null;
    if (Math.abs(dx) < 60) return;
    if (Math.abs(dx) <= Math.abs(dy)) return;
    const towardTrailing = options.rtl ? dx < 0 : dx > 0;
    if (towardTrailing) options.onSwipeBack();
  };

  const onPointerCancel: Listener = () => {
    start = null;
  };

  element.addEventListener("pointerdown", onPointerDown as unknown as EventListener);
  element.addEventListener("pointerup", onPointerUp as unknown as EventListener);
  element.addEventListener("pointercancel", onPointerCancel as unknown as EventListener);

  return () => {
    element.removeEventListener("pointerdown", onPointerDown as unknown as EventListener);
    element.removeEventListener("pointerup", onPointerUp as unknown as EventListener);
    element.removeEventListener("pointercancel", onPointerCancel as unknown as EventListener);
    start = null;
  };
}

export default attachSwipeBack;
