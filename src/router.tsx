import {
  createRootRoute,
  createRoute,
  createRouter,
  lazyRouteComponent,
  Outlet,
} from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { JobsPage } from "./features/jobs/JobsPage";
import { OverviewPage } from "./features/overview/OverviewPage";
import { AppShell } from "./shell/AppShell";

// Páginas carregadas sob demanda: o pacote inicial fica só com o shell,
// a visão geral e a lista de vagas.
const AboutPage = lazyRouteComponent(
  () => import("./features/about/AboutPage"),
  "AboutPage",
);
const ActivityPage = lazyRouteComponent(
  () => import("./features/activity/ActivityPage"),
  "ActivityPage",
);
const ApplicationsPage = lazyRouteComponent(
  () => import("./features/applications/ApplicationsPage"),
  "ApplicationsPage",
);
const CalendarPage = lazyRouteComponent(
  () => import("./features/applications/CalendarPage"),
  "CalendarPage",
);
const DiagnosticsPage = lazyRouteComponent(
  () => import("./features/diagnostics/DiagnosticsPage"),
  "DiagnosticsPage",
);
const FindJobsPage = lazyRouteComponent(
  () => import("./features/onboarding/FindJobsPage"),
  "FindJobsPage",
);
const ProfilePage = lazyRouteComponent(
  () => import("./features/profile/ProfilePage"),
  "ProfilePage",
);
const RadarPage = lazyRouteComponent(
  () => import("./features/radar/RadarPage"),
  "RadarPage",
);
const LettersPage = lazy(() =>
  import("./features/resume/LettersPage").then((module) => ({
    default: module.LettersPage,
  })),
);
const ResumePage = lazy(() =>
  import("./features/resume/ResumePage").then((module) => ({
    default: module.ResumePage,
  })),
);
const ResumesPage = lazyRouteComponent(
  () => import("./features/resume/ResumesPage"),
  "ResumesPage",
);
const SettingsPage = lazyRouteComponent(
  () => import("./features/settings/SettingsPage"),
  "SettingsPage",
);
const SourcesPage = lazyRouteComponent(
  () => import("./features/sources/SourcesPage"),
  "SourcesPage",
);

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
  component: OverviewPage,
});
const jobsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/jobs",
  component: JobsPage,
});
const resumeRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/resumes/$jobId",
  component: function ResumeRoute() {
    const { jobId } = resumeRoute.useParams();
    return (
      <Suspense fallback={null}>
        <ResumePage key={jobId} jobId={jobId} />
      </Suspense>
    );
  },
});
const lettersRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/resumes/$jobId/letters",
  component: function LettersRoute() {
    const { jobId } = lettersRoute.useParams();
    return (
      <Suspense fallback={null}>
        <LettersPage key={jobId} jobId={jobId} />
      </Suspense>
    );
  },
});
const applicationsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/applications",
  validateSearch: (search: Record<string, unknown>): { open?: string } =>
    typeof search.open === "string" ? { open: search.open } : {},
  component: ApplicationsPage,
});
const resumesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/resumes",
  component: ResumesPage,
});
const calendarRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/calendar",
  component: CalendarPage,
});
const profileRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/profile",
  component: ProfilePage,
});
const radarRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/radar",
  component: RadarPage,
});
const sourcesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/sources",
  component: SourcesPage,
});
const findJobsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/sources/find",
  component: FindJobsPage,
});
const activityRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/activity",
  component: ActivityPage,
});
const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/settings",
  component: SettingsPage,
});
const aboutRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/about",
  component: AboutPage,
});
const diagnosticsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/diagnostics",
  component: DiagnosticsPage,
});

const routeTree = rootRoute.addChildren([
  overviewRoute,
  jobsRoute,
  resumeRoute,
  lettersRoute,
  applicationsRoute,
  resumesRoute,
  calendarRoute,
  profileRoute,
  radarRoute,
  sourcesRoute,
  findJobsRoute,
  activityRoute,
  settingsRoute,
  diagnosticsRoute,
  aboutRoute,
]);

export const router = createRouter({ routeTree });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
