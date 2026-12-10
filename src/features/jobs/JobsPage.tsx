import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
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

export function JobsPage() {
  const queryClient = useQueryClient();
  const [search, setSearch] = useState("");
  const [seniority, setSeniority] = useState("");
  const [workplace, setWorkplace] = useState("");
  const [location, setLocation] = useState("");
  const [selectedJob, setSelectedJob] = useState<string | null>(null);
  const jobs = useQuery({
    queryKey: ["jobs", search, seniority, workplace, location],
    queryFn: () => listJobs(search, 0, seniority, workplace, location),
    networkMode: "always",
    retry: 0,
  });

  const groupedJobs = new Map<string, typeof jobs.data>();
  for (const job of jobs.data ?? []) {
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
    void listen("jobs:changed", () => {
      void queryClient.invalidateQueries({ queryKey: ["jobs"] });
      void queryClient.invalidateQueries({ queryKey: ["job-detail"] });
    }).then((stop) => {
      unlisten = stop;
    });
    return () => unlisten?.();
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
        <label>
          <span>Senioridade</span>
          <select
            value={seniority}
            onChange={(event) => setSeniority(event.target.value)}
          >
            <option value="">Todas</option>
            <option value="unknown">Não informada</option>
            <option value="internship">Estágio</option>
            <option value="junior">Júnior</option>
            <option value="mid">Pleno</option>
            <option value="senior">Sênior</option>
            <option value="lead">Liderança</option>
          </select>
        </label>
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
      {jobs.data?.length === 0 && (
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
      <div className="jobs-list">
        {[...groupedJobs.entries()].map(([day, dayJobs]) => (
          <section className="jobs-day-group" key={day}>
            <h2>
              {new Intl.DateTimeFormat("pt-BR", { dateStyle: "full" }).format(
                new Date(`${day}T12:00:00`),
              )}
            </h2>
            {dayJobs?.map((job) => (
              <article className="diagnostic-card job-card" key={job.publicId}>
                <div className="job-card-heading">
                  <div>
                    <h2>{job.title}</h2>
                    <p>
                      {job.company ?? "Empresa não informada"}
                      {job.location ? ` · ${job.location}` : ""}
                    </p>
                  </div>
                  {job.workplace && (
                    <span className="local-badge">{job.workplace}</span>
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
                    {detail.data && (
                      <>
                        {detail.data.description && (
                          <p className="job-full-description">
                            {detail.data.description}
                          </p>
                        )}
                        <dl>
                          <div>
                            <dt>Senioridade</dt>
                            <dd>{detail.data.seniority ?? "Não informada"}</dd>
                          </div>
                          <div>
                            <dt>Modalidade</dt>
                            <dd>{detail.data.workplace ?? "Não informada"}</dd>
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
    </div>
  );
}
