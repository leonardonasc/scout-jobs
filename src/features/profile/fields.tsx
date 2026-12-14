import {
  AlertCircle,
  ArrowDown,
  ArrowUp,
  ChevronRight,
  Trash2,
} from "lucide-react";
import {
  createContext,
  type FormEvent,
  type ReactNode,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { getIpcErrorMessage } from "@/lib/tauri";
import type { ProfileDocument, ProfileWrite, Visibility } from "./api.ts";
import { describeField, FormError, VISIBILITY_OPTIONS } from "./model.ts";

type InputProps = {
  label: string;
  value: string;
  onChange: (value: string) => void;
  maxLength?: number;
  required?: boolean;
  placeholder?: string;
  type?: "text" | "email" | "tel" | "url" | "month";
  hint?: string;
  wide?: boolean;
  disabled?: boolean;
  inputMode?: "decimal" | "numeric" | "text";
};

export function TextField({
  label,
  value,
  onChange,
  maxLength = 120,
  required,
  placeholder,
  type = "text",
  hint,
  wide,
  disabled,
  inputMode,
}: InputProps) {
  const hintId = useId();
  return (
    <label className={wide ? "profile-field wide" : "profile-field"}>
      <span>
        {label}
        {required && <abbr title="obrigatório"> *</abbr>}
      </span>
      <input
        type={type}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        maxLength={maxLength}
        required={required}
        placeholder={placeholder}
        disabled={disabled}
        inputMode={inputMode}
        autoComplete="off"
        spellCheck={type === "text"}
        aria-describedby={hint ? hintId : undefined}
      />
      {hint && <small id={hintId}>{hint}</small>}
    </label>
  );
}

export function TextAreaField({
  label,
  value,
  onChange,
  maxLength = 4000,
  rows = 3,
  hint,
  placeholder,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  maxLength?: number;
  rows?: number;
  hint?: string;
  placeholder?: string;
}) {
  const hintId = useId();
  return (
    <label className="profile-field wide">
      <span>{label}</span>
      <textarea
        value={value}
        onChange={(event) => onChange(event.target.value)}
        maxLength={maxLength}
        rows={rows}
        placeholder={placeholder}
        aria-describedby={hint ? hintId : undefined}
      />
      {hint && <small id={hintId}>{hint}</small>}
    </label>
  );
}

export function SelectField({
  label,
  value,
  onChange,
  options,
  emptyLabel,
  required,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  options: readonly { value: string; label: string }[];
  emptyLabel?: string;
  required?: boolean;
}) {
  return (
    <label className="profile-field">
      <span>{label}</span>
      <select
        value={value}
        onChange={(event) => onChange(event.target.value)}
        required={required}
      >
        {emptyLabel !== undefined && <option value="">{emptyLabel}</option>}
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}

export function VisibilityField({
  label = "Privacidade",
  value,
  onChange,
}: {
  label?: string;
  value: Visibility;
  onChange: (value: Visibility) => void;
}) {
  return (
    <SelectField
      label={label}
      value={value}
      onChange={(next) => onChange(next as Visibility)}
      options={VISIBILITY_OPTIONS}
    />
  );
}

export function CheckboxGroup({
  legend,
  options,
  selected,
  onToggle,
  hint,
}: {
  legend: string;
  options: readonly { value: string; label: string }[];
  selected: string[];
  onToggle: (value: string) => void;
  hint?: string;
}) {
  return (
    <fieldset className="profile-checkboxes wide">
      <legend>{legend}</legend>
      <div>
        {options.map((option) => (
          <label key={option.value} className="profile-check">
            <input
              type="checkbox"
              checked={selected.includes(option.value)}
              onChange={() => onToggle(option.value)}
            />
            {option.label}
          </label>
        ))}
      </div>
      {hint && <small>{hint}</small>}
    </fieldset>
  );
}

export function ItemFrame({
  title,
  subtitle,
  index,
  count,
  onMove,
  onRemove,
  children,
  open,
  onToggle,
}: {
  title: string;
  subtitle?: string;
  index: number;
  count: number;
  onMove: (delta: number) => void;
  onRemove: () => void;
  children: ReactNode;
  /** Recolhível: sem `open`, o item fica sempre aberto. */
  open?: boolean;
  onToggle?: (open: boolean) => void;
}) {
  const position = `${index + 1}`;
  const collapsible = open !== undefined && onToggle !== undefined;
  const bodyId = useId();
  const heading = (
    <>
      <strong>{subtitle?.trim() ? subtitle : title}</strong>
      {subtitle?.trim() && <span className="profile-item-sub">{title}</span>}
    </>
  );
  return (
    <fieldset
      className="profile-item"
      data-collapsed={collapsible && !open ? "" : undefined}
      // Campo inválido num item recolhido: abre para a pessoa ver.
      onInvalidCapture={collapsible && !open ? () => onToggle(true) : undefined}
    >
      <legend className="sr-only">
        {title} {position}
      </legend>
      <div className="profile-item-header">
        {collapsible ? (
          <button
            type="button"
            className="profile-item-toggle"
            aria-expanded={open}
            aria-controls={bodyId}
            onClick={() => onToggle(!open)}
          >
            <ChevronRight size={14} aria-hidden="true" />
            <div className="profile-item-toggle-text">{heading}</div>
          </button>
        ) : (
          <div>
            <strong>{title}</strong>
            {subtitle && <span>{subtitle}</span>}
          </div>
        )}
        <div className="profile-item-actions">
          <button
            type="button"
            className="icon-button"
            onClick={() => onMove(-1)}
            disabled={index === 0}
            aria-label={`Mover item ${position} para cima`}
            title="Mover para cima"
          >
            <ArrowUp size={14} />
          </button>
          <button
            type="button"
            className="icon-button"
            onClick={() => onMove(1)}
            disabled={index === count - 1}
            aria-label={`Mover item ${position} para baixo`}
            title="Mover para baixo"
          >
            <ArrowDown size={14} />
          </button>
          <button
            type="button"
            className="icon-button danger"
            onClick={onRemove}
            aria-label={`Remover item ${position}`}
            title="Remover (aplicado ao salvar)"
          >
            <Trash2 size={14} />
          </button>
        </div>
      </div>
      <div
        className="profile-grid"
        id={bodyId}
        hidden={collapsible && !open ? true : undefined}
      >
        {children}
      </div>
    </fieldset>
  );
}

export type SaveHandler = (write: ProfileWrite) => Promise<ProfileDocument>;

/** Seção registrada para "Salvar tudo" e para o aviso de saída. */
export type DraftEntry = {
  id: string;
  title: string;
  dirty: boolean;
  /**
   * Valida e salva; devolve false se a seção ficou com erro. Em modo
   * silencioso (autosave) campos inválidos só adiam o salvamento, sem
   * mover o foco nem abrir avisos do navegador.
   */
  save: (silent: boolean) => Promise<boolean>;
  discard: () => void;
};

export type DraftRegistry = {
  update: (entry: DraftEntry) => void;
  remove: (id: string) => void;
};

export const DraftRegistryContext = createContext<DraftRegistry | null>(null);

type SectionState = {
  pending: boolean;
  error: string | null;
  savedAt: number | null;
};

/**
 * Cartão de seção: mantém o rascunho, mostra alterações pendentes e erros
 * estruturados. Salvar é feito pela barra global (todas as seções juntas).
 */
export function SectionCard({
  id,
  title,
  description,
  icon,
  dirty,
  onSubmit,
  onDiscard,
  children,
  footerNote,
}: {
  id: string;
  title: string;
  description: string;
  icon: ReactNode;
  dirty: boolean;
  /** Mantido por compatibilidade; salvar fica na barra global. */
  locked?: boolean;
  onSubmit: () => Promise<void>;
  onDiscard: () => void;
  children: ReactNode;
  footerNote?: string;
}) {
  const [state, setState] = useState<SectionState>({
    pending: false,
    error: null,
    savedAt: null,
  });
  const headingId = `${id}-heading`;
  const formRef = useRef<HTMLFormElement>(null);
  const registry = useContext(DraftRegistryContext);

  async function runSave(): Promise<boolean> {
    setState({ pending: true, error: null, savedAt: null });
    try {
      await onSubmit();
      setState({ pending: false, error: null, savedAt: Date.now() });
      return true;
    } catch (error) {
      setState({
        pending: false,
        error: formatProfileError(error),
        savedAt: null,
      });
      return false;
    }
  }

  function discard() {
    setState({ pending: false, error: null, savedAt: null });
    onDiscard();
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    await runSave();
  }

  // Registro sempre com as funções mais recentes (o rascunho muda a cada tecla).
  const latest = useRef({ runSave, discard });
  latest.current = { runSave, discard };
  useEffect(() => {
    registry?.update({
      id,
      title,
      dirty,
      save: async (silent) => {
        const form = formRef.current;
        if (silent && form && !form.checkValidity()) return false;
        if (form && !form.reportValidity()) {
          setState({
            pending: false,
            error: "Revise os campos destacados nesta seção.",
            savedAt: null,
          });
          return false;
        }
        return latest.current.runSave();
      },
      discard: () => latest.current.discard(),
    });
  }, [registry, id, title, dirty]);
  useEffect(() => () => registry?.remove(id), [registry, id]);

  return (
    <section
      className="diagnostic-card profile-section"
      id={id}
      aria-labelledby={headingId}
    >
      <div className="card-heading">
        <div className="heading-icon">{icon}</div>
        <div>
          <h2 id={headingId}>{title}</h2>
          <p>{description}</p>
        </div>
        {dirty && <span className="profile-dirty">Não salvo</span>}
      </div>
      <form
        className="profile-form"
        onSubmit={submit}
        noValidate={false}
        ref={formRef}
      >
        {children}
        {footerNote && (
          <div className="profile-section-footer">
            <small>{footerNote}</small>
          </div>
        )}
        {state.error && (
          <p className="query-error inline-error" role="alert">
            <AlertCircle size={16} />
            {state.error}
          </p>
        )}
      </form>
    </section>
  );
}

export function formatProfileError(error: unknown): string {
  if (error instanceof FormError) {
    const label = describeField(error.field);
    return label ? `${label}: ${error.message}` : error.message;
  }
  const field =
    typeof error === "object" && error !== null && "field" in error
      ? String((error as { field?: unknown }).field ?? "")
      : undefined;
  const label = describeField(field);
  const message = getIpcErrorMessage(error);
  return label ? `${label}: ${message}` : message;
}
