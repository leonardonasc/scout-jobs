import {
  Award,
  BookOpen,
  BriefcaseBusiness,
  Compass,
  FolderGit2,
  Languages as LanguagesIcon,
  Link2,
  Plus,
  SlidersHorizontal,
  Sparkles,
  UserRound,
  X,
} from "lucide-react";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import type {
  PersonalVisibility,
  ProfileBasics,
  ProfileDocument,
  ProfileWrite,
} from "./api.ts";
import {
  CheckboxGroup,
  ItemFrame,
  type SaveHandler,
  SectionCard,
  SelectField,
  TextAreaField,
  TextField,
  VisibilityField,
} from "./fields.tsx";
import {
  applyCertificationPatch,
  applyEducationPatch,
  applyExperiencePatch,
  applyLanguagePatch,
  applyProjectPatch,
  applySkillPatch,
  foldKey,
  type ImportPatch,
} from "./importModel.ts";
import {
  addTargetRoles,
  type CertificationForm,
  CONTRACT_OPTIONS,
  cardStacks,
  certificationToForm,
  EDUCATION_KIND_OPTIONS,
  EDUCATION_STATUS_OPTIONS,
  type EducationForm,
  type ExperienceForm,
  educationToForm,
  experienceToForm,
  formToCertification,
  formToEducation,
  formToExperience,
  formToLanguage,
  formToPreferences,
  formToProject,
  formToSkill,
  LANGUAGE_LEVEL_OPTIONS,
  type LanguageForm,
  languageToForm,
  monthYearLabel,
  moveItem,
  newCertification,
  newEducation,
  newExperience,
  newLanguage,
  newProject,
  newSkill,
  PROFILE_SENIORITIES,
  PROJECT_KIND_OPTIONS,
  type PreferencesForm,
  type ProjectForm,
  preferencesToForm,
  projectToForm,
  rebaseDraft,
  removeAt,
  replaceAt,
  roleSuggestions,
  SALARY_PERIOD_OPTIONS,
  type SkillForm,
  sameDraft,
  shortUrl,
  skillToForm,
  targetRolesFromDirections,
  targetRolesToDirections,
  toggleValue,
  WORKPLACE_OPTIONS,
} from "./model.ts";
import {
  ExperienceDescriptionAndStacks,
  MonthYearField,
} from "./stackFields.tsx";

type SectionProps = {
  document: ProfileDocument;
  save: SaveHandler;
  locked: boolean;
  /** Itens de importação aceitos na revisão; entram só no rascunho. */
  patch?: ImportPatch | null;
};

/** Aplica cada patch uma única vez (por `seq`) ao rascunho da seção. */
function useImportPatch(
  patch: ImportPatch | null | undefined,
  apply: (patch: ImportPatch) => void,
) {
  const applied = useRef(0);
  const applyRef = useRef(apply);
  applyRef.current = apply;
  useEffect(() => {
    if (!patch || patch.seq <= applied.current) return;
    applied.current = patch.seq;
    applyRef.current(patch);
  }, [patch]);
}

function useDraft<T>(initial: () => T) {
  const [base, setBase] = useState(initial);
  const [draft, setDraft] = useState(base);
  return {
    draft,
    setDraft,
    dirty: !sameDraft(base, draft),
    /**
     * Após salvar: a base vira o que ficou no banco. O rascunho só é trocado
     * se não mudou desde o envio (autosave não apaga o que foi digitado
     * enquanto a gravação acontecia).
     */
    reset(next: T, sent?: T) {
      setBase(next);
      setDraft((current) =>
        sent === undefined ? next : rebaseDraft(current, sent, next),
      );
    },
    discard() {
      setDraft(base);
    },
  };
}

// ---------------------------------------------------------------------------
// Dados pessoais
// ---------------------------------------------------------------------------

type BasicsForm = {
  fullName: string;
  headline: string;
  summary: string;
  email: string;
  phone: string;
  city: string;
  region: string;
  countryCode: string;
  linkedin: string;
  github: string;
  portfolio: string;
  website: string;
  seniority: string;
  freeContext: string;
  visibility: PersonalVisibility;
};

function basicsToForm(value: ProfileBasics): BasicsForm {
  return {
    fullName: value.fullName,
    headline: value.headline ?? "",
    summary: value.summary ?? "",
    email: value.email ?? "",
    phone: value.phone ?? "",
    city: value.city ?? "",
    region: value.region ?? "",
    countryCode: value.countryCode ?? "",
    linkedin: value.links.linkedin ?? "",
    github: value.links.github ?? "",
    portfolio: value.links.portfolio ?? "",
    website: value.links.website ?? "",
    seniority: value.seniority ?? "",
    freeContext: value.freeContext ?? "",
    visibility: value.visibility,
  };
}

function formToBasics(form: BasicsForm): ProfileBasics {
  const orNull = (value: string) => (value.trim() === "" ? null : value);
  return {
    fullName: form.fullName,
    headline: orNull(form.headline),
    summary: orNull(form.summary),
    email: orNull(form.email),
    phone: orNull(form.phone),
    city: orNull(form.city),
    region: orNull(form.region),
    countryCode: orNull(form.countryCode),
    links: {
      linkedin: orNull(form.linkedin),
      github: orNull(form.github),
      portfolio: orNull(form.portfolio),
      website: orNull(form.website),
    },
    seniority: orNull(form.seniority) as ProfileBasics["seniority"],
    freeContext: orNull(form.freeContext),
    visibility: form.visibility,
  };
}

export function BasicsSection({ document, save, locked, patch }: SectionProps) {
  const { draft, setDraft, dirty, reset, discard } = useDraft(() =>
    basicsToForm(document.basics),
  );
  useImportPatch(patch, (next) =>
    setDraft((current) => ({ ...current, ...next.basics })),
  );
  const set = (patch: Partial<BasicsForm>) =>
    setDraft((current) => ({ ...current, ...patch }));
  const setVisibility = (patch: Partial<PersonalVisibility>) =>
    setDraft((current) => ({
      ...current,
      visibility: { ...current.visibility, ...patch },
    }));

  return (
    <SectionCard
      id="profile-basics"
      title="Dados pessoais"
      description="Identificação, contato e resumo profissional."
      icon={<UserRound size={16} />}
      dirty={dirty}
      locked={locked}
      onDiscard={discard}
      onSubmit={async () => {
        const sent = draft;
        const result = await save({
          kind: "basics",
          basics: formToBasics(sent),
        });
        reset(basicsToForm(result.basics), sent);
      }}
      footerNote="Contato fica fora do contexto de IA por padrão e só é inserido no currículo."
    >
      <div className="profile-grid">
        <TextField
          label="Nome completo"
          value={draft.fullName}
          onChange={(fullName) => set({ fullName })}
        />
        <TextField
          label="Título profissional"
          value={draft.headline}
          onChange={(headline) => set({ headline })}
          placeholder="Ex.: Desenvolvedor Full Stack"
        />
        <SelectField
          label="Senioridade atual"
          value={draft.seniority}
          onChange={(seniority) => set({ seniority })}
          options={PROFILE_SENIORITIES}
          emptyLabel="Não informada"
        />
        <VisibilityField
          label="Privacidade do resumo"
          value={draft.visibility.summary}
          onChange={(summary) => setVisibility({ summary })}
        />
        <TextAreaField
          label="Resumo profissional"
          value={draft.summary}
          onChange={(summary) => set({ summary })}
          rows={4}
        />
        <TextField
          label="E-mail"
          type="email"
          value={draft.email}
          onChange={(email) => set({ email })}
          maxLength={254}
        />
        <TextField
          label="Telefone"
          type="tel"
          value={draft.phone}
          onChange={(phone) => set({ phone })}
          maxLength={30}
        />
        <VisibilityField
          label="Privacidade do contato"
          value={draft.visibility.contact}
          onChange={(contact) => setVisibility({ contact })}
        />
        <TextField
          label="Cidade"
          value={draft.city}
          onChange={(city) => set({ city })}
        />
        <TextField
          label="UF/região"
          value={draft.region}
          onChange={(region) => set({ region })}
        />
        <TextField
          label="País (sigla)"
          value={draft.countryCode}
          onChange={(countryCode) => set({ countryCode })}
          maxLength={2}
          placeholder="BR"
        />
        <VisibilityField
          label="Privacidade da localização"
          value={draft.visibility.location}
          onChange={(location) => setVisibility({ location })}
        />
        <TextField
          label="LinkedIn"
          type="url"
          value={draft.linkedin}
          onChange={(linkedin) => set({ linkedin })}
          maxLength={300}
        />
        <TextField
          label="GitHub"
          type="url"
          value={draft.github}
          onChange={(github) => set({ github })}
          maxLength={300}
        />
        <TextField
          label="Portfólio"
          type="url"
          value={draft.portfolio}
          onChange={(portfolio) => set({ portfolio })}
          maxLength={300}
        />
        <VisibilityField
          label="Privacidade dos links"
          value={draft.visibility.links}
          onChange={(links) => setVisibility({ links })}
        />
      </div>
    </SectionCard>
  );
}

// ---------------------------------------------------------------------------
// Preferências de vaga
// ---------------------------------------------------------------------------

export function PreferencesSection({ document, save, locked }: SectionProps) {
  const { draft, setDraft, dirty, reset, discard } = useDraft<PreferencesForm>(
    () => preferencesToForm(document.preferences),
  );
  const set = (patch: Partial<PreferencesForm>) =>
    setDraft((current) => ({ ...current, ...patch }));

  return (
    <SectionCard
      id="profile-preferences"
      title="Preferências de vaga"
      description="Modalidade, região, senioridade, contrato e faixa salarial."
      icon={<SlidersHorizontal size={16} />}
      dirty={dirty}
      locked={locked}
      onDiscard={discard}
      onSubmit={async () => {
        const sent = draft;
        const result = await save({
          kind: "preferences",
          preferences: formToPreferences(sent),
        });
        reset(preferencesToForm(result.preferences), sent);
      }}
    >
      <div className="profile-grid">
        <CheckboxGroup
          legend="Modalidades"
          options={WORKPLACE_OPTIONS}
          selected={draft.workplaces}
          onToggle={(value) =>
            set({ workplaces: toggleValue(draft.workplaces, value) })
          }
        />
        <label className="profile-check wide">
          <input
            type="checkbox"
            checked={draft.remoteBrazil}
            onChange={(event) => set({ remoteBrazil: event.target.checked })}
          />
          Aceito vagas remotas no Brasil fora da minha região
        </label>
        <TextField
          label="Regiões para presencial/híbrido (vírgula)"
          value={draft.regionsText}
          onChange={(regionsText) => set({ regionsText })}
          maxLength={1300}
          wide
          placeholder="Informe sua região"
        />
        <CheckboxGroup
          legend="Senioridades desejadas"
          options={PROFILE_SENIORITIES}
          selected={draft.seniorities}
          onToggle={(value) =>
            set({ seniorities: toggleValue(draft.seniorities, value) })
          }
          hint="Nenhuma seleção significa todas."
        />
        <CheckboxGroup
          legend="Tipos de contrato"
          options={CONTRACT_OPTIONS}
          selected={draft.contractTypes}
          onToggle={(value) =>
            set({ contractTypes: toggleValue(draft.contractTypes, value) })
          }
        />
        <TextField
          label="Salário mínimo (opcional)"
          value={draft.salaryMinText}
          onChange={(salaryMinText) => set({ salaryMinText })}
          inputMode="decimal"
          maxLength={20}
          placeholder="Ex.: 8000"
        />
        <TextField
          label="Salário máximo (opcional)"
          value={draft.salaryMaxText}
          onChange={(salaryMaxText) => set({ salaryMaxText })}
          inputMode="decimal"
          maxLength={20}
        />
        <TextField
          label="Moeda"
          value={draft.salaryCurrency ?? ""}
          onChange={(salaryCurrency) =>
            set({ salaryCurrency: salaryCurrency.toUpperCase() })
          }
          maxLength={3}
          placeholder="BRL"
        />
        <SelectField
          label="Período"
          value={draft.salaryPeriod ?? "month"}
          onChange={(salaryPeriod) => set({ salaryPeriod })}
          options={SALARY_PERIOD_OPTIONS}
        />
        <TextField
          label="Termos a evitar (vírgula)"
          value={draft.exclusionsText}
          onChange={(exclusionsText) => set({ exclusionsText })}
          maxLength={3900}
          wide
          hint="Usado pelo matching (Fase 4) para sinalizar vagas indesejadas."
        />
      </div>
    </SectionCard>
  );
}

// ---------------------------------------------------------------------------
// Listas
// ---------------------------------------------------------------------------

type ListSectionProps<F extends { key: string }> = SectionProps & {
  id: string;
  title: string;
  description: string;
  icon: ReactNode;
  itemLabel: string;
  addLabel: string;
  emptyText: string;
  fromDocument: (document: ProfileDocument) => F[];
  toWrite: (items: F[]) => ProfileWrite;
  newItem: () => F;
  subtitle: (item: F) => string;
  renderItem: (
    item: F,
    update: (patch: Partial<F>) => void,
    index: number,
  ) => ReactNode;
  footerNote?: string;
  applyPatch?: (items: F[], patch: ImportPatch) => F[];
  /**
   * stack: todos abertos; accordion: recolhíveis (novos abrem);
   * cards: grade de cartões pequenos, edição num diálogo.
   */
  layout?: "stack" | "accordion" | "cards";
  /** Face do cartão (layout cards). */
  card?: (item: F) => ReactNode;
  /** Texto pesquisável do item (layout cards). */
  searchText?: (item: F) => string;
};

/** A partir de quantos cartões aparece a busca. */
const CARD_SEARCH_FROM = 7;

function ListSection<F extends { key: string }>({
  document,
  save,
  locked,
  id,
  title,
  description,
  icon,
  itemLabel,
  addLabel,
  emptyText,
  fromDocument,
  toWrite,
  newItem,
  subtitle,
  renderItem,
  footerNote,
  patch,
  applyPatch,
  layout = "stack",
  card,
  searchText,
}: ListSectionProps<F>) {
  const { draft, setDraft, dirty, reset, discard } = useDraft(() =>
    fromDocument(document),
  );
  useImportPatch(patch, (next) => {
    if (applyPatch) setDraft((items) => applyPatch(items, next));
  });
  // Itens abertos (accordion) ou o item em edição (cards), pela chave.
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const [editing, setEditing] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const searchId = useId();
  const setOpen = (key: string, open: boolean) =>
    setExpanded((current) => {
      const next = new Set(current);
      if (open) next.add(key);
      else next.delete(key);
      return next;
    });
  const needle = foldKey(query);
  const visible = (item: F) =>
    needle === "" || !searchText || foldKey(searchText(item)).includes(needle);
  const frame = (item: F, index: number) => (
    <ItemFrame
      key={item.key}
      title={`${itemLabel} ${index + 1}`}
      subtitle={subtitle(item)}
      index={index}
      count={draft.length}
      onMove={(delta) => setDraft((items) => moveItem(items, index, delta))}
      onRemove={() => {
        if (editing === item.key) setEditing(null);
        setDraft((items) => removeAt(items, index));
      }}
      open={layout === "accordion" ? expanded.has(item.key) : undefined}
      onToggle={
        layout === "accordion" ? (open) => setOpen(item.key, open) : undefined
      }
    >
      {renderItem(
        item,
        (patch) =>
          setDraft((items) =>
            replaceAt(items, index, { ...items[index], ...patch }),
          ),
        index,
      )}
    </ItemFrame>
  );
  function addItem() {
    const item = newItem();
    setDraft((items) => [...items, item]);
    if (layout === "accordion") setOpen(item.key, true);
    if (layout === "cards") {
      setQuery("");
      setEditing(item.key);
    }
  }
  return (
    <SectionCard
      id={id}
      title={title}
      description={description}
      icon={icon}
      dirty={dirty}
      locked={locked}
      onDiscard={discard}
      footerNote={footerNote}
      onSubmit={async () => {
        const sent = draft;
        const result = await save(toWrite(sent));
        reset(fromDocument(result), sent);
      }}
    >
      {draft.length === 0 && <p className="profile-empty">{emptyText}</p>}
      {layout === "cards" ? (
        <>
          {draft.length >= CARD_SEARCH_FROM && (
            <div className="profile-card-search wide">
              <label className="sr-only" htmlFor={searchId}>
                Buscar em {title}
              </label>
              <input
                id={searchId}
                type="search"
                className="profile-card-search-input"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="Buscar por nome ou stack"
                maxLength={60}
                autoComplete="off"
              />
            </div>
          )}
          <ul className="profile-card-grid wide" aria-label={title}>
            {draft.map((item, index) =>
              visible(item) ? (
                <li key={item.key} className="profile-mini-card">
                  {card?.(item)}
                  <button
                    type="button"
                    className="profile-mini-card-edit"
                    onClick={() => setEditing(item.key)}
                    aria-label={`Editar ${subtitle(item) || `${itemLabel} ${index + 1}`}`}
                  >
                    Editar
                  </button>
                </li>
              ) : null,
            )}
          </ul>
          {needle !== "" && !draft.some(visible) && (
            <p className="profile-empty">Nada encontrado para “{query}”.</p>
          )}
          {draft.map((item, index) => (
            <ItemDialog
              key={item.key}
              open={editing === item.key}
              title={subtitle(item) || `${itemLabel} ${index + 1}`}
              onClose={() => setEditing(null)}
              onInvalid={() => setEditing(item.key)}
            >
              {frame(item, index)}
            </ItemDialog>
          ))}
        </>
      ) : (
        draft.map(frame)
      )}
      <div className="profile-add-row">
        <Button className="secondary-button" type="button" onClick={addItem}>
          <Plus size={14} />
          {addLabel}
        </Button>
      </div>
    </SectionCard>
  );
}

/**
 * Diálogo modal (nativo) de edição de um item. Fica sempre montado para a
 * validação do formulário alcançar os campos; um campo inválido o abre.
 */
function ItemDialog({
  open,
  title,
  onClose,
  onInvalid,
  children,
}: {
  open: boolean;
  title: string;
  onClose: () => void;
  onInvalid: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const headingId = useId();
  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) {
      if (typeof dialog.showModal === "function") dialog.showModal();
      else dialog.setAttribute("open", "");
    }
    if (!open && dialog.open) dialog.close();
  }, [open]);
  return (
    <dialog
      ref={ref}
      className="profile-item-dialog"
      aria-labelledby={headingId}
      onClose={onClose}
      onInvalidCapture={open ? undefined : onInvalid}
    >
      <div className="profile-item-dialog-body">
        <div className="profile-item-dialog-heading">
          <h3 id={headingId}>{title}</h3>
          <button
            type="button"
            className="icon-button"
            onClick={onClose}
            aria-label="Fechar"
            title="Fechar (as alterações ficam salvas)"
          >
            <X size={14} />
          </button>
        </div>
        {children}
        <div className="profile-item-dialog-footer">
          <Button className="secondary-button" type="button" onClick={onClose}>
            Concluir
          </Button>
        </div>
      </div>
    </dialog>
  );
}

/** Cargos-alvo: um quadro só, como Competências (antes "direcionamentos"). */
export function DirectionsSection({ document, save, locked }: SectionProps) {
  const { draft, setDraft, dirty, reset, discard } = useDraft(() =>
    targetRolesFromDirections(document.directions),
  );
  const inputId = useId();
  const [text, setText] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const suggestions = roleSuggestions(document, draft.roles);

  function add(value: string) {
    const result = addTargetRoles(draft.roles, value);
    if (result.tooLong) {
      setMessage("Cada cargo pode ter até 120 caracteres.");
      return;
    }
    if (result.roles.length > 60) {
      setMessage("Use até 60 cargos-alvo.");
      return;
    }
    setDraft((current) => ({ ...current, roles: result.roles }));
    setText("");
    setMessage(
      result.repeated.length > 0
        ? `Já está na lista: ${result.repeated.join(", ")}.`
        : null,
    );
  }

  return (
    <SectionCard
      id="profile-directions"
      title="Cargos-alvo"
      description="Os cargos que você procura. Orientam a busca de vagas e a compatibilidade."
      icon={<Compass size={16} />}
      dirty={dirty}
      locked={locked}
      onDiscard={() => {
        setMessage(null);
        discard();
      }}
      onSubmit={async () => {
        const sent = draft;
        const result = await save({
          kind: "section",
          section: {
            kind: "directions",
            items: targetRolesToDirections(sent),
          },
        });
        reset(targetRolesFromDirections(result.directions), sent);
      }}
    >
      <div className="skill-entry wide">
        <label className="sr-only" htmlFor={inputId}>
          Novo cargo-alvo
        </label>
        <input
          id={inputId}
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              add(text);
            }
          }}
          placeholder="Ex.: Desenvolvedor Full Stack, Frontend"
          maxLength={600}
          autoComplete="off"
          aria-describedby={`${inputId}-hint`}
        />
        <Button
          className="secondary-button"
          type="button"
          onClick={() => add(text)}
          disabled={text.trim() === ""}
        >
          <Plus size={14} />
          Adicionar
        </Button>
      </div>
      <p className="skill-hint wide" id={`${inputId}-hint`} aria-live="polite">
        {message ?? "Enter adiciona. Separe por vírgula para adicionar vários."}
      </p>
      {draft.roles.length === 0 ? (
        <p className="profile-empty">
          Nenhum cargo-alvo. Sem eles, a busca usa o título do seu perfil.
        </p>
      ) : (
        <ul className="skill-chips wide" aria-label="Cargos-alvo">
          {draft.roles.map((role) => (
            <li key={role} className="skill-chip">
              <span>{role}</span>
              <button
                type="button"
                aria-label={`Remover ${role}`}
                onClick={() =>
                  setDraft((current) => ({
                    ...current,
                    roles: current.roles.filter((item) => item !== role),
                  }))
                }
              >
                <X size={12} />
              </button>
            </li>
          ))}
        </ul>
      )}
      {suggestions.length > 0 && (
        <div className="role-suggestions wide">
          <span>Sugestões:</span>
          {suggestions.map((role) => (
            <button
              key={role}
              type="button"
              className="suggestion-chip"
              onClick={() => add(role)}
            >
              <Plus size={11} aria-hidden="true" />
              {role}
            </button>
          ))}
        </div>
      )}
    </SectionCard>
  );
}

export function ExperiencesSection(props: SectionProps) {
  return (
    <ListSection<ExperienceForm>
      {...props}
      id="profile-experiences"
      title="Experiência profissional"
      description="Somente trabalho remunerado/profissional; projetos ficam separados."
      icon={<BriefcaseBusiness size={16} />}
      itemLabel="Experiência"
      addLabel="Adicionar experiência"
      emptyText="Nenhuma experiência cadastrada."
      fromDocument={(document) => document.experiences.map(experienceToForm)}
      toWrite={(items) => ({
        kind: "section",
        section: { kind: "experiences", items: items.map(formToExperience) },
      })}
      newItem={newExperience}
      applyPatch={applyExperiencePatch}
      layout="accordion"
      subtitle={(item) => [item.role, item.company].filter(Boolean).join(" · ")}
      footerNote="Experiências usadas como evidência de competência não podem ser removidas antes de remover a evidência."
      renderItem={(item, update) => (
        <>
          <TextField
            label="Empresa"
            value={item.company}
            onChange={(company) => update({ company })}
            required
          />
          <TextField
            label="Cargo"
            value={item.role}
            onChange={(role) => update({ role })}
            required
          />
          <SelectField
            label="Contrato"
            value={item.employmentType}
            onChange={(employmentType) => update({ employmentType })}
            options={CONTRACT_OPTIONS}
            emptyLabel="Não informado"
          />
          <TextField
            label="Local"
            value={item.location}
            onChange={(location) => update({ location })}
          />
          <TextField
            label="Início"
            type="month"
            value={item.startDate}
            onChange={(startDate) => update({ startDate })}
            required
            placeholder="AAAA-MM"
          />
          <TextField
            label="Fim"
            type="month"
            value={item.isCurrent ? "" : item.endDate}
            onChange={(endDate) => update({ endDate })}
            disabled={item.isCurrent}
            required={!item.isCurrent}
            placeholder="AAAA-MM"
          />
          <label className="profile-check">
            <input
              type="checkbox"
              checked={item.isCurrent}
              onChange={(event) =>
                update({ isCurrent: event.target.checked, endDate: "" })
              }
            />
            Trabalho atual
          </label>
          <VisibilityField
            value={item.visibility}
            onChange={(visibility) => update({ visibility })}
          />
          <ExperienceDescriptionAndStacks item={item} update={update} />
        </>
      )}
    />
  );
}

function ProjectCardFace({ item }: { item: ProjectForm }) {
  const stacks = cardStacks(item.stacksText);
  const link = shortUrl(item.repoUrl || item.demoUrl);
  const kind = PROJECT_KIND_OPTIONS.find(
    (option) => option.value === item.kind,
  );
  return (
    <div className="profile-mini-card-face">
      <strong className="profile-mini-card-name">
        {item.name.trim() || "Projeto sem nome"}
      </strong>
      {kind && <small className="profile-mini-card-kind">{kind.label}</small>}
      {stacks.shown.length > 0 && (
        <ul className="mini-chips" aria-label="Stacks">
          {stacks.shown.map((stack) => (
            <li key={stack} className="mini-chip">
              {stack}
            </li>
          ))}
          {stacks.more > 0 && <li className="mini-chip">+{stacks.more}</li>}
        </ul>
      )}
      {link && (
        <span className="mini-card-link" title={item.repoUrl || item.demoUrl}>
          <Link2 size={11} aria-hidden="true" />
          {link}
        </span>
      )}
    </div>
  );
}

export function ProjectsSection(props: SectionProps) {
  return (
    <ListSection<ProjectForm>
      {...props}
      id="profile-projects"
      title="Projetos"
      description="Projetos pessoais, acadêmicos e open source. Demonstram habilidade, mas não contam como anos de experiência profissional."
      icon={<FolderGit2 size={16} />}
      itemLabel="Projeto"
      addLabel="Adicionar projeto"
      emptyText="Nenhum projeto cadastrado."
      fromDocument={(document) => document.projects.map(projectToForm)}
      toWrite={(items) => ({
        kind: "section",
        section: { kind: "projects", items: items.map(formToProject) },
      })}
      newItem={newProject}
      applyPatch={applyProjectPatch}
      subtitle={(item) => item.name}
      layout="cards"
      searchText={(item) => `${item.name} ${item.stacksText}`}
      card={(item) => <ProjectCardFace item={item} />}
      renderItem={(item, update) => (
        <>
          <TextField
            label="Nome"
            value={item.name}
            onChange={(name) => update({ name })}
            required
          />
          <SelectField
            label="Tipo"
            value={item.kind}
            onChange={(kind) => update({ kind })}
            options={PROJECT_KIND_OPTIONS}
          />
          <TextField
            label="Repositório"
            type="url"
            value={item.repoUrl}
            onChange={(repoUrl) => update({ repoUrl })}
            maxLength={300}
          />
          <TextField
            label="Demo"
            type="url"
            value={item.demoUrl}
            onChange={(demoUrl) => update({ demoUrl })}
            maxLength={300}
          />
          <TextField
            label="Início"
            type="month"
            value={item.startDate}
            onChange={(startDate) => update({ startDate })}
          />
          <TextField
            label="Fim"
            type="month"
            value={item.endDate}
            onChange={(endDate) => update({ endDate })}
          />
          <VisibilityField
            value={item.visibility}
            onChange={(visibility) => update({ visibility })}
          />
          <TextAreaField
            label="Descrição"
            value={item.description}
            onChange={(description) => update({ description })}
          />
          <TextAreaField
            label="Funcionalidades (uma por linha)"
            value={item.featuresText}
            onChange={(featuresText) => update({ featuresText })}
            maxLength={6200}
          />
          <TextField
            label="Stacks (vírgula)"
            value={item.stacksText}
            onChange={(stacksText) => update({ stacksText })}
            maxLength={2500}
            wide
          />
        </>
      )}
    />
  );
}

export function EducationSection(props: SectionProps) {
  return (
    <ListSection<EducationForm>
      {...props}
      id="profile-education"
      title="Formação e cursos"
      description="Graduação, técnico e cursos livres."
      icon={<BookOpen size={16} />}
      itemLabel="Formação"
      addLabel="Adicionar formação ou curso"
      emptyText="Nenhuma formação cadastrada."
      fromDocument={(document) => document.educations.map(educationToForm)}
      toWrite={(items) => ({
        kind: "section",
        section: {
          kind: "educations",
          items: items.map((item, index) => formToEducation(item, index)),
        },
      })}
      newItem={newEducation}
      applyPatch={applyEducationPatch}
      subtitle={(item) =>
        [item.course, item.institution, monthYearLabel(item.endDate)]
          .filter(Boolean)
          .join(" · ")
      }
      renderItem={(item, update) => (
        <>
          <SelectField
            label="Tipo"
            value={item.kind}
            onChange={(kind) => update({ kind })}
            options={EDUCATION_KIND_OPTIONS}
          />
          <SelectField
            label="Situação"
            value={item.status}
            onChange={(status) => update({ status })}
            options={EDUCATION_STATUS_OPTIONS}
          />
          <TextField
            label="Instituição"
            value={item.institution}
            onChange={(institution) => update({ institution })}
            required
          />
          <TextField
            label="Curso"
            value={item.course}
            onChange={(course) => update({ course })}
            required
          />
          <MonthYearField
            label="Início"
            value={item.startDate}
            onChange={(startDate) => update({ startDate })}
          />
          <MonthYearField
            label="Conclusão (ou previsão)"
            value={item.endDate}
            onChange={(endDate) => update({ endDate })}
          />
          <VisibilityField
            value={item.visibility}
            onChange={(visibility) => update({ visibility })}
          />
        </>
      )}
    />
  );
}

export function CertificationsSection(props: SectionProps) {
  return (
    <ListSection<CertificationForm>
      {...props}
      id="profile-certifications"
      title="Certificações"
      description="Certificações com emissor, datas e credencial."
      icon={<Award size={16} />}
      itemLabel="Certificação"
      addLabel="Adicionar certificação"
      emptyText="Nenhuma certificação cadastrada."
      fromDocument={(document) =>
        document.certifications.map(certificationToForm)
      }
      toWrite={(items) => ({
        kind: "section",
        section: {
          kind: "certifications",
          items: items.map(formToCertification),
        },
      })}
      newItem={newCertification}
      applyPatch={applyCertificationPatch}
      subtitle={(item) =>
        [item.title, monthYearLabel(item.issuedAt)].filter(Boolean).join(" · ")
      }
      renderItem={(item, update) => (
        <>
          <TextField
            label="Título"
            value={item.title}
            onChange={(title) => update({ title })}
            required
          />
          <TextField
            label="Emissor"
            value={item.issuer}
            onChange={(issuer) => update({ issuer })}
          />
          <MonthYearField
            label="Emissão"
            value={item.issuedAt}
            onChange={(issuedAt) => update({ issuedAt })}
          />
          <TextField
            label="URL da credencial"
            type="url"
            value={item.credentialUrl}
            onChange={(credentialUrl) => update({ credentialUrl })}
            maxLength={300}
          />
          <VisibilityField
            value={item.visibility}
            onChange={(visibility) => update({ visibility })}
          />
        </>
      )}
    />
  );
}

export function LanguagesSection(props: SectionProps) {
  return (
    <ListSection<LanguageForm>
      {...props}
      id="profile-languages"
      title="Idiomas"
      description="Idiomas e nível de proficiência."
      icon={<LanguagesIcon size={16} />}
      itemLabel="Idioma"
      addLabel="Adicionar idioma"
      emptyText="Nenhum idioma cadastrado."
      fromDocument={(document) => document.languages.map(languageToForm)}
      toWrite={(items) => ({
        kind: "section",
        section: { kind: "languages", items: items.map(formToLanguage) },
      })}
      newItem={newLanguage}
      applyPatch={applyLanguagePatch}
      subtitle={(item) => item.language}
      renderItem={(item, update) => (
        <>
          <TextField
            label="Idioma"
            value={item.language}
            onChange={(language) => update({ language })}
            maxLength={60}
            required
          />
          <SelectField
            label="Nível"
            value={item.level}
            onChange={(level) => update({ level })}
            options={LANGUAGE_LEVEL_OPTIONS}
          />
          <VisibilityField
            value={item.visibility}
            onChange={(visibility) => update({ visibility })}
          />
        </>
      )}
    />
  );
}

export function SkillsSection({ document, save, locked, patch }: SectionProps) {
  const { draft, setDraft, dirty, reset, discard } = useDraft(() =>
    document.skills.map(skillToForm),
  );
  useImportPatch(patch, (next) =>
    setDraft((items) => applySkillPatch(items, next)),
  );
  const inputId = useId();
  const [name, setName] = useState("");
  const [message, setMessage] = useState<string | null>(null);

  function add() {
    const names = name
      .split(/[,;]/)
      .map((value) => value.trim().replace(/\s+/g, " "))
      .filter((value) => value !== "");
    if (names.length === 0) return;
    const tooLong = names.find((value) => value.length > 60);
    if (tooLong) {
      setMessage("Cada competência pode ter até 60 caracteres.");
      return;
    }
    const known = new Set(draft.map((item) => foldKey(item.name)));
    const added: SkillForm[] = [];
    const repeated: string[] = [];
    for (const value of names) {
      const key = foldKey(value);
      if (known.has(key)) {
        repeated.push(value);
        continue;
      }
      known.add(key);
      added.push({ ...newSkill(), name: value });
    }
    if (added.length > 0) setDraft((items) => [...items, ...added]);
    setName("");
    setMessage(
      repeated.length > 0 ? `Já cadastrada: ${repeated.join(", ")}.` : null,
    );
  }

  return (
    <SectionCard
      id="profile-skills"
      title="Competências"
      description="Tecnologias e habilidades que você domina. Digite e pressione Enter."
      icon={<Sparkles size={16} />}
      dirty={dirty}
      locked={locked}
      onDiscard={() => {
        setMessage(null);
        discard();
      }}
      onSubmit={async () => {
        const sent = draft;
        const result = await save({
          kind: "section",
          section: {
            kind: "skills",
            items: sent.map((item, index) => formToSkill(item, index)),
          },
        });
        reset(result.skills.map(skillToForm), sent);
      }}
    >
      <div className="skill-entry wide">
        <label className="sr-only" htmlFor={inputId}>
          Nova competência
        </label>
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
          placeholder="Ex.: Next.js, TypeScript, PostgreSQL"
          maxLength={400}
          autoComplete="off"
          aria-describedby={`${inputId}-hint`}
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
      <p className="skill-hint wide" id={`${inputId}-hint`} aria-live="polite">
        {message ?? "Separe por vírgula para adicionar várias de uma vez."}
      </p>
      {draft.length === 0 ? (
        <p className="profile-empty">Nenhuma competência cadastrada.</p>
      ) : (
        <ul className="skill-chips wide" aria-label="Competências cadastradas">
          {draft.map((item, index) => (
            <li key={item.key} className="skill-chip">
              <span>{item.name}</span>
              <button
                type="button"
                aria-label={`Remover ${item.name}`}
                onClick={() => setDraft((items) => removeAt(items, index))}
              >
                <X size={12} />
              </button>
            </li>
          ))}
        </ul>
      )}
    </SectionCard>
  );
}
