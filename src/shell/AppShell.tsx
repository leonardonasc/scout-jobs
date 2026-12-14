import { Link, useRouterState } from "@tanstack/react-router";
import { Command, Monitor, Moon, Sun, UserRound } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useState } from "react";
import { IconTooltips } from "@/components/ui/IconTooltips";
import { CommandPalette, type PaletteAction } from "./CommandPalette";
import { NAV_ITEMS, navItemFor } from "./navigation";
import { UpdateBadge } from "./UpdateBadge";

type Theme = "system" | "light" | "dark";

const THEME_LABEL: Record<Theme, string> = {
  system: "sistema",
  light: "claro",
  dark: "escuro",
};

function readTheme(): Theme {
  const value = window.localStorage.getItem("scout-theme");
  return value === "light" || value === "dark" ? value : "system";
}

export function AppShell({ children }: { children: ReactNode }) {
  const [theme, setTheme] = useState<Theme>(readTheme);
  const ThemeIcon = theme === "dark" ? Moon : theme === "light" ? Sun : Monitor;

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    window.localStorage.setItem("scout-theme", theme);
  }, [theme]);

  function cycleTheme() {
    setTheme((current) =>
      current === "system" ? "light" : current === "light" ? "dark" : "system",
    );
  }

  const pathname = useRouterState({
    select: (state) => state.location.pathname,
  });
  const current = navItemFor(pathname);
  useEffect(() => {
    document.title = current ? `${current.label} · Scout` : "Scout";
  }, [current]);

  const actions = useMemo<PaletteAction[]>(
    () =>
      (["system", "light", "dark"] as const).map((value) => ({
        id: `theme-${value}`,
        label: `Tema ${THEME_LABEL[value]}`,
        hint: "Aparência",
        run: () => setTheme(value),
      })),
    [],
  );

  return (
    <div className="app-frame">
      <IconTooltips />
      <a className="skip-link" href="#main-content">
        Pular para o conteúdo
      </a>
      <aside className="sidebar" aria-label="Navegação principal">
        <div className="brand-row">
          <div className="brand-mark" aria-hidden="true">
            S
          </div>
          <span className="brand-name">Scout</span>
        </div>
        <nav className="sidebar-nav">
          <p className="nav-heading">Área de trabalho</p>
          {NAV_ITEMS.filter((item) => item.group === "workspace").map(
            ({ to, label, icon: Icon }) => (
              <Link
                key={to}
                to={to}
                activeOptions={{ exact: to === "/" }}
                className="nav-link"
                activeProps={{ className: "nav-link active" }}
              >
                <Icon size={16} strokeWidth={1.8} />
                <span>{label}</span>
              </Link>
            ),
          )}
          <p className="nav-heading system-heading">Sistema</p>
          {NAV_ITEMS.filter((item) => item.group === "system").map(
            ({ to, label, icon: Icon }) => (
              <Link
                key={to}
                to={to}
                className="nav-link"
                activeProps={{ className: "nav-link active" }}
              >
                <Icon size={16} strokeWidth={1.8} />
                <span>{label}</span>
              </Link>
            ),
          )}
        </nav>
        <div className="sidebar-bottom">
          <div className="collection-status">
            <span className="status-dot" />
            <span>Pronto para começar</span>
          </div>
          <div className="user-row">
            <div className="avatar" aria-hidden="true">
              <UserRound size={14} />
            </div>
            <div className="user-meta">
              <strong>Perfil local</strong>
              <small>Dados neste dispositivo</small>
            </div>
            <button
              className="icon-button theme-switch"
              aria-label={`Tema atual: ${THEME_LABEL[theme]}. Alterar tema`}
              onClick={cycleTheme}
              title={`Tema: ${THEME_LABEL[theme]}`}
              type="button"
            >
              <ThemeIcon size={15} />
            </button>
          </div>
        </div>
      </aside>
      <main className="main-area" id="main-content" tabIndex={-1}>
        <header className="topbar">
          <nav className="breadcrumbs" aria-label="Você está em">
            <span>Scout</span>
            <span className="breadcrumb-separator" aria-hidden="true">
              /
            </span>
            <span className="current-crumb" aria-current="page">
              {current?.label ?? "Início"}
            </span>
          </nav>
          <div className="topbar-actions">
            <UpdateBadge />
            <button
              type="button"
              className="palette-trigger"
              onClick={() =>
                window.dispatchEvent(
                  new KeyboardEvent("keydown", { key: "k", ctrlKey: true }),
                )
              }
              aria-keyshortcuts="Control+K"
            >
              <Command size={13} aria-hidden="true" />
              Buscar
              <kbd>Ctrl K</kbd>
            </button>
            <span
              className="local-badge"
              title="Dados guardados só neste computador"
            >
              Local
            </span>
          </div>
        </header>
        <section className="page-content">{children}</section>
      </main>
      <CommandPalette actions={actions} />
    </div>
  );
}
