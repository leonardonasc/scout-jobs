import { Plus, Sparkles, X } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { detectStacks } from "./api.ts";
import { TextAreaField } from "./fields.tsx";
import {
  addDetectedStacks,
  type ExperienceForm,
  joinComma,
  joinMonthYear,
  MONTH_NAMES,
  missingStacks,
  splitComma,
  splitMonthYear,
  stackKey,
} from "./model.ts";

type Update = (patch: Partial<ExperienceForm>) => void;

const DETECT_DELAY_MS = 400;

/**
 * Descrição da experiência + stacks em chips. As tecnologias que passam a
 * aparecer na descrição entram sozinhas (sem repetir nem apagar as da
 * pessoa); detectadas que ela removeu ficam como sugestão discreta.
 */
export function ExperienceDescriptionAndStacks({
  item,
  update,
}: {
  item: ExperienceForm;
  update: Update;
}) {
  // Refs: `update` muda a cada render e não deve reiniciar a detecção.
  const latest = useRef(item);
  latest.current = item;
  const apply = useRef(update);
  apply.current = update;
  const description = item.description;

  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(() => {
      detectStacks(description)
        .then((detected) => {
          if (cancelled) return;
          const current = latest.current;
          // Primeira leitura (item carregado): não mexe nas stacks salvas,
          // só registra o que a descrição cita para sugerir.
          if (current.detectedStacks === null) {
            apply.current({ detectedStacks: detected });
            return;
          }
          const { stacksText, added } = addDetectedStacks(
            current.stacksText,
            detected,
            current.detectedStacks,
          );
          apply.current({
            detectedStacks: detected,
            stacksText,
            autoStacks: [...current.autoStacks, ...added],
          });
        })
        .catch(() => {
          // Sem detecção a pessoa continua editando as stacks à mão.
        });
    }, DETECT_DELAY_MS);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [description]);

  const stacks = splitComma(item.stacksText);
  const suggestions = missingStacks(item.stacksText, item.detectedStacks ?? []);
  const autoKeys = new Set(item.autoStacks.map(stackKey));
  const added = stacks.filter((name) => autoKeys.has(stackKey(name)));

  return (
    <>
      <TextAreaField
        label="Descrição"
        value={item.description}
        onChange={(value) => update({ description: value })}
        maxLength={10000}
        rows={5}
        hint="O que você fez, resultados e tecnologias. Tecnologias citadas aqui entram nas stacks."
      />
      <StackChips
        stacks={stacks}
        autoKeys={autoKeys}
        onChange={(next) => update({ stacksText: joinComma(next) })}
      />
      <p className="stack-detected wide" aria-live="polite">
        {added.length > 0 && (
          <>
            <Sparkles size={12} aria-hidden="true" /> Detectadas na descrição:{" "}
            {added.join(", ")}. Remova se não fizer sentido.
          </>
        )}
        {added.length === 0 && suggestions.length > 0 && (
          <>
            <Sparkles size={12} aria-hidden="true" /> A descrição cita{" "}
            {suggestions.join(", ")}.{" "}
            <button
              type="button"
              className="link-button"
              onClick={() =>
                update({
                  stacksText: joinComma([...stacks, ...suggestions]),
                  autoStacks: [...item.autoStacks, ...suggestions],
                })
              }
            >
              Adicionar às stacks
            </button>
          </>
        )}
      </p>
    </>
  );
}

function StackChips({
  stacks,
  autoKeys,
  onChange,
}: {
  stacks: string[];
  autoKeys: Set<string>;
  onChange: (next: string[]) => void;
}) {
  const inputId = useId();
  const [name, setName] = useState("");

  function add() {
    const known = new Set(stacks.map(stackKey));
    const fresh: string[] = [];
    for (const value of splitComma(name)) {
      const key = stackKey(value);
      if (!known.has(key)) {
        known.add(key);
        fresh.push(value.slice(0, 60));
      }
    }
    if (fresh.length > 0) onChange([...stacks, ...fresh].slice(0, 40));
    setName("");
  }

  return (
    <div className="profile-field wide">
      <label htmlFor={inputId}>Stacks usadas</label>
      {stacks.length > 0 && (
        <ul className="skill-chips" aria-label="Stacks usadas">
          {stacks.map((stack, index) => (
            <li
              key={stack}
              className="skill-chip"
              data-auto={autoKeys.has(stackKey(stack)) || undefined}
            >
              <span>{stack}</span>
              <button
                type="button"
                aria-label={`Remover ${stack}`}
                onClick={() =>
                  onChange(stacks.filter((_, position) => position !== index))
                }
              >
                <X size={12} />
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="skill-entry">
        <input
          id={inputId}
          value={name}
          onChange={(event) => setName(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              add();
            }
          }}
          placeholder="Ex.: React, TypeScript (Enter para adicionar)"
          maxLength={400}
          autoComplete="off"
        />
        <Button
          className="secondary-button"
          type="button"
          onClick={add}
          disabled={name.trim() === ""}
        >
          <Plus size={14} />
          Adicionar
        </Button>
      </div>
    </div>
  );
}

/** Mês (opcional) e ano; sem mês grava só o ano (`AAAA-00`). */
export function MonthYearField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  const id = useId();
  const parts = splitMonthYear(value);
  // Ano em edição: só vira valor quando tem 4 dígitos.
  const [yearText, setYearText] = useState(parts.year);
  useEffect(() => {
    setYearText(parts.year);
  }, [parts.year]);
  return (
    <fieldset className="profile-field month-year-field">
      <legend>{label}</legend>
      <div className="month-year-row">
        <label className="sr-only" htmlFor={`${id}-month`}>
          {label}: mês
        </label>
        <select
          id={`${id}-month`}
          value={parts.month}
          disabled={parts.year === ""}
          onChange={(event) =>
            onChange(joinMonthYear(parts.year, event.target.value))
          }
        >
          <option value="">Só o ano</option>
          {MONTH_NAMES.map((name, index) => {
            const month = String(index + 1).padStart(2, "0");
            return (
              <option key={month} value={month}>
                {name}
              </option>
            );
          })}
        </select>
        <label className="sr-only" htmlFor={`${id}-year`}>
          {label}: ano
        </label>
        <input
          id={`${id}-year`}
          inputMode="numeric"
          placeholder="Ano"
          maxLength={4}
          value={yearText}
          autoComplete="off"
          onChange={(event) => {
            const text = event.target.value.replace(/\D/g, "").slice(0, 4);
            setYearText(text);
            if (text === "") onChange("");
            else if (text.length === 4)
              onChange(joinMonthYear(text, parts.month));
          }}
        />
      </div>
    </fieldset>
  );
}
