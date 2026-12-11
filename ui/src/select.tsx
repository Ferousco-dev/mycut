// A Mac pop-up button: our own menu instead of the web view's <select>.

import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent as ReactKeyboardEvent } from "react";
import { Icon } from "./controls";

export interface Choice { value: string; label: string; style?: CSSProperties }

/** Tallest the menu gets before it scrolls. */
const MAX_MENU = 300;

export function Select({ label, value, options, onChange, placeholder }: {
  label: string; value: string; options: readonly Choice[];
  onChange: (value: string) => void;
  /** Shown when nothing is picked, such as "Choose…". */
  placeholder?: string;
}) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [place, setPlace] = useState<CSSProperties>({});
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLUListElement>(null);
  const typed = useRef({ text: "", at: 0 });
  const id = useId();
  const current = options.find((o) => o.value === value);

  const close = useCallback((refocus: boolean) => {
    setOpen(false);
    if (refocus) button.current?.focus();
  }, []);

  const show = () => {
    setActive(Math.max(0, options.findIndex((o) => o.value === value)));
    setOpen(true);
  };

  const pick = (i: number) => {
    const o = options[i];
    close(true);
    if (o && o.value !== value) onChange(o.value);
  };

  // Under the button like a Mac menu, or above it when there's no room.
  useLayoutEffect(() => {
    if (!open || !button.current) return;
    const r = button.current.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 8;
    const height = Math.min(MAX_MENU, options.length * 24 + 10);
    const up = below < height && r.top > below;
    setPlace({
      left: r.left, minWidth: r.width,
      ...(up ? { bottom: window.innerHeight - r.top + 4 } : { top: r.bottom + 4 }),
      maxHeight: Math.min(MAX_MENU, up ? r.top - 8 : below),
    });
  }, [open, options.length]);

  useEffect(() => {
    if (!open) return;
    menu.current?.focus();
    const outside = (e: PointerEvent) => {
      if (!menu.current?.contains(e.target as Node) && !button.current?.contains(e.target as Node)) close(false);
    };
    const away = () => close(false);
    document.addEventListener("pointerdown", outside, true);
    window.addEventListener("resize", away);
    window.addEventListener("blur", away);
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("resize", away);
      window.removeEventListener("blur", away);
    };
  }, [open, close]);

  useEffect(() => {
    if (open) menu.current?.querySelector<HTMLElement>(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [open, active]);

  const onButtonKey = (e: ReactKeyboardEvent) => {
    if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) { e.preventDefault(); e.stopPropagation(); show(); }
  };

  const onMenuKey = (e: ReactKeyboardEvent) => {
    // Keys stay in the menu, so the editor's shortcuts don't fire too.
    e.stopPropagation();
    const last = options.length - 1;
    if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(last, a + 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); }
    else if (e.key === "Home") { e.preventDefault(); setActive(0); }
    else if (e.key === "End") { e.preventDefault(); setActive(last); }
    else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); pick(active); }
    else if (e.key === "Escape") { e.preventDefault(); close(true); }
    else if (e.key === "Tab") close(false);
    else if (e.key.length === 1) {
      // Typing jumps to the first match, like a Mac menu.
      const now = Date.now();
      const t = typed.current;
      t.text = now - t.at < 700 ? t.text + e.key.toLowerCase() : e.key.toLowerCase();
      t.at = now;
      const hit = options.findIndex((o) => o.label.toLowerCase().startsWith(t.text));
      if (hit >= 0) setActive(hit);
    }
  };

  return (
    <>
      <button ref={button} type="button" className="field popup" aria-label={label} aria-haspopup="listbox"
        aria-expanded={open} aria-controls={open ? id : undefined}
        onClick={() => (open ? close(false) : show())} onKeyDown={onButtonKey}>
        <span className={current ? "popup-value" : "popup-value placeholder"} style={current?.style}>
          {current?.label ?? placeholder ?? ""}
        </span>
        <Icon id="chevron" />
      </button>
      {open && (
        <ul ref={menu} id={id} className="menu" role="listbox" aria-label={label} tabIndex={-1}
          aria-activedescendant={`${id}-${active}`} style={place} onKeyDown={onMenuKey}>
          {options.map((o, i) => (
            <li key={o.value} id={`${id}-${i}`} data-i={i} role="option" aria-selected={o.value === value}
              className={i === active ? "on" : undefined} style={o.style}
              onPointerEnter={() => setActive(i)} onClick={() => pick(i)}>
              {o.value === value ? <Icon id="check" /> : <span className="i" />}
              {o.label}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
