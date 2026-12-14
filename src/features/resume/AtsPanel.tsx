import { Check, X } from "lucide-react";
import type { AtsReport } from "./api";

/** Métrica ATS: cobertura dos requisitos e checagens de estrutura. */
export function AtsPanel({ report }: { report: AtsReport }) {
  return (
    <section className="ats-panel" aria-label="Análise ATS">
      <h2>Análise ATS</h2>
      {report.coverage === null ? (
        <p className="resume-hint">
          A vaga não tem requisitos reconhecidos para medir cobertura.
        </p>
      ) : (
        <p className="ats-coverage">
          <strong>{report.coverage}%</strong> dos requisitos da vaga estão no
          currículo
          {report.achievable !== null &&
            report.achievable > report.coverage &&
            ` (dá para chegar a ${report.achievable}% com o que seu perfil comprova)`}
          .
        </p>
      )}
      {report.present.length > 0 && (
        <p className="resume-hint">Presentes: {report.present.join(", ")}</p>
      )}
      {report.omitted.length > 0 && (
        <p className="resume-hint">
          Você tem, mas não estão nesta versão:{" "}
          <strong>{report.omitted.join(", ")}</strong>
        </p>
      )}
      {report.unproven.length > 0 && (
        <p className="resume-hint">
          Pedidos e não comprovados no perfil: {report.unproven.join(", ")}
        </p>
      )}
      <ul className="ats-checks">
        {report.checks.map((check) => (
          <li key={check.label} className={check.ok ? "ok" : "fail"}>
            {check.ok ? (
              <Check size={13} aria-label="ok" />
            ) : (
              <X size={13} aria-label="atenção" />
            )}
            <span>
              {check.label}
              {check.detail && ` — ${check.detail}`}
            </span>
          </li>
        ))}
      </ul>
      <p className="resume-hint">
        Estimativa local. Não garante aprovação em nenhum sistema de seleção.
      </p>
    </section>
  );
}
