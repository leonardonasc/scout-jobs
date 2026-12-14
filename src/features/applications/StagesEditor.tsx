import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AlertCircle, ArrowDown, ArrowUp, Plus } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage } from "@/lib/tauri";
import {
  type Stage,
  type StageInput,
  saveStages,
  type TerminalKind,
} from "./api";
import { moveItem, TERMINAL_LABELS, toStageInputs } from "./model";

/** Renomear, reordenar, criar e desativar etapas. Nenhuma é apagada. */
export function StagesEditor({
  stages,
  onClose,
}: {
  stages: Stage[];
  onClose: () => void;
}) {
  const queryClient = useQueryClient();
  const [draft, setDraft] = useState<StageInput[]>(() => toStageInputs(stages));
  const inUse = new Map(stages.map((stage) => [stage.id, stage.inUse]));
  const update = (index: number, patch: Partial<StageInput>) =>
    setDraft((list) =>
      list.map((item, position) =>
        position === index ? { ...item, ...patch } : item,
      ),
    );
  const save = useMutation({
    mutationFn: () => saveStages(draft),
    onSuccess: (saved) => {
      queryClient.setQueryData(["application-stages"], saved);
      void queryClient.invalidateQueries({ queryKey: ["applications"] });
      onClose();
    },
  });
  return (
    <section className="application-form" aria-labelledby="stages-title">
      <h2 id="stages-title">Etapas das candidaturas</h2>
      <p className="resume-hint">
        Etapas não são apagadas: desative as que não usa (depois de mover as
        candidaturas delas). "Marca envio" grava a data de envio ao mover para a
        etapa.
      </p>
      <ol className="stages-list">
        {draft.map((stage, index) => (
          <li key={stage.id ?? `new-${index}`}>
            <input
              aria-label={`Nome da etapa ${index + 1}`}
              maxLength={40}
              value={stage.name}
              onChange={(event) => update(index, { name: event.target.value })}
            />
            <select
              aria-label={`Tipo da etapa ${stage.name}`}
              value={stage.terminalKind ?? ""}
              onChange={(event) =>
                update(index, {
                  terminalKind: (event.target.value ||
                    null) as TerminalKind | null,
                })
              }
            >
              <option value="">Em andamento</option>
              {Object.entries(TERMINAL_LABELS).map(([value, label]) => (
                <option key={value} value={value}>
                  {label}
                </option>
              ))}
            </select>
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={stage.marksApplied}
                onChange={(event) =>
                  update(index, { marksApplied: event.target.checked })
                }
              />
              Marca envio
            </label>
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={stage.active}
                disabled={
                  stage.active &&
                  stage.id !== null &&
                  (inUse.get(stage.id) ?? 0) > 0
                }
                onChange={(event) =>
                  update(index, { active: event.target.checked })
                }
              />
              Ativa
            </label>
            <Button
              type="button"
              className="icon-button"
              aria-label={`Subir ${stage.name}`}
              disabled={index === 0}
              onClick={() => setDraft((list) => moveItem(list, index, -1))}
            >
              <ArrowUp size={14} />
            </Button>
            <Button
              type="button"
              className="icon-button"
              aria-label={`Descer ${stage.name}`}
              disabled={index === draft.length - 1}
              onClick={() => setDraft((list) => moveItem(list, index, 1))}
            >
              <ArrowDown size={14} />
            </Button>
          </li>
        ))}
      </ol>
      {save.isError && (
        <p className="inline-error" role="alert">
          <AlertCircle size={14} /> {getIpcErrorMessage(save.error)}
        </p>
      )}
      <div className="form-actions">
        <Button
          type="button"
          className="secondary-button"
          disabled={draft.length >= 20}
          onClick={() =>
            setDraft((list) => [
              ...list,
              {
                id: null,
                name: "Nova etapa",
                terminalKind: null,
                marksApplied: false,
                active: true,
              },
            ])
          }
        >
          <Plus size={14} /> Nova etapa
        </Button>
        <Button
          type="button"
          className="secondary-button primary"
          disabled={save.isPending}
          onClick={() => save.mutate()}
        >
          Salvar etapas
        </Button>
        <Button type="button" className="secondary-button" onClick={onClose}>
          Cancelar
        </Button>
      </div>
    </section>
  );
}
