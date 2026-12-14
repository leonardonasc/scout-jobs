import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { CalendarDays, CheckCircle2, Circle, Sparkles } from "lucide-react";
import { listApplications, listEvents } from "@/features/applications/api";
import { getProfile } from "@/features/profile/api";
import { getSchedulerStatus, listJobs, listSources } from "@/lib/tauri";
import { firstRunSteps, isFirstRun, upcoming } from "./overviewModel";

function formatDateTime(millis: number) {
  return new Intl.DateTimeFormat("pt-BR", {
    dateStyle: "short",
    timeStyle: "short",
  }).format(millis);
}

export function OverviewPage() {
  const profile = useQuery({ queryKey: ["profile"], queryFn: getProfile });
  const sources = useQuery({ queryKey: ["sources"], queryFn: listSources });
  const jobs = useQuery({
    queryKey: ["jobs", "overview"],
    queryFn: () => listJobs("", 0, [], "", "", 0, "score_desc"),
  });
  const applications = useQuery({
    queryKey: ["applications", false],
    queryFn: () => listApplications(false),
  });
  const events = useQuery({
    queryKey: ["calendar-events", null],
    queryFn: () => listEvents(null),
  });
  const scheduler = useQuery({
    queryKey: ["scheduler-status"],
    queryFn: getSchedulerStatus,
    retry: 0,
  });

  const loading = profile.isPending || sources.isPending || jobs.isPending;
  const steps = firstRunSteps({
    fullName: profile.data?.basics.fullName,
    experiences: profile.data?.experiences.length ?? 0,
    skills: profile.data?.skills.length ?? 0,
    activeSources: (sources.data ?? []).filter((source) => source.enabled)
      .length,
    jobs: jobs.data?.length ?? 0,
  });
  const top = (jobs.data ?? [])
    .filter((job) => job.matchScore !== null)
    .slice(0, 5);
  const next = upcoming(events.data ?? [], Date.now());
  const active = applications.data ?? [];
  const firstName = profile.data?.basics.fullName.trim().split(/\s+/)[0];

  return (
    <div className="overview-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">VISÃO GERAL</p>
          <h1>{firstName ? `Olá, ${firstName}` : "Bem-vindo ao Scout"}</h1>
          <p className="page-lede">
            Tudo fica neste computador. Nada é enviado sem você pedir.
          </p>
        </div>
      </div>

      {!loading && isFirstRun(steps) && (
        <section
          className="diagnostic-card overview-steps"
          aria-labelledby="first-steps"
        >
          <div className="card-heading">
            <div className="heading-icon">
              <Sparkles size={15} />
            </div>
            <div>
              <h2 id="first-steps">Primeiros passos</h2>
              <p>Três passos e o Scout começa a trabalhar por você.</p>
            </div>
          </div>
          <ol className="overview-step-list">
            {steps.map((step) => (
              <li key={step.key} className={step.done ? "done" : undefined}>
                {step.done ? (
                  <CheckCircle2 size={16} aria-label="Concluído" />
                ) : (
                  <Circle size={16} aria-label="Pendente" />
                )}
                <div>
                  <strong>{step.title}</strong>
                  <p className="overview-step-detail">{step.detail}</p>
                </div>
                {!step.done && (
                  <Link className="secondary-button" to={step.to}>
                    {step.action}
                  </Link>
                )}
              </li>
            ))}
          </ol>
        </section>
      )}

      <div className="overview-grid">
        <section
          className="diagnostic-card"
          aria-labelledby="overview-top-jobs"
        >
          <h2 id="overview-top-jobs" className="overview-card-title">
            Mais compatíveis
          </h2>
          {jobs.isPending ? (
            <p className="resume-hint">Carregando…</p>
          ) : top.length === 0 ? (
            <p className="resume-hint">
              Nenhuma vaga com compatibilidade calculada ainda.
            </p>
          ) : (
            <ul className="plain-list overview-list">
              {top.map((job) => (
                <li key={job.publicId}>
                  <span className="overview-score">
                    {Math.round(job.matchScore ?? 0)}%
                  </span>
                  <span>
                    {job.title}
                    {job.company && <small> · {job.company}</small>}
                  </span>
                </li>
              ))}
            </ul>
          )}
          <Link className="link-button" to="/jobs">
            Ver todas as vagas
          </Link>
        </section>

        <section
          className="diagnostic-card"
          aria-labelledby="overview-applications"
        >
          <h2 id="overview-applications" className="overview-card-title">
            Candidaturas
          </h2>
          <p>
            {active.length === 0
              ? "Nenhuma candidatura em andamento."
              : active.length === 1
                ? "1 candidatura em andamento."
                : `${active.length} candidaturas em andamento.`}
          </p>
          {next.length > 0 && (
            <ul className="plain-list overview-list">
              {next.map((event) => (
                <li key={event.publicId}>
                  <CalendarDays size={14} aria-hidden="true" />
                  <span>
                    {formatDateTime(event.startsAt)} · {event.title}
                    {event.company && <small> · {event.company}</small>}
                  </span>
                </li>
              ))}
            </ul>
          )}
          <Link className="link-button" to="/applications">
            Abrir candidaturas
          </Link>
        </section>

        <section
          className="diagnostic-card"
          aria-labelledby="overview-collection"
        >
          <h2 id="overview-collection" className="overview-card-title">
            Coleta
          </h2>
          <p>
            {scheduler.data?.lastCycleAt
              ? `Última rodada: ${formatDateTime(scheduler.data.lastCycleAt)}.`
              : "Ainda não houve rodada de coleta."}
          </p>
          {scheduler.data?.pausedUntil && <p>Coletas automáticas pausadas.</p>}
          {scheduler.data?.quotaFull && (
            <p role="alert">Espaço do Scout cheio: coletas pausadas.</p>
          )}
          <Link className="link-button" to="/activity">
            Ver atividade
          </Link>
        </section>
      </div>
    </div>
  );
}
