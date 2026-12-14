import {
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
} from "@tanstack/react-router";
import { ActivityPage } from "./features/activity/ActivityPage";
import { ApplicationsPage } from "./features/applications/ApplicationsPage";
import { CalendarPage } from "./features/applications/CalendarPage";
import { DiagnosticsPage } from "./features/diagnostics/DiagnosticsPage";
import { JobsPage } from "./features/jobs/JobsPage";
import { FindJobsPage } from "./features/onboarding/FindJobsPage";
import {
  PLANNED,
  PlaceholderPage,
} from "./features/placeholders/PlaceholderPage";
import { ProfilePage } from "./features/profile/ProfilePage";
import { RadarPage } from "./features/radar/RadarPage";
import { LettersPage } from "./features/resume/LettersPage";
import { ResumePage } from "./features/resume/ResumePage";
import { ResumesPage } from "./features/resume/ResumesPage";
import { SettingsPage } from "./features/settings/SettingsPage";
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
  component: () => <PlaceholderPage screen={PLANNED.overview} />,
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
    return <ResumePage key={jobId} jobId={jobId} />;
  },
});
const lettersRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/resumes/$jobId/letters",
  component: function LettersRoute() {
    const { jobId } = lettersRoute.useParams();
    return <LettersPage key={jobId} jobId={jobId} />;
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
]);

export const router = createRouter({ routeTree });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
