/**
 * Where to put a floating menu next to its trigger, in viewport pixels (for position: fixed /
 * top-layer popovers). Prefers below and right-aligned to the trigger; flips above when there
 * is no room below, and clamps inside the viewport with a small margin.
 */
export interface Rect {
  top: number;
  left: number;
  right: number;
  bottom: number;
}
export interface Size {
  width: number;
  height: number;
}

export function menuPosition(anchor: Rect, menu: Size, viewport: Size, gap = 6, margin = 8): { top: number; left: number } {
  const below = anchor.bottom + gap;
  const above = anchor.top - gap - menu.height;
  const fitsBelow = below + menu.height <= viewport.height - margin;
  const fitsAbove = above >= margin;
  let top = fitsBelow || !fitsAbove ? below : above;
  top = Math.min(Math.max(margin, top), Math.max(margin, viewport.height - margin - menu.height));

  let left = anchor.right - menu.width;
  left = Math.min(Math.max(margin, left), Math.max(margin, viewport.width - margin - menu.width));
  return { top: Math.round(top), left: Math.round(left) };
}

/** Next index for arrow-key navigation in a menu (wraps). */
export function nextMenuIndex(current: number, count: number, key: string): number | null {
  if (count <= 0) return null;
  switch (key) {
    case 'ArrowDown':
      return current < 0 ? 0 : (current + 1) % count;
    case 'ArrowUp':
      return current < 0 ? count - 1 : (current - 1 + count) % count;
    case 'Home':
      return 0;
    case 'End':
      return count - 1;
    default:
      return null;
  }
}
