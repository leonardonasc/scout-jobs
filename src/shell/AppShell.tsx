import { Link } from "@tanstack/react-router";
import {
  Activity,
  BriefcaseBusiness,
  CalendarDays,
  ChartNoAxesCombined,
  ChevronDown,
  CircleHelp,
  FileText,
  LayoutDashboard,
  Monitor,
  Moon,
  Settings2,
  Sun,
  UserRound,
  UsersRound,
} from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";

type Theme = "system" | "light" | "dark";

function readTheme(): Theme {
  const value = window.localStorage.getItem("scout-theme");
  return value === "light" || value === "dark" ? value : "system";
}

const workspaceLinks = [
  { to: "/", label: "Visão geral", icon: LayoutDashboard },
  { to: "/jobs", label: "Vagas", icon: BriefcaseBusiness },
  { to: "/applications", label: "Candidaturas", icon: UsersRound },
  { to: "/resumes", label: "Currículos", icon: FileText },
  { to: "/calendar", label: "Agenda", icon: CalendarDays },
  { to: "/profile", label: "Meu contexto", icon: UserRound },
  { to: "/radar", label: "Radar de estudos", icon: ChartNoAxesCombined },
] as const;

const systemLinks = [
  { to: "/sources", label: "Fontes", icon: BriefcaseBusiness },
  { to: "/activity", label: "Atividade", icon: Activity },
  { to: "/settings", label: "Configurações", icon: Settings2 },
  { to: "/diagnostics", label: "Diagnóstico", icon: CircleHelp },
] as const;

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

  return (
    <div className="app-frame">
      <aside className="sidebar" aria-label="Navegação principal">
        <div className="brand-row">
          <div className="brand-mark" aria-hidden="true">
            S
          </div>
          <span className="brand-name">Scout</span>
          <button
            className="icon-button workspace-switch"
            aria-label="Selecionar espaço"
            type="button"
          >
            <ChevronDown size={15} />
          </button>
        </div>
        <nav className="sidebar-nav">
          <p className="nav-heading">Workspace</p>
          {workspaceLinks.map(({ to, label, icon: Icon }) => (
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
          ))}
          <p className="nav-heading system-heading">Sistema</p>
          {systemLinks.map(({ to, label, icon: Icon }) => (
            <Link
              key={to}
              to={to}
              className="nav-link"
              activeProps={{ className: "nav-link active" }}
            >
              <Icon size={16} strokeWidth={1.8} />
              <span>{label}</span>
            </Link>
          ))}
        </nav>
        <div className="sidebar-bottom">
          <div className="collection-status">
            <span className="status-dot" />
            <span>Pronto para começar</span>
          </div>
          <div className="user-row">
            <div className="avatar">L</div>
            <div className="user-meta">
              <strong>Perfil local</strong>
              <small>Dados neste dispositivo</small>
            </div>
            <button
              className="icon-button theme-switch"
              aria-label={`Tema atual: ${theme}. Alterar tema`}
              onClick={cycleTheme}
              title={`Tema: ${theme}`}
              type="button"
            >
              <ThemeIcon size={15} />
            </button>
          </div>
        </div>
      </aside>
      <main className="main-area">
        <header className="topbar">
          <div className="breadcrumbs">
            <span>Scout</span>
            <span className="breadcrumb-separator">/</span>
            <span className="current-crumb">Workspace</span>
          </div>
          <div className="topbar-actions">
            <span className="offline-badge">
              <span /> Offline
            </span>
            <button
              className="avatar top-avatar"
              aria-label="Perfil local"
              type="button"
            >
              L
            </button>
          </div>
        </header>
        <section className="page-content">{children}</section>
      </main>
    </div>
  );
}
