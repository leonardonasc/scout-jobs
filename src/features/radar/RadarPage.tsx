import { useQuery, useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { AlertCircle, Radar } from "lucide-react";
import { useEffect, useState } from "react";
import { getIpcErrorMessage, getStudyRadar, type RadarItem } from "@/lib/tauri";
import { SeniorityCheckboxes } from "../jobs/SeniorityCheckboxes";

const PERIODS = [
  { value: 7, label: "Últimos 7 dias" },
  { value: 30, label: "Últimos 30 dias" },
  { value: 90, label: "Últimos 90 dias" },
  { value: 0, label: "Todo o histórico" },
];

function RadarList({
  title,
  description,
  items,
  sample,
}: {
  title: string;
  description: string;
  items: RadarItem[];
  sample: number;
}) {
  return (
    <section className="diagnostic-card radar-card" aria-label={title}>
      <h2>{title}</h2>
      <p className="radar-card-description">{description}</p>
      {items.length === 0 ? (
        <p className="profile-empty">Nada a mostrar com estes filtros.</p>
      ) : (
        <ol className="radar-list">
          {items.map((item) => (
            <li key={item.name}>
              <div className="radar-row">
                <strong>{item.name}</strong>
                <span className="radar-count">
                  {item.jobs} de {sample} vagas · {item.share}%
                </span>
              </div>
              <div
                className="radar-bar"
                role="img"
                aria-label={`${item.share}% das vagas`}
              >
                <span
                  className="radar-bar-required"
                  style={{
                    width: `${sample ? (item.requiredJobs / sample) * 100 : 0}%`,
                  }}
                />
                <span
                  className="radar-bar-desired"
                  style={{
                    width: `${sample ? (item.desiredJobs / sample) * 100 : 0}%`,
                  }}
                />
              </div>
              <small>
                Obrigatório em {item.requiredJobs} · desejável em{" "}
                {item.desiredJobs}
              </small>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}

export function RadarPage() {
  const queryClient = useQueryClient();
  const [days, setDays] = useState(30);
  const [seniorities, setSeniorities] = useState<string[]>([]);
  const [workplace, setWorkplace] = useState("");
  const [role, setRole] = useState("");
  const radar = useQuery({
    queryKey: ["radar", days, [...seniorities].sort(), workplace, role],
    queryFn: () => getStudyRadar(days, seniorities, workplace, role),
    networkMode: "always",
    retry: 0,
  });

  // Coleta nova ou perfil alterado mudam o radar.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void listen("jobs:changed", () => {
      void queryClient.invalidateQueries({ queryKey: ["radar"] });
    })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [queryClient]);

  const data = radar.data;
  const period = PERIODS.find((item) => item.value === days)?.label ?? "";

  return (
    <div className="radar-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">MATCHING LOCAL</p>
          <h1>Radar de estudos</h1>
          <p className="page-lede">
            Competências mais pedidas nas vagas que você coletou e que ainda
            faltam no seu perfil. Mostra só a sua amostra, não o mercado todo.
          </p>
        </div>
      </div>
      <fieldset className="job-filters">
        <legend className="sr-only">Filtros do radar</legend>
        <label>
          <span>Período</span>
          <select
            value={days}
            onChange={(event) => setDays(Number(event.target.value))}
          >
            {PERIODS.map((item) => (
              <option key={item.value} value={item.value}>
                {item.label}
              </option>
            ))}
          </select>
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
          <span>Cargo contém</span>
          <input
            value={role}
            onChange={(event) => setRole(event.target.value)}
            maxLength={100}
            placeholder="Ex.: frontend, dados"
          />
        </label>
      </fieldset>

      {radar.isPending && (
        <div className="jobs-state" role="status">
          Calculando o radar…
        </div>
      )}
      {radar.isError && (
        <div className="query-error" role="alert">
          <AlertCircle size={16} />
          {getIpcErrorMessage(radar.error)}
        </div>
      )}
      {data && data.sampleSize === 0 && (
        <div className="empty-panel">
          <div className="empty-symbol">
            <Radar size={17} />
          </div>
          <h2>Nenhuma vaga nesta amostra</h2>
          <p>
            Amplie o período ou os filtros, ou faça uma coleta em Fontes. Vagas
            fora das suas preferências (exclusões) e encerradas não entram.
          </p>
        </div>
      )}
      {data && data.sampleSize > 0 && (
        <>
          <p className="radar-sample" role="note">
            Base: <strong>{data.sampleSize}</strong>{" "}
            {data.sampleSize === 1 ? "vaga" : "vagas"} ({period.toLowerCase()}
            ), {data.jobsWithSkills} com competências reconhecidas. Cada vaga
            conta uma vez por competência.
            {data.smallSample &&
              " Amostra pequena: use como pista, não como tendência."}
          </p>
          <div className="radar-grid">
            <RadarList
              title="O que estudar"
              description="Faltam no seu perfil, das mais pedidas (obrigatório pesa mais) para as menos."
              items={data.gaps}
              sample={data.sampleSize}
            />
            <RadarList
              title="Seus pontos fortes"
              description="Já estão no seu perfil e aparecem bastante nessas vagas."
              items={data.strengths}
              sample={data.sampleSize}
            />
          </div>
        </>
      )}
    </div>
  );
}
