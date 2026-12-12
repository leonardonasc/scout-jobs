import {
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
} from "@tanstack/react-router";
import { DiagnosticsPage } from "./features/diagnostics/DiagnosticsPage";
import { JobsPage } from "./features/jobs/JobsPage";
import { PlaceholderPage } from "./features/placeholders/PlaceholderPage";
import { ProfilePage } from "./features/profile/ProfilePage";
import { SourcesPage } from "./features/sources/SourcesPage";
import { AppShell } from "./shell/AppShell";

const rootRoute = createRootRoute({
  component: () => (
    <AppShell>
      <Outlet />
    </AppShell>
  ),
});

const overviewRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  component: () => <PlaceholderPage title="Visão geral" />,
});
const jobsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/jobs",
  component: JobsPage,
});
const applicationsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/applications",
  component: () => <PlaceholderPage title="Candidaturas" />,
});
const resumesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/resumes",
  component: () => <PlaceholderPage title="Currículos" />,
});
const calendarRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/calendar",
  component: () => <PlaceholderPage title="Agenda" />,
});
const profileRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/profile",
  component: ProfilePage,
});
const radarRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/radar",
  component: () => <PlaceholderPage title="Radar de estudos" />,
});
const sourcesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/sources",
  component: SourcesPage,
});
const activityRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/activity",
  component: () => <PlaceholderPage title="Atividade" />,
});
const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/settings",
  component: () => <PlaceholderPage title="Configurações" />,
});
const diagnosticsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/diagnostics",
  component: DiagnosticsPage,
});

const routeTree = rootRoute.addChildren([
  overviewRoute,
  jobsRoute,
  applicationsRoute,
  resumesRoute,
  calendarRoute,
  profileRoute,
  radarRoute,
  sourcesRoute,
  activityRoute,
  settingsRoute,
  diagnosticsRoute,
]);

export const router = createRouter({ routeTree });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
