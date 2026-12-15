import { useEffect, useRef, useState } from "react";

interface TooltipState {
  text: string;
  x: number;
  y: number;
  placement: "top" | "bottom";
}

const SHOW_DELAY_MS = 240;
const EDGE_MARGIN_PX = 10;
const TOOLTIP_OFFSET_PX = 10;
const MAX_TOOLTIP_WIDTH_PX = 320;
const TOOLTIP_ID = "hmi-global-tooltip";

function hasVisibleAccessibleText(el: HTMLElement): boolean {
  const txt = el.textContent?.trim() ?? "";
  if (txt.length > 0) return true;
  if (el.hasAttribute("aria-labelledby")) return true;
  if (el instanceof HTMLInputElement && (el.value.trim().length > 0 || el.placeholder.trim().length > 0)) {
    return true;
  }
  return false;
}

function readTooltipText(el: HTMLElement): string | null {
  const nativeTitle = el.getAttribute("title");
  if (nativeTitle !== null) {
    const trimmed = nativeTitle.trim();
    if (trimmed.length > 0) {
      el.setAttribute("data-tooltip", nativeTitle);
      if (
        !hasVisibleAccessibleText(el) &&
        (!el.hasAttribute("aria-label") || el.getAttribute("data-tooltip-aria") === "1")
      ) {
        el.setAttribute("aria-label", trimmed);
        el.setAttribute("data-tooltip-aria", "1");
      }
      el.removeAttribute("title");
      return trimmed;
    }
    el.removeAttribute("data-tooltip");
    if (el.getAttribute("data-tooltip-aria") === "1") {
      el.removeAttribute("aria-label");
      el.removeAttribute("data-tooltip-aria");
    }
    el.removeAttribute("title");
    return null;
  }
  const stored = el.getAttribute("data-tooltip");
  if (stored && stored.trim().length > 0) {
    return stored.trim();
  }
  return null;
}

function findTooltipTarget(start: EventTarget | null): { el: HTMLElement; text: string } | null {
  let node = start instanceof HTMLElement ? start : null;
  while (node && node !== document.body) {
    const text = readTooltipText(node);
    if (text) {
      return { el: node, text };
    }
    node = node.parentElement;
  }
  return null;
}

function computePosition(target: HTMLElement, text: string): TooltipState {
  const rect = target.getBoundingClientRect();
  const vw = window.innerWidth;
  const vh = window.innerHeight;

  const estHalfW = Math.min(MAX_TOOLTIP_WIDTH_PX, Math.max(120, text.length * 6.5 + 24)) * 0.5;
  const rawCenterX = rect.left + rect.width * 0.5;
  const x = Math.max(
    EDGE_MARGIN_PX + estHalfW,
    Math.min(vw - EDGE_MARGIN_PX - estHalfW, rawCenterX)
  );

  // Prefer above unless near the top edge (e.g., header controls)
  const spaceAbove = rect.top;
  const spaceBelow = vh - rect.bottom;
  if (spaceAbove < 72 && spaceBelow > spaceAbove) {
    return {
      text,
      x,
      y: Math.min(vh - EDGE_MARGIN_PX, rect.bottom + TOOLTIP_OFFSET_PX),
      placement: "bottom",
    };
  }
  return {
    text,
    x,
    y: Math.max(EDGE_MARGIN_PX, rect.top - TOOLTIP_OFFSET_PX),
    placement: "top",
  };
}

/**
 * Custom global tooltip overlay that intercepts native `title` attributes across the entire app.
 * Necessary because Windows WebView2 (Tauri v2) frequently suppresses native Win32 HTML tooltips
 * on transformed/hovered controls and inside custom-styled containers.
 */
export function GlobalTooltipLayer() {
  const [tip, setTip] = useState<TooltipState | null>(null);
  const activeElRef = useRef<HTMLElement | null>(null);
  const timerRef = useRef<number | null>(null);

  useEffect(() => {
    const clearTimer = () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
        timerRef.current = null;
      }
    };

    const clearDescribedBy = (el: HTMLElement | null) => {
      if (!el) return;
      if (el.getAttribute("data-tooltip-describedby") === "1") {
        const cur = (el.getAttribute("aria-describedby") ?? "")
          .split(/\s+/)
          .filter((tok) => tok && tok !== TOOLTIP_ID);
        if (cur.length > 0) {
          el.setAttribute("aria-describedby", cur.join(" "));
        } else {
          el.removeAttribute("aria-describedby");
        }
        el.removeAttribute("data-tooltip-describedby");
      }
    };

    const attachDescribedBy = (el: HTMLElement) => {
      const cur = (el.getAttribute("aria-describedby") ?? "")
        .split(/\s+/)
        .filter(Boolean);
      if (!cur.includes(TOOLTIP_ID)) {
        cur.push(TOOLTIP_ID);
        el.setAttribute("aria-describedby", cur.join(" "));
        el.setAttribute("data-tooltip-describedby", "1");
      }
    };

    const hide = () => {
      clearTimer();
      clearDescribedBy(activeElRef.current);
      activeElRef.current = null;
      setTip(null);
    };

    const scheduleShow = (el: HTMLElement, text: string, immediate = false) => {
      clearTimer();
      if (activeElRef.current && activeElRef.current !== el) {
        clearDescribedBy(activeElRef.current);
      }
      activeElRef.current = el;
      const showNow = () => {
        if (activeElRef.current !== el || !document.contains(el)) {
          hide();
          return;
        }
        const freshText = readTooltipText(el) ?? text;
        attachDescribedBy(el);
        setTip(computePosition(el, freshText));
      };
      if (immediate) {
        showNow();
      } else {
        timerRef.current = window.setTimeout(showNow, SHOW_DELAY_MS);
      }
    };

    // Throttle pointermove via requestAnimationFrame and restrict elementsFromPoint
    // to avoid hit-testing overhead during canvas/SVG pan & zoom operations.
    let rafId: number | null = null;
    let pendingEvent: PointerEvent | null = null;

    const processPointerMove = () => {
      rafId = null;
      const e = pendingEvent;
      pendingEvent = null;
      if (!e) return;

      // Skip hit-testing while dragging/panning with a mouse button pressed
      if (e.buttons !== 0) {
        if (activeElRef.current !== null) hide();
        return;
      }

      let found = findTooltipTarget(e.target);
      if (!found && e.target instanceof Element) {
        // Only run elementsFromPoint when the pointer is not over a large canvas/SVG pan surface
        // and might be hovering over a disabled button/control that swallows direct pointer events.
        const tag = e.target.tagName.toLowerCase();
        const isPanSurface =
          tag === "canvas" ||
          tag === "svg" ||
          e.target.closest("svg") !== null;
        if (!isPanSurface && e.target.querySelector(":disabled") !== null) {
          const els = document.elementsFromPoint(e.clientX, e.clientY);
          for (const candidate of els) {
            found = findTooltipTarget(candidate);
            if (found) break;
          }
        }
      }
      if (!found) {
        if (activeElRef.current !== null) hide();
        return;
      }
      if (activeElRef.current === found.el) {
        return;
      }
      scheduleShow(found.el, found.text, false);
    };

    const onPointerMove = (e: PointerEvent) => {
      pendingEvent = e;
      if (rafId === null) {
        rafId = window.requestAnimationFrame(processPointerMove);
      }
    };

    const onFocusIn = (e: FocusEvent) => {
      const found = findTooltipTarget(e.target);
      if (found) {
        scheduleShow(found.el, found.text, true);
      } else {
        hide();
      }
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" || e.key === "Enter" || e.key === " ") hide();
    };

    // Keep dynamic `title` updates synced and hide immediately if the active target unmounts
    const observer = new MutationObserver((mutations) => {
      if (activeElRef.current && !document.contains(activeElRef.current)) {
        hide();
      }
      for (const m of mutations) {
        if (m.type === "attributes" && m.attributeName === "title" && m.target instanceof HTMLElement) {
          const val = m.target.getAttribute("title");
          if (val !== null) {
            const trimmed = val.trim();
            if (trimmed.length > 0) {
              m.target.setAttribute("data-tooltip", val);
              if (
                !hasVisibleAccessibleText(m.target) &&
                (!m.target.hasAttribute("aria-label") ||
                  m.target.getAttribute("data-tooltip-aria") === "1")
              ) {
                m.target.setAttribute("aria-label", trimmed);
                m.target.setAttribute("data-tooltip-aria", "1");
              }
              m.target.removeAttribute("title");
              if (activeElRef.current === m.target) {
                setTip(computePosition(m.target, trimmed));
              }
            } else {
              m.target.removeAttribute("data-tooltip");
              if (m.target.getAttribute("data-tooltip-aria") === "1") {
                m.target.removeAttribute("aria-label");
                m.target.removeAttribute("data-tooltip-aria");
              }
              m.target.removeAttribute("title");
              if (activeElRef.current === m.target) {
                hide();
              }
            }
          }
        }
      }
    });
    observer.observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["title"],
    });

    document.addEventListener("pointermove", onPointerMove, { passive: true });
    document.addEventListener("pointerdown", hide, true);
    document.addEventListener("click", hide, true);
    document.addEventListener("pointerleave", hide);
    document.addEventListener("focusin", onFocusIn, true);
    document.addEventListener("focusout", hide, true);
    document.addEventListener("scroll", hide, true);
    document.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("blur", hide);

    return () => {
      clearTimer();
      clearDescribedBy(activeElRef.current);
      if (rafId !== null) {
        window.cancelAnimationFrame(rafId);
        rafId = null;
      }
      pendingEvent = null;
      observer.disconnect();
      document.removeEventListener("pointermove", onPointerMove);
      document.removeEventListener("pointerdown", hide, true);
      document.removeEventListener("click", hide, true);
      document.removeEventListener("pointerleave", hide);
      document.removeEventListener("focusin", onFocusIn, true);
      document.removeEventListener("focusout", hide, true);
      document.removeEventListener("scroll", hide, true);
      document.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("blur", hide);
    };
  }, []);

  if (!tip) return null;

  return (
    <div
      id={TOOLTIP_ID}
      role="tooltip"
      style={{
        position: "fixed",
        left: `${tip.x}px`,
        top: `${tip.y}px`,
        transform: tip.placement === "top" ? "translate(-50%, -100%)" : "translate(-50%, 0)",
        maxWidth: `${MAX_TOOLTIP_WIDTH_PX}px`,
        zIndex: 9999,
        pointerEvents: "none",
        backgroundColor: "var(--hmi-text)",
        color: "var(--hmi-bg)",
        boxShadow: "0 10px 24px rgba(15, 23, 42, 0.28)",
      }}
      className="rounded-xl px-3 py-1.5 text-[11.5px] font-medium leading-snug tracking-normal whitespace-normal break-words"
    >
      {tip.text}
    </div>
  );
}
