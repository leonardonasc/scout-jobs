import {
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import {
  AlertCircle,
  BriefcaseBusiness,
  ExternalLink,
  Search,
} from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage, getJob, listJobs, openJobUrl } from "@/lib/tauri";
import { SeniorityCheckboxes } from "./SeniorityCheckboxes";
import { SENIORITY_OPTIONS } from "./seniorities";

export function JobsPage() {
  const queryClient = useQueryClient();
  const [search, setSearch] = useState("");
  const [seniorities, setSeniorities] = useState<string[]>([]);
  const [workplace, setWorkplace] = useState("");
  const [location, setLocation] = useState("");
  const [selectedJob, setSelectedJob] = useState<string | null>(null);
  const [listenerError, setListenerError] = useState(false);
  const jobs = useInfiniteQuery({
    queryKey: ["jobs", search, [...seniorities].sort(), workplace, location],
    initialPageParam: 0,
    queryFn: ({ pageParam }) =>
      listJobs(search, pageParam, seniorities, workplace, location),
    getNextPageParam: (lastPage, allPages) =>
      lastPage.length === 50 ? allPages.length * 50 : undefined,
    networkMode: "always",
    retry: 0,
  });
  const jobItems = jobs.data?.pages.flat() ?? [];

  const groupedJobs = new Map<string, typeof jobItems>();
  for (const job of jobItems) {
    const date = new Date(job.firstSeenAt);
    const localDay = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
    groupedJobs.set(localDay, [...(groupedJobs.get(localDay) ?? []), job]);
  }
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
            descoberta.
          </p>
        </div>
      </div>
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
          <span>Localização</span>
          <input
            value={location}
            onChange={(event) => setLocation(event.target.value)}
            maxLength={100}
            placeholder="Cidade ou região"
          />
        </label>
      </fieldset>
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
      {jobs.data && jobItems.length === 0 && !jobs.isError && (
        <div className="empty-panel jobs-empty">
          <div className="empty-symbol">
            <BriefcaseBusiness size={17} />
          </div>
          <h2>
            {search
              ? "Nenhuma vaga corresponde à busca"
              : "Nenhuma vaga salva ainda"}
          </h2>
          <p>
            As vagas aparecerão aqui depois de uma coleta aprovada e concluída.
          </p>
        </div>
      )}
      {!jobs.isError && (
        <div className="jobs-list">
          {[...groupedJobs.entries()].map(([day, dayJobs]) => (
            <section className="jobs-day-group" key={day}>
              <h2>
                {new Intl.DateTimeFormat("pt-BR", { dateStyle: "full" }).format(
                  new Date(`${day}T12:00:00`),
                )}
              </h2>
              {dayJobs?.map((job) => (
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
                      </p>
                    </div>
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
                        : "Ver detalhes e origens"}
                    </Button>
                    <Button
                      className="secondary-button"
                      onClick={() => openJob.mutate(job.publicId)}
                      disabled={openJob.isPending}
                      type="button"
                    >
                      <ExternalLink size={14} /> Abrir vaga no navegador
                    </Button>
                  </div>
                  {selectedJob === job.publicId && (
                    <section
                      className="job-detail-panel"
                      aria-label="Detalhes da vaga"
                    >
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
