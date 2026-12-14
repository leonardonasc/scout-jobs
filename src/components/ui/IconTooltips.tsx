import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { placeTooltip, tooltipText } from "./tooltipPosition";

/** Controles que podem ganhar dica. */
const CONTROL = 'button, a[href], [role="button"], summary';
/** Atraso ao passar o mouse (no foco pelo teclado é imediato). */
const HOVER_DELAY = 350;
const SAVED_TITLE = "data-tooltip-saved-title";

/** Texto visível do controle, sem o que é só para leitor de tela. */
function visibleText(element: Element): string {
  let text = "";
  for (const node of element.childNodes) {
    if (node.nodeType === Node.TEXT_NODE) text += node.textContent ?? "";
    else if (
      node instanceof Element &&
      !node.classList.contains("sr-only") &&
      node.getAttribute("aria-hidden") !== "true"
    ) {
      text += visibleText(node);
    }
  }
  return text;
}

function labelFor(element: Element): string | null {
  return tooltipText({
    dataTooltip: element.getAttribute("data-tooltip"),
    ariaLabel: element.getAttribute("aria-label"),
    title: element.getAttribute("title") ?? element.getAttribute(SAVED_TITLE),
    visibleText: visibleText(element),
  });
}

type Shown = { element: Element; label: string };

/**
 * Dica única do app para botões e links só com ícone: mostra o nome
 * (aria-label, title ou data-tooltip) ao passar o mouse ou focar pelo
 * teclado. Fica num portal no body, em posição fixa, para nunca ser
 * cortada por cartões, listas ou rolagem. Montada uma vez no AppShell.
 */
export function IconTooltips() {
  const [shown, setShown] = useState<Shown | null>(null);
  const [position, setPosition] = useState<{ top: number; left: number }>();
  const tooltipRef = useRef<HTMLDivElement>(null);
  const timer = useRef<number | undefined>(undefined);
  const current = useRef<Element | null>(null);

  useEffect(() => {
    function restoreTitle(element: Element | null) {
      const saved = element?.getAttribute(SAVED_TITLE);
      if (element && saved !== null && saved !== undefined) {
        element.setAttribute("title", saved);
        element.removeAttribute(SAVED_TITLE);
      }
    }
    function hide() {
      window.clearTimeout(timer.current);
      restoreTitle(current.current);
      current.current = null;
      setShown(null);
    }
    function show(element: Element) {
      const label = labelFor(element);
      if (!label) return;
      // Sem a dica nativa do navegador por cima da nossa.
      const title = element.getAttribute("title");
      if (title !== null) {
        element.setAttribute(SAVED_TITLE, title);
        element.removeAttribute("title");
      }
      current.current = element;
      setPosition(undefined);
      setShown({ element, label });
    }
    function controlOf(target: EventTarget | null): Element | null {
      return target instanceof Element ? target.closest(CONTROL) : null;
    }
    function onPointerOver(event: PointerEvent) {
      const element = controlOf(event.target);
      if (!element || element === current.current) return;
      hide();
      if (!labelFor(element)) return;
      current.current = element;
      timer.current = window.setTimeout(() => show(element), HOVER_DELAY);
    }
    function onPointerOut(event: PointerEvent) {
      const element = current.current;
      if (!element) return;
      const next = event.relatedTarget;
      if (next instanceof Node && element.contains(next)) return;
      hide();
    }
    function onFocusIn(event: FocusEvent) {
      const element = controlOf(event.target);
      if (!element?.matches(":focus-visible")) return;
      hide();
      show(element);
    }
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") hide();
    }
    document.addEventListener("pointerover", onPointerOver);
    document.addEventListener("pointerout", onPointerOut);
    document.addEventListener("focusin", onFocusIn);
    document.addEventListener("focusout", hide);
    document.addEventListener("pointerdown", hide, true);
    document.addEventListener("keydown", onKeyDown);
    window.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    return () => {
      hide();
      document.removeEventListener("pointerover", onPointerOver);
      document.removeEventListener("pointerout", onPointerOut);
      document.removeEventListener("focusin", onFocusIn);
      document.removeEventListener("focusout", hide);
      document.removeEventListener("pointerdown", hide, true);
      document.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
    };
  }, []);

  useLayoutEffect(() => {
    const tooltip = tooltipRef.current;
    if (!shown || !tooltip) return;
    if (!shown.element.isConnected) {
      setShown(null);
      return;
    }
    const anchor = shown.element.getBoundingClientRect();
    const size = tooltip.getBoundingClientRect();
    setPosition(
      placeTooltip(
        {
          top: anchor.top,
          left: anchor.left,
          width: anchor.width,
          height: anchor.height,
        },
        { width: size.width, height: size.height },
        { width: window.innerWidth, height: window.innerHeight },
      ),
    );
  }, [shown]);

  if (!shown) return null;
  return createPortal(
    <div
      ref={tooltipRef}
      className="app-tooltip"
      // O nome já está no aria-label do controle; aqui é só visual.
      aria-hidden="true"
      data-tooltip-portal=""
      style={
        position
          ? { top: position.top, left: position.left }
          : { top: 0, left: 0, visibility: "hidden" }
      }
    >
      {shown.label}
    </div>,
    document.body,
  );
}
