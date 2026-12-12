import { useNavigate } from "@tanstack/react-router";
import { CornerDownLeft, Search } from "lucide-react";
import {
  type KeyboardEvent,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from "react";
import { NAV_ITEMS, type NavItem } from "./navigation";

export type PaletteAction = {
  id: string;
  label: string;
  hint?: string;
  run: () => void;
};

function fold(value: string) {
  return value.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

/**
 * Paleta de comandos (Ctrl+K): navega entre telas e executa ações rápidas
 * só com o teclado. Esc fecha e devolve o foco para onde estava.
 */
export function CommandPalette({ actions }: { actions: PaletteAction[] }) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const navigate = useNavigate();
  const inputRef = useRef<HTMLInputElement>(null);
  const returnFocus = useRef<HTMLElement | null>(null);
  const listId = useId();

  useEffect(() => {
    function onKey(event: globalThis.KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setOpen((current) => {
          if (!current) {
            returnFocus.current = document.activeElement as HTMLElement | null;
          }
          return !current;
        });
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActive(0);
      requestAnimationFrame(() => inputRef.current?.focus());
    } else {
      returnFocus.current?.focus?.();
    }
  }, [open]);

  const items = useMemo(() => {
    const navigation: PaletteAction[] = NAV_ITEMS.map((item: NavItem) => ({
      id: item.to,
      label: item.label,
      hint: item.group === "workspace" ? "Ir para" : "Sistema",
      run: () => void navigate({ to: item.to }),
    }));
    const all = [...navigation, ...actions];
    const needle = fold(query.trim());
    return needle
      ? all.filter((item) => fold(item.label).includes(needle))
      : all;
  }, [actions, navigate, query]);

  if (!open) return null;

  function choose(index: number) {
    const item = items[index];
    if (!item) return;
    setOpen(false);
    item.run();
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      setOpen(false);
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      setActive((index) => (items.length ? (index + 1) % items.length : 0));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActive((index) =>
        items.length ? (index - 1 + items.length) % items.length : 0,
      );
    } else if (event.key === "Enter") {
      event.preventDefault();
      choose(active);
    } else if (event.key === "Tab") {
      // Foco preso no campo de busca enquanto a paleta está aberta.
      event.preventDefault();
    }
  }

  return (
    <div className="palette-backdrop">
      <button
        type="button"
        className="palette-dismiss"
        aria-label="Fechar paleta de comandos"
        tabIndex={-1}
        onClick={() => setOpen(false)}
      />
      <div
        className="palette"
        role="dialog"
        aria-modal="true"
        aria-label="Paleta de comandos"
        onKeyDown={onKeyDown}
      >
        <div className="palette-search">
          <Search size={15} aria-hidden="true" />
          <input
            ref={inputRef}
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActive(0);
            }}
            placeholder="Buscar tela ou ação…"
            role="combobox"
            aria-expanded="true"
            aria-controls={listId}
            aria-activedescendant={
              items[active] ? `${listId}-${active}` : undefined
            }
            aria-autocomplete="list"
          />
          <kbd>Esc</kbd>
        </div>
        <div className="palette-list" id={listId} role="listbox">
          {items.length === 0 && (
            <p className="palette-empty">Nada encontrado.</p>
          )}
          {items.map((item, index) => (
            <div
              key={item.id}
              id={`${listId}-${index}`}
              role="option"
              aria-selected={index === active}
              className="palette-item"
              tabIndex={-1}
              onMouseEnter={() => setActive(index)}
              onClick={() => choose(index)}
              onKeyDown={() => undefined}
            >
              <span>{item.label}</span>
              {item.hint && <small>{item.hint}</small>}
              {index === active && (
                <CornerDownLeft size={13} aria-hidden="true" />
              )}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
