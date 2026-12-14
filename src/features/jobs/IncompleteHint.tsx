import { Popover } from "@base-ui/react/popover";
import { Link } from "@tanstack/react-router";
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
 * Selo "Análise incompleta": a explicação abre ao passar o mouse, ao clicar
 * ou pelo teclado (Enter/Espaço; Esc fecha). O painel fica num portal no
 * body (Popover do Base UI), então não é cortado pelo cartão nem pela lista
 * e vira de lado quando falta espaço na janela. O link de Meu contexto
 * continua alcançável pelo teclado.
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
  return (
    <Popover.Root>
      <Popover.Trigger
        className="match-badge incomplete-badge"
        data-tone="incomplete"
        openOnHover
        delay={150}
        closeDelay={200}
      >
        Análise incompleta
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Positioner
          className="floating-layer"
          side="bottom"
          align="start"
          sideOffset={6}
          collisionPadding={8}
        >
          <Popover.Popup className="incomplete-tooltip">
            <Popover.Title className="sr-only">
              Por que a análise está incompleta
            </Popover.Title>
            <IncompleteDetails
              reasons={reasons}
              coverage={coverageText(coverage, evaluated, total)}
            />
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
