import {
  Activity,
  BriefcaseBusiness,
  CalendarDays,
  ChartNoAxesCombined,
  CircleHelp,
  FileText,
  Info,
  LayoutDashboard,
  type LucideIcon,
  Radio,
  Settings2,
  UserRound,
  UsersRound,
} from "lucide-react";

export type NavItem = {
  to:
    | "/"
    | "/jobs"
    | "/applications"
    | "/resumes"
    | "/calendar"
    | "/profile"
    | "/radar"
    | "/sources"
    | "/activity"
    | "/settings"
    | "/diagnostics"
    | "/about";
  label: string;
  icon: LucideIcon;
  group: "workspace" | "system";
};

export const NAV_ITEMS: NavItem[] = [
  { to: "/", label: "Visão geral", icon: LayoutDashboard, group: "workspace" },
  { to: "/jobs", label: "Vagas", icon: BriefcaseBusiness, group: "workspace" },
  {
    to: "/applications",
    label: "Candidaturas",
    icon: UsersRound,
    group: "workspace",
  },
  { to: "/resumes", label: "Currículos", icon: FileText, group: "workspace" },
  { to: "/calendar", label: "Agenda", icon: CalendarDays, group: "workspace" },
  {
    to: "/profile",
    label: "Meu contexto",
    icon: UserRound,
    group: "workspace",
  },
  {
    to: "/radar",
    label: "Radar de estudos",
    icon: ChartNoAxesCombined,
    group: "workspace",
  },
  { to: "/sources", label: "Fontes", icon: Radio, group: "system" },
  { to: "/activity", label: "Atividade", icon: Activity, group: "system" },
  { to: "/settings", label: "Configurações", icon: Settings2, group: "system" },
  {
    to: "/diagnostics",
    label: "Diagnóstico",
    icon: CircleHelp,
    group: "system",
  },
  { to: "/about", label: "Sobre", icon: Info, group: "system" },
];

export function navItemFor(pathname: string): NavItem | undefined {
  return (
    NAV_ITEMS.find((item) => item.to !== "/" && pathname.startsWith(item.to)) ??
    NAV_ITEMS.find((item) => item.to === pathname)
  );
}
