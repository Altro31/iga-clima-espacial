import { useEffect, useId, useRef, useState } from "react";
import { HELP, HelpKey } from "./help";

/** Icono «?» con explicación breve. Accesible: clic/Enter/foco, Esc cierra. */
export default function HelpTip({ k, big }: { k: HelpKey; big?: boolean }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const ref = useRef<HTMLSpanElement>(null);
  const h = HELP[k];

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);

  return (
    <span className="helptip" ref={ref} onKeyDown={(e) => e.key === "Escape" && setOpen(false)}>
      <button
        type="button"
        className={`help-btn ${big ? "big" : ""}`}
        aria-label={`Ayuda: ${h.title}`}
        aria-expanded={open}
        aria-describedby={open ? id : undefined}
        onClick={() => setOpen(!open)}
      >
        ?
      </button>
      {open && (
        <span role="tooltip" id={id} className="help-pop">
          <strong>{h.title}</strong>
          {h.text}
        </span>
      )}
    </span>
  );
}
