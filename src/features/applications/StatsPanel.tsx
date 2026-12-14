import { useQuery } from "@tanstack/react-query";
import { AlertCircle } from "lucide-react";
import { getIpcErrorMessage } from "@/lib/tauri";
import { applicationStats, type Bucket, type Stage } from "./api";
import { monthLabel, responseRate, stageName } from "./model";

function BucketTable({
  title,
  rows,
  label = (key: string) => key,
}: {
  title: string;
  rows: Bucket[];
  label?: (key: string) => string;
}) {
  if (rows.length === 0) return null;
  return (
    <div className="stats-block">
      <h3>{title}</h3>
      <table>
        <thead>
          <tr>
            <th scope="col">Grupo</th>
            <th scope="col">Enviadas</th>
            <th scope="col">Com retorno</th>
            <th scope="col">Taxa</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.key}>
              <td>{label(row.key)}</td>
              <td>{row.applied}</td>
              <td>{row.responded}</td>
              <td>{responseRate(row)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Estatísticas locais: retorno = mudou de etapa depois do envio. */
export function StatsPanel({ stages }: { stages: Stage[] }) {
  const stats = useQuery({
    queryKey: ["application-stats"],
    queryFn: applicationStats,
    retry: 0,
  });
  if (stats.isPending) return null;
  if (stats.isError) {
    return (
      <p className="inline-error" role="alert">
        <AlertCircle size={14} /> {getIpcErrorMessage(stats.error)}
      </p>
    );
  }
  const data = stats.data;
  if (data.total === 0) return null;
  return (
    <section className="stats-panel" aria-labelledby="stats-title">
      <h2 id="stats-title">Estatísticas</h2>
      <dl className="stats-summary">
        <div>
          <dt>Ativas</dt>
          <dd>{data.active}</dd>
        </div>
        <div>
          <dt>Enviadas</dt>
          <dd>{data.applied}</dd>
        </div>
        <div>
          <dt>Com retorno</dt>
          <dd>
            {data.responded} ({responseRate(data)})
          </dd>
        </div>
        <div>
          <dt>Arquivadas</dt>
          <dd>{data.archived}</dd>
        </div>
      </dl>
      <p className="resume-hint">
        Retorno conta quando a candidatura mudou de etapa depois do envio. Por
        etapa:{" "}
        {data.byStage
          .map(([id, count]) => `${stageName(stages, id)} ${count}`)
          .join(" · ")}
      </p>
      <div className="stats-grid">
        <BucketTable title="Por fonte" rows={data.bySource} />
        <BucketTable title="Por mês" rows={data.byMonth} label={monthLabel} />
        <BucketTable title="Por currículo" rows={data.byResume} />
        <BucketTable title="Por cargo" rows={data.byRole} />
      </div>
    </section>
  );
}
