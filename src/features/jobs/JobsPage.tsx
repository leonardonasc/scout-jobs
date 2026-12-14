import {
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { listen } from "@tauri-apps/api/event";
import {
  AlertCircle,
  BriefcaseBusiness,
  ExternalLink,
  FileText,
  Plus,
  Search,
} from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  countHiddenJobs,
  getBrazilOnly,
  getIpcErrorMessage,
  getJob,
  listJobs,
  listSources,
  openJobUrl,
  setBrazilOnly,
} from "@/lib/tauri";
import { EMPTY_TEXT, emptyReason } from "./emptyState";
import { IncompleteBadge } from "./IncompleteHint";
import { ManualImport } from "./ManualImport";
import { MatchExplanation } from "./MatchExplanation";
import {
  classificationLabel,
  groupJobs,
  hiddenText,
  incompleteReasons,
  type JobSort,
  MIN_SCORE_OPTIONS,
  MIN_SCORE_STORAGE_KEY,
  minScoreLabel,
  outsideBrazilText,
  readMinScore,
  readSort,
  SORT_OPTIONS,
  SORT_STORAGE_KEY,
  scoreTone,
} from "./matchModel";
import { RefreshJobsButton } from "./RefreshJobsButton";
import { RegisterApplication } from "./RegisterApplication";
import { SeniorityCheckboxes } from "./SeniorityCheckboxes";
import { SENIORITY_OPTIONS } from "./seniorities";

function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

export function JobsPage() {
  const queryClient = useQueryClient();
  const brazilOnly = useQuery({
    queryKey: ["brazil-only"],
    queryFn: getBrazilOnly,
    retry: 0,
  });
  const changeBrazilOnly = useMutation({
    networkMode: "always",
    mutationFn: setBrazilOnly,
    onSuccess: (value) => {
      queryClient.setQueryData(["brazil-only"], value);
      void queryClient.invalidateQueries({ queryKey: ["jobs"] });
    },
  });
  const [search, setSearch] = useState("");
  const [seniorities, setSeniorities] = useState<string[]>([]);
  const [workplace, setWorkplace] = useState("");
  const [location, setLocation] = useState("");
  const [minScore, setMinScore] = useState(() => readMinScore(storage()));
  const changeMinScore = (value: number) => {
    setMinScore(value);
    try {
      storage()?.setItem(MIN_SCORE_STORAGE_KEY, String(value));
    } catch {
      // Sem armazenamento local o filtro vale só nesta sessão.
    }
  };
  const [sort, setSort] = useState<JobSort>(() => readSort(storage()));
  const changeSort = (value: JobSort) => {
    setSort(value);
    try {
      storage()?.setItem(SORT_STORAGE_KEY, value);
    } catch {
      // Sem armazenamento local a ordem vale só nesta sessão.
    }
  };
  const [selectedJob, setSelectedJob] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);
  const [listenerError, setListenerError] = useState(false);
  const jobs = useInfiniteQuery({
    queryKey: [
      "jobs",
      search,
      [...seniorities].sort(),
      workplace,
      location,
      minScore,
      sort,
    ],
    initialPageParam: 0,
    queryFn: ({ pageParam }) =>
      listJobs(
        search,
        pageParam,
        seniorities,
        workplace,
        location,
        minScore,
        sort,
      ),
    getNextPageParam: (lastPage, allPages) =>
      lastPage.length === 50 ? allPages.length * 50 : undefined,
    networkMode: "always",
    retry: 0,
  });
  const jobItems = jobs.data?.pages.flat() ?? [];
  const listEmpty = Boolean(jobs.data) && jobItems.length === 0;
  const sources = useQuery({
    queryKey: ["sources"],
    queryFn: listSources,
    enabled: listEmpty,
    retry: 0,
  });
  // Lista vazia: existe alguma vaga sem busca nem filtros?
  const anyJob = useQuery({
    queryKey: ["jobs", "any"],
    queryFn: () => listJobs("", 0, [], "", "", 0),
    enabled: listEmpty,
    retry: 0,
  });
  const empty = emptyReason({
    search,
    filtersActive:
      seniorities.length > 0 || workplace !== "" || location.trim() !== "",
    minScore,
    sources: sources.data,
    hasAnyJob: (anyJob.data?.length ?? 0) > 0,
  });

  const hidden = useQuery({
    queryKey: [
      "jobs",
      "hidden",
      search,
      [...seniorities].sort(),
      workplace,
      location,
      minScore,
    ],
    queryFn: () =>
      countHiddenJobs(search, seniorities, workplace, location, minScore),
    retry: 0,
  });
  const hiddenNotice =
    minScore > 0 && hidden.data
      ? hiddenText(hidden.data.hidden, hidden.data.incomplete)
      : null;
  const brazilNotice = hidden.data
    ? outsideBrazilText(hidden.data.outsideBrazil)
    : null;
  const groupedJobs = groupJobs(jobItems, sort);
  const detail = useQuery({
    queryKey: ["job-detail", selectedJob],
    queryFn: () => getJob(selectedJob as string),
    enabled: selectedJob !== null,
    networkMode: "always",
    retry: 0,
  });
  const openJob = useMutation({
    mutationFn: openJobUrl,
    networkMode: "always",
  });

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void listen("jobs:changed", () => {
      void queryClient.invalidateQueries({ queryKey: ["jobs"] });
      void queryClient.invalidateQueries({ queryKey: ["job-detail"] });
      void queryClient.invalidateQueries({ queryKey: ["job-match"] });
    })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => setListenerError(true));
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [queryClient]);

  return (
    <div>
      <div className="page-title-row">
        <div>
          <p className="eyebrow">OPORTUNIDADES LOCAIS</p>
          <h1>Vagas</h1>
          <p className="page-lede">
            Resultados persistidos neste dispositivo, agrupados pela data de
            descoberta, com a compatibilidade calculada a partir do seu perfil.
          </p>
        </div>
        <div className="jobs-header-actions">
          <RefreshJobsButton />
          {!importing && (
            <Button
              className="secondary-button"
              type="button"
              onClick={() => setImporting(true)}
            >
              <Plus size={14} /> Importar vaga
            </Button>
          )}
        </div>
      </div>
      {importing && <ManualImport onClose={() => setImporting(false)} />}
      {listenerError && (
        <p className="query-error" role="status">
          Atualizações automáticas indisponíveis; atualize a lista manualmente.
        </p>
      )}
      <label className="job-search">
        <Search size={15} />
        <span className="sr-only">Pesquisar vagas</span>
        <input
          value={search}
          onChange={(event) => setSearch(event.target.value)}
          placeholder="Pesquisar título, empresa ou descrição"
          maxLength={100}
        />
      </label>
      <fieldset className="job-filters">
        <legend className="sr-only">Filtros de vagas</legend>
        <label className="brazil-only-toggle">
          <input
            type="checkbox"
            checked={brazilOnly.data ?? true}
            disabled={brazilOnly.isPending || changeBrazilOnly.isPending}
            onChange={(event) => changeBrazilOnly.mutate(event.target.checked)}
          />
          <span>Somente Brasil (estrito)</span>
        </label>
        <div className="seniority-filter">
          <span>Senioridade</span>
          <SeniorityCheckboxes
            selected={seniorities}
            onChange={setSeniorities}
            dropdown
          />
        </div>
        <label>
          <span>Modalidade</span>
          <select
            value={workplace}
            onChange={(event) => setWorkplace(event.target.value)}
          >
            <option value="">Todas</option>
            <option value="unknown">Não informada</option>
            <option value="remote">Remoto</option>
            <option value="hybrid">Híbrido</option>
            <option value="onsite">Presencial</option>
          </select>
        </label>
        <label>
          <span>Compatibilidade mínima</span>
          <select
            value={minScore}
            onChange={(event) => changeMinScore(Number(event.target.value))}
          >
            {MIN_SCORE_OPTIONS.map((value) => (
              <option key={value} value={value}>
                {minScoreLabel(value)}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>Localização</span>
          <input
            value={location}
            onChange={(event) => setLocation(event.target.value)}
            maxLength={100}
            placeholder="Cidade ou região"
          />
        </label>
        <label>
          <span>Ordenar por</span>
          <select
            value={sort}
            onChange={(event) => changeSort(event.target.value as JobSort)}
          >
            {SORT_OPTIONS.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
        </label>
      </fieldset>
      {brazilNotice && (
        <p className="jobs-hidden-notice" role="status">
          {brazilNotice}{" "}
          <button
            type="button"
            className="link-button"
            onClick={() => changeBrazilOnly.mutate(false)}
          >
            Mostrar também as de fora
          </button>
        </p>
      )}
      {hiddenNotice && !listEmpty && (
        <p className="jobs-hidden-notice" role="status">
          {hiddenNotice}{" "}
          <button
            type="button"
            className="link-button"
            onClick={() => changeMinScore(0)}
          >
            Mostrar todas
          </button>
        </p>
      )}
      {jobs.isPending && (
        <div className="jobs-state" role="status">
          Consultando banco local…
        </div>
      )}
      {jobs.isError && (
        <div className="query-error jobs-error" role="alert">
          <AlertCircle size={16} />
          {getIpcErrorMessage(jobs.error)}
        </div>
      )}
      {listEmpty && !jobs.isError && !anyJob.isPending && (
        <div className="empty-panel jobs-empty">
          <div className="empty-symbol">
            <BriefcaseBusiness size={17} />
          </div>
          <h2>{EMPTY_TEXT[empty].title}</h2>
          <p>{EMPTY_TEXT[empty].body}</p>
          {(empty === "no-sources" ||
            empty === "sources-inactive" ||
            empty === "never-collected" ||
            empty === "collected-nothing") && (
            <div className="jobs-empty-actions">
              {empty === "no-sources" || empty === "sources-inactive" ? (
                <Link className="secondary-button primary" to="/sources/find">
                  Encontrar vagas para o seu perfil
                </Link>
              ) : (
                <Link className="secondary-button primary" to="/sources">
                  Abrir Fontes
                </Link>
              )}
              <Button
                className="secondary-button"
                type="button"
                onClick={() => setImporting(true)}
              >
                <Plus size={14} /> Importar vaga
              </Button>
              {empty !== "no-sources" && (
                <Link className="secondary-button" to="/activity">
                  Ver Atividade
                </Link>
              )}
            </div>
          )}
          {empty === "min-score" && (
            <div className="jobs-empty-actions">
              <Button
                className="secondary-button"
                type="button"
                onClick={() => changeMinScore(0)}
              >
                Mostrar todas
              </Button>
            </div>
          )}
        </div>
      )}
      {!jobs.isError && (
        <div className="jobs-list">
          {groupedJobs.map(({ day, jobs: dayJobs }) => (
            <section className="jobs-day-group" key={day ?? "all"}>
              {day && (
                <h2>
                  {new Intl.DateTimeFormat("pt-BR", {
                    dateStyle: "full",
                  }).format(new Date(`${day}T12:00:00`))}
                </h2>
              )}
              {dayJobs.map((job) => (
                <article
                  className="diagnostic-card job-card"
                  key={job.publicId}
                >
                  <div className="job-card-heading">
                    <div>
                      <h2>{job.title}</h2>
                      <p>
                        {job.company ?? "Empresa não informada pela fonte"}
                        {job.location ? ` · ${job.location}` : ""}
                        {job.matchBestDirection
                          ? ` · Melhor para ${job.matchBestDirection}`
                          : ""}
                      </p>
                    </div>
                    <div className="job-badges">
                      <span
                        className="match-badge"
                        data-tone={scoreTone(job.matchScore)}
                        title={
                          job.matchCoverage === null
                            ? "Compatibilidade ainda não calculada"
                            : `${classificationLabel(job.matchClassification)} · cobertura ${job.matchCoverage}%`
                        }
                      >
                        {job.matchScore === null
                          ? "Sem nota"
                          : `${job.matchScore}% · ${classificationLabel(job.matchClassification)}`}
                      </span>
                      {job.matchIncomplete && (
                        <IncompleteBadge
                          reasons={incompleteReasons(
                            job.matchMissingInJob,
                            job.matchMissingInProfile,
                          )}
                          coverage={job.matchCoverage}
                          evaluated={job.matchEvaluatedCriteria}
                          total={job.matchTotalCriteria}
                        />
                      )}
                      {job.matchEligibility === "ineligible" && (
                        <span className="match-badge" data-tone="low">
                          Fora das preferências
                        </span>
                      )}
                      {job.workplace && (
                        <span className="local-badge">
                          {job.workplace === "remote"
                            ? "Remoto"
                            : job.workplace === "hybrid"
                              ? "Híbrido"
                              : job.workplace === "onsite"
                                ? "Presencial"
                                : job.workplace}
                        </span>
                      )}
                    </div>
                  </div>
                  {job.description && (
                    <p className="job-description">{job.description}</p>
                  )}
                  <div className="job-meta">
                    Descoberta{" "}
                    {new Intl.DateTimeFormat("pt-BR", {
                      dateStyle: "medium",
                    }).format(job.firstSeenAt)}{" "}
                    · {job.sourceNames}
                  </div>
                  {(job.countryCode === null || job.workplace === null) && (
                    <p className="location-warning" role="note">
                      Localização ou elegibilidade incerta; confira a vaga
                      original.
                    </p>
                  )}
                  <div className="job-card-actions">
                    <Button
                      className="secondary-button"
                      onClick={() =>
                        setSelectedJob((current) =>
                          current === job.publicId ? null : job.publicId,
                        )
                      }
                      type="button"
                    >
                      {selectedJob === job.publicId
                        ? "Fechar detalhes"
                        : "Ver compatibilidade e detalhes"}
                    </Button>
                    <Button
                      className="secondary-button"
                      onClick={() => openJob.mutate(job.publicId)}
                      disabled={openJob.isPending}
                      type="button"
                    >
                      <ExternalLink size={14} /> Abrir vaga no navegador
                    </Button>
                    <Link
                      className="secondary-button"
                      to="/resumes/$jobId"
                      params={{ jobId: job.publicId }}
                    >
                      <FileText size={14} /> Otimizar currículo para esta vaga
                    </Link>
                    <RegisterApplication jobId={job.publicId} />
                  </div>
                  {selectedJob === job.publicId && (
                    <section
                      className="job-detail-panel"
                      aria-label="Detalhes da vaga"
                    >
                      <MatchExplanation publicId={job.publicId} />
                      {detail.isPending && (
                        <p role="status">Consultando detalhes locais…</p>
                      )}
                      {detail.isError && (
                        <p role="alert">{getIpcErrorMessage(detail.error)}</p>
                      )}
                      {detail.data && !detail.isError && (
                        <>
                          {detail.data.description && (
                            <p className="job-full-description">
                              {detail.data.description}
                            </p>
                          )}
                          <dl>
                            <div>
                              <dt>Publicação</dt>
                              <dd>
                                {detail.data.publishedAt === null
                                  ? "Não informada pela fonte"
                                  : new Intl.DateTimeFormat("pt-BR", {
                                      dateStyle: "medium",
                                    }).format(detail.data.publishedAt)}
                              </dd>
                            </div>
                            <div>
                              <dt>Tipo de contratação</dt>
                              <dd>
                                {detail.data.employmentType ??
                                  "Não informado pela fonte"}
                              </dd>
                            </div>
                            <div>
                              <dt>Senioridade</dt>
                              <dd>
                                {SENIORITY_OPTIONS.find(
                                  (item) =>
                                    item.value === detail.data?.seniority,
                                )?.label ?? "Não informada"}
                              </dd>
                            </div>
                            <div>
                              <dt>Modalidade</dt>
                              <dd>
                                {detail.data.workplace === "remote"
                                  ? "Remoto"
                                  : detail.data.workplace === "hybrid"
                                    ? "Híbrido"
                                    : detail.data.workplace === "onsite"
                                      ? "Presencial"
                                      : "Não informada"}
                              </dd>
                            </div>
                            <div>
                              <dt>Localização</dt>
                              <dd>{detail.data.location ?? "Não informada"}</dd>
                            </div>
                            <div>
                              <dt>Descoberta</dt>
                              <dd>
                                {new Intl.DateTimeFormat("pt-BR", {
                                  dateStyle: "medium",
                                  timeStyle: "short",
                                }).format(detail.data.firstSeenAt)}
                              </dd>
                            </div>
                            <div>
                              <dt>Última verificação</dt>
                              <dd>
                                {new Intl.DateTimeFormat("pt-BR", {
                                  dateStyle: "medium",
                                  timeStyle: "short",
                                }).format(detail.data.lastSeenAt)}
                              </dd>
                            </div>
                          </dl>
                          <div className="job-origins">
                            <strong>Origens</strong>
                            {detail.data.sources.map((origin) => (
                              <div key={`${origin.sourceName}-${origin.url}`}>
                                <span>{origin.sourceName}</span>
                                <code>{origin.url}</code>
                              </div>
                            ))}
                          </div>
                        </>
                      )}
                    </section>
                  )}
                  {openJob.isError && openJob.variables === job.publicId && (
                    <p className="query-error inline-error" role="alert">
                      <AlertCircle size={16} />
                      {getIpcErrorMessage(openJob.error)}
                    </p>
                  )}
                </article>
              ))}
            </section>
          ))}
        </div>
      )}
      {jobs.hasNextPage && !jobs.isError && (
        <Button
          className="secondary-button jobs-more"
          disabled={jobs.isFetchingNextPage}
          onClick={() => void jobs.fetchNextPage()}
          type="button"
        >
          {jobs.isFetchingNextPage
            ? "Carregando mais vagas…"
            : "Carregar mais vagas"}
        </Button>
      )}
      {jobs.isFetchNextPageError && (
        <p className="query-error" role="alert">
          Não foi possível carregar a próxima página. Os resultados já exibidos
          permanecem disponíveis.
        </p>
      )}
    </div>
  );
}
