import { useQuery } from "@tanstack/react-query";
import { getIpcErrorMessage, getJobMatch } from "@/lib/tauri";
import { IncompleteDetails } from "./IncompleteHint";
import {
  classificationLabel,
  coverageText,
  incompleteReasons,
  STATUS_LABELS,
  scoreTone,
  TIER_LABELS,
} from "./matchModel";

/** Por que a vaga tem esta nota: critérios, requisitos e lacunas. */
export function MatchExplanation({ publicId }: { publicId: string }) {
  const match = useQuery({
    queryKey: ["job-match", publicId],
    queryFn: () => getJobMatch(publicId),
    networkMode: "always",
    retry: 0,
  });

  if (match.isPending) return <p role="status">Calculando compatibilidade…</p>;
  if (match.isError)
    return <p role="alert">{getIpcErrorMessage(match.error)}</p>;
  const result = match.data;
  if (!result) return null;

  const required = result.requirements.filter(
    (item) => item.tier === "required",
  );
  const desired = result.requirements.filter((item) => item.tier === "desired");

  return (
    <section className="match-explanation" aria-label="Compatibilidade">
      <header>
        <strong data-tone={scoreTone(result.score)}>
          {result.score === null ? "Sem nota" : `${result.score}%`}
        </strong>
        <span className="match-summary">
          {classificationLabel(result.classification)} · cobertura{" "}
          {result.coverage}% dos critérios
        </span>
      </header>
      {result.eligibility === "ineligible" && (
        <p className="match-warning" role="note">
          Fora das suas preferências: {result.eligibilityReasons.join("; ")}
        </p>
      )}
      {result.incomplete && (
        <div className="match-warning incomplete-panel" role="note">
          <strong>Análise incompleta</strong>
          <IncompleteDetails
            reasons={incompleteReasons(
              result.missingInJob,
              result.missingInProfile,
              result.incompleteReasons,
            )}
            coverage={coverageText(
              result.coverage,
              result.evaluatedCriteria,
              result.totalCriteria,
            )}
          />
          <p className="incomplete-note">
            Com compatibilidade mínima, ela só aparece se a nota atingir o
            corte.
          </p>
        </div>
      )}
      {result.directions.length > 1 && (
        <div className="match-requirements">
          <strong>Por direcionamento</strong>
          <ul>
            {result.directions.map((direction) => (
              <li
                key={direction.name}
                data-status={
                  direction.name === result.bestDirection ? "met" : undefined
                }
              >
                <span>
                  {direction.name}:{" "}
                  {direction.score === null
                    ? "sem nota"
                    : `${direction.score}%`}
                </span>
                <small>
                  {direction.focusHits.length > 0
                    ? `Foco pedido: ${direction.focusHits.join(", ")}`
                    : "Nenhuma competência de foco pedida"}
                </small>
              </li>
            ))}
          </ul>
        </div>
      )}
      <ul className="match-criteria">
        {result.criteria.map((criterion) => (
          <li key={criterion.key} data-tone={scoreTone(criterion.score)}>
            <span>{criterion.label}</span>
            <span className="match-criterion-score">
              {criterion.score === null ? "—" : `${criterion.score}%`}
            </span>
            <small>{criterion.detail}</small>
          </li>
        ))}
      </ul>
      {[
        { title: "Obrigatórios", items: required },
        { title: "Desejáveis", items: desired },
      ].map(
        (group) =>
          group.items.length > 0 && (
            <div className="match-requirements" key={group.title}>
              <strong>{group.title}</strong>
              <ul>
                {group.items.map((item) => (
                  <li
                    key={`${item.kind}-${item.name}`}
                    data-status={item.status}
                    title={TIER_LABELS[item.tier]}
                  >
                    <span>{item.name}</span>
                    <small>
                      {STATUS_LABELS[item.status]}
                      {item.evidence ? ` · ${item.evidence}` : ""}
                    </small>
                  </li>
                ))}
              </ul>
            </div>
          ),
      )}
      <p className="match-footnote">
        Cálculo local e determinístico, sem IA. Projetos comprovam competências,
        mas não contam como anos de experiência.
      </p>
    </section>
  );
}
