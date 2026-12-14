import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { AlertCircle, FileText } from "lucide-react";
import { getIpcErrorMessage } from "@/lib/tauri";
import { listResumes } from "./api";
import { generatorLabel } from "./model";

const CLOSED = new Set(["closed", "suspected_closed"]);

/** Todos os currículos salvos, um por vaga. */
export function ResumesPage() {
  const resumes = useQuery({
    queryKey: ["resumes"],
    queryFn: listResumes,
    retry: 0,
  });
  return (
    <div className="resumes-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">DOCUMENTOS</p>
          <h1>Currículos</h1>
          <p className="page-lede">
            Currículos salvos, um por vaga, com todas as versões. Para criar um
            novo, abra uma vaga e use "Otimizar currículo para esta vaga".
          </p>
        </div>
        <Link className="secondary-button" to="/jobs">
          Ir para as vagas
        </Link>
      </div>
      {resumes.isPending && <p role="status">Carregando currículos…</p>}
      {resumes.isError && (
        <p className="inline-error" role="alert">
          <AlertCircle size={14} /> {getIpcErrorMessage(resumes.error)}
        </p>
      )}
      {resumes.data?.length === 0 && (
        <p className="profile-empty">
          Nenhum currículo salvo ainda. Abra uma vaga e clique em "Otimizar
          currículo para esta vaga".
        </p>
      )}
      {resumes.data && resumes.data.length > 0 && (
        <ul className="resumes-list">
          {resumes.data.map((item) => (
            <li key={item.jobId}>
              <Link
                className="resumes-row"
                to="/resumes/$jobId"
                params={{ jobId: item.jobId }}
              >
                <FileText size={16} aria-hidden="true" />
                <span className="resumes-main">
                  <strong>{item.jobTitle}</strong>
                  <span className="resume-hint">
                    {item.company ?? "Empresa não informada"}
                    {CLOSED.has(item.jobStatus) && " · vaga encerrada"}
                  </span>
                </span>
                <span className="resumes-meta">
                  Versão {item.latestVersionNo}
                  {item.versions > 1 && ` de ${item.versions}`} ·{" "}
                  {generatorLabel(item.latestGenerator)}
                  <br />
                  {new Intl.DateTimeFormat("pt-BR", {
                    dateStyle: "short",
                    timeStyle: "short",
                  }).format(item.updatedAt)}
                  {item.exports > 0 && ` · ${item.exports} PDF exportado(s)`}
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
