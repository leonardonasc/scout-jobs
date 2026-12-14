import { Link } from "@tanstack/react-router";
import { useId } from "react";
import { coverageText, type IncompleteReasons } from "./matchModel";

/** Lista dos motivos, separada entre a vaga e o perfil. */
export function IncompleteDetails({
  reasons,
  coverage,
}: {
  reasons: IncompleteReasons;
  coverage: string;
}) {
  return (
    <>
      <p className="incomplete-coverage">{coverage}</p>
      {reasons.job.length > 0 && (
        <div>
          <strong>O que falta na vaga</strong>
          <ul>
            {reasons.job.map((reason) => (
              <li key={reason}>{reason}</li>
            ))}
          </ul>
        </div>
      )}
      {reasons.profile.length > 0 && (
        <div>
          <strong>O que falta no seu perfil</strong>
          <ul>
            {reasons.profile.map((reason) => (
              <li key={reason}>{reason}</li>
            ))}
          </ul>
          <Link to="/profile" className="incomplete-link">
            Completar em Meu contexto
          </Link>
        </div>
      )}
      {reasons.job.length === 0 && reasons.profile.length === 0 && (
        <p className="incomplete-note">
          Abra os detalhes da vaga para recalcular os motivos.
        </p>
      )}
    </>
  );
}

/**
 * Selo "Análise incompleta" com a explicação ao passar o mouse ou focar
 * pelo teclado (Esc fecha). A dica fica dentro do selo para o link de
 * Meu contexto continuar alcançável.
 */
export function IncompleteBadge({
  reasons,
  coverage,
  evaluated,
  total,
}: {
  reasons: IncompleteReasons;
  coverage: number | null;
  evaluated: number | null;
  total: number | null;
}) {
  const tooltipId = useId();
  return (
    <span className="incomplete-hint">
      <button
        type="button"
        className="match-badge"
        data-tone="incomplete"
        aria-describedby={tooltipId}
        onKeyDown={(event) => {
          if (event.key === "Escape") event.currentTarget.blur();
        }}
      >
        Análise incompleta
      </button>
      <span className="incomplete-tooltip" role="tooltip" id={tooltipId}>
        <IncompleteDetails
          reasons={reasons}
          coverage={coverageText(coverage, evaluated, total)}
        />
      </span>
    </span>
  );
}
