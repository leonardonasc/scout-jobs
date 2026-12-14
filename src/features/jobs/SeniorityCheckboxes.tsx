import { Popover } from "@base-ui/react/popover";
import { SENIORITY_OPTIONS, toggleSeniority } from "./seniorities";

type Props = {
  selected: string[];
  onChange: (values: string[]) => void;
  label?: string;
  dropdown?: boolean;
};

export function SeniorityCheckboxes({
  selected,
  onChange,
  label = "Senioridades",
  dropdown = false,
}: Props) {
  const controls = (
    <>
      <div className="multi-select-actions">
        <button
          type="button"
          onClick={() => onChange(SENIORITY_OPTIONS.map((item) => item.value))}
        >
          Selecionar todas
        </button>
        <button type="button" onClick={() => onChange([])}>
          Limpar
        </button>
      </div>
      <p className="multi-select-hint">
        {selected.length === 0
          ? "Nenhuma seleção: todas as senioridades"
          : `${selected.length} de ${SENIORITY_OPTIONS.length} selecionada(s)`}
      </p>
      <fieldset className="seniority-options">
        <legend className="sr-only">{label}</legend>
        {SENIORITY_OPTIONS.map((option) => (
          <label className="source-checkbox-label" key={option.value}>
            <input
              type="checkbox"
              checked={selected.includes(option.value)}
              onChange={() => onChange(toggleSeniority(selected, option.value))}
            />
            {option.label}
          </label>
        ))}
      </fieldset>
    </>
  );

  if (!dropdown) return <div className="seniority-checkboxes">{controls}</div>;

  return (
    <Popover.Root>
      <Popover.Trigger
        className="multi-select-trigger"
        aria-label={`${label}: abrir seleção múltipla`}
      >
        {selected.length === 0
          ? "Todas as senioridades"
          : `${selected.length} selecionada(s)`}
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Positioner side="bottom" align="start" sideOffset={5}>
          <Popover.Popup className="multi-select-panel">
            {controls}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
