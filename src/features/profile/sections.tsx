import {
  Award,
  BookOpen,
  BriefcaseBusiness,
  Compass,
  FolderGit2,
  Languages as LanguagesIcon,
  Plus,
  SlidersHorizontal,
  Sparkles,
  UserRound,
} from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import type {
  Experience,
  PersonalVisibility,
  ProfileBasics,
  ProfileDocument,
  ProfileWrite,
  Project,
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
  type ImportPatch,
} from "./importModel.ts";
import {
  type CertificationForm,
  CONTRACT_OPTIONS,
  certificationToForm,
  type DirectionForm,
  directionToForm,
  EDUCATION_KIND_OPTIONS,
  EDUCATION_STATUS_OPTIONS,
  type EducationForm,
  type ExperienceForm,
  educationToForm,
  experienceToForm,
  formToCertification,
  formToDirection,
  formToEducation,
  formToExperience,
  formToLanguage,
  formToPreferences,
  formToProject,
  formToSkill,
  LANGUAGE_LEVEL_OPTIONS,
  type LanguageForm,
  languageToForm,
  moveItem,
  newCertification,
  newDirection,
  newEducation,
  newEvidence,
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
  removeAt,
  replaceAt,
  SALARY_PERIOD_OPTIONS,
  SKILL_CATEGORY_OPTIONS,
  SKILL_LEVEL_OPTIONS,
  type SkillForm,
  sameDraft,
  skillToForm,
  toggleValue,
  WORKPLACE_OPTIONS,
} from "./model.ts";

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
    reset(next: T) {
      setBase(next);
      setDraft(next);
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
        const result = await save({
          kind: "basics",
          basics: formToBasics(draft),
        });
        reset(basicsToForm(result.basics));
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
        <TextField
          label="Outro site"
          type="url"
          value={draft.website}
          onChange={(website) => set({ website })}
          maxLength={300}
        />
        <VisibilityField
          label="Privacidade dos links"
          value={draft.visibility.links}
          onChange={(links) => setVisibility({ links })}
        />
        <TextAreaField
          label="Contexto livre"
          value={draft.freeContext}
          onChange={(freeContext) => set({ freeContext })}
          maxLength={20000}
          rows={5}
          hint="Informações extras que ajudam a explicar sua trajetória. Nunca é enviado para fora do computador."
        />
        <VisibilityField
          label="Privacidade do contexto livre"
          value={draft.visibility.freeContext}
          onChange={(freeContext) => setVisibility({ freeContext })}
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
        const result = await save({
          kind: "preferences",
          preferences: formToPreferences(draft),
        });
        reset(preferencesToForm(result.preferences));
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
};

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
}: ListSectionProps<F>) {
  const { draft, setDraft, dirty, reset, discard } = useDraft(() =>
    fromDocument(document),
  );
  useImportPatch(patch, (next) => {
    if (applyPatch) setDraft((items) => applyPatch(items, next));
  });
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
        const result = await save(toWrite(draft));
        reset(fromDocument(result));
      }}
    >
      {draft.length === 0 && <p className="profile-empty">{emptyText}</p>}
      {draft.map((item, index) => (
        <ItemFrame
          key={item.key}
          title={`${itemLabel} ${index + 1}`}
          subtitle={subtitle(item)}
          index={index}
          count={draft.length}
          onMove={(delta) => setDraft((items) => moveItem(items, index, delta))}
          onRemove={() => setDraft((items) => removeAt(items, index))}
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
      ))}
      <div className="profile-add-row">
        <Button
          className="secondary-button"
          type="button"
          onClick={() => setDraft((items) => [...items, newItem()])}
        >
          <Plus size={14} />
          {addLabel}
        </Button>
      </div>
    </SectionCard>
  );
}

export function DirectionsSection(props: SectionProps) {
  return (
    <ListSection<DirectionForm>
      {...props}
      id="profile-directions"
      title="Direcionamentos e cargos-alvo"
      description="Objetivos de carreira; cada direcionamento orienta o matching."
      icon={<Compass size={16} />}
      itemLabel="Direcionamento"
      addLabel="Adicionar direcionamento"
      emptyText="Nenhum direcionamento. Ex.: Full Stack, Frontend, Backend."
      fromDocument={(document) => document.directions.map(directionToForm)}
      toWrite={(items) => ({
        kind: "section",
        section: { kind: "directions", items: items.map(formToDirection) },
      })}
      newItem={newDirection}
      subtitle={(item) => item.name}
      renderItem={(item, update) => (
        <>
          <TextField
            label="Nome"
            value={item.name}
            onChange={(name) => update({ name })}
            required
          />
          <SelectField
            label="Prioridade"
            value={String(item.priority)}
            onChange={(value) => update({ priority: Number(value) })}
            options={[
              { value: "1", label: "1 · mais alta" },
              { value: "2", label: "2" },
              { value: "3", label: "3" },
              { value: "4", label: "4" },
              { value: "5", label: "5 · mais baixa" },
            ]}
          />
          <TextField
            label="Cargos-alvo (vírgula)"
            value={item.rolesText}
            onChange={(rolesText) => update({ rolesText })}
            maxLength={1900}
            required
            wide
            placeholder="Desenvolvedor Full Stack, Software Engineer"
          />
          <TextField
            label="Competências em foco (vírgula)"
            value={item.focusSkillsText}
            onChange={(focusSkillsText) => update({ focusSkillsText })}
            maxLength={3700}
            wide
          />
          <TextAreaField
            label="Objetivo"
            value={item.objective}
            onChange={(objective) => update({ objective })}
            rows={2}
          />
        </>
      )}
    />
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
          <TextAreaField
            label="Descrição"
            value={item.description}
            onChange={(description) => update({ description })}
          />
          <TextAreaField
            label="Conquistas (uma por linha)"
            value={item.achievementsText}
            onChange={(achievementsText) => update({ achievementsText })}
            maxLength={6200}
            rows={3}
          />
          <TextField
            label="Stacks usadas (vírgula)"
            value={item.stacksText}
            onChange={(stacksText) => update({ stacksText })}
            maxLength={2500}
            wide
            placeholder="React, TypeScript, Rust, PostgreSQL"
          />
        </>
      )}
    />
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
        [item.course, item.institution].filter(Boolean).join(" · ")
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
          <TextField
            label="Início"
            type="month"
            value={item.startDate}
            onChange={(startDate) => update({ startDate })}
          />
          <TextField
            label="Fim (ou previsão)"
            type="month"
            value={item.endDate}
            onChange={(endDate) => update({ endDate })}
          />
          <TextField
            label="Carga horária (h)"
            value={item.workloadHoursText}
            onChange={(workloadHoursText) => update({ workloadHoursText })}
            inputMode="numeric"
            maxLength={6}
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
      subtitle={(item) => item.title}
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
          <TextField
            label="Emissão"
            type="month"
            value={item.issuedAt}
            onChange={(issuedAt) => update({ issuedAt })}
          />
          <TextField
            label="Validade"
            type="month"
            value={item.expiresAt}
            onChange={(expiresAt) => update({ expiresAt })}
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

function evidenceOptions(experiences: Experience[], projects: Project[]) {
  return [
    ...experiences
      .filter((item) => item.id !== null)
      .map((item) => ({
        value: `experience:${item.id}`,
        label: `Experiência · ${item.role} — ${item.company}`,
      })),
    ...projects
      .filter((item) => item.id !== null)
      .map((item) => ({
        value: `project:${item.id}`,
        label: `Projeto · ${item.name}`,
      })),
  ];
}

export function SkillsSection(
  props: SectionProps & { latest: ProfileDocument },
) {
  const options = evidenceOptions(
    props.latest.experiences,
    props.latest.projects,
  );
  return (
    <ListSection<SkillForm>
      {...props}
      id="profile-skills"
      title="Competências"
      description="Nível, anos de experiência, contexto de uso e evidências."
      icon={<Sparkles size={16} />}
      itemLabel="Competência"
      addLabel="Adicionar competência"
      emptyText="Nenhuma competência cadastrada."
      fromDocument={(document) => document.skills.map(skillToForm)}
      toWrite={(items) => ({
        kind: "section",
        section: {
          kind: "skills",
          items: items.map((item, index) => formToSkill(item, index)),
        },
      })}
      newItem={newSkill}
      applyPatch={applySkillPatch}
      subtitle={(item) => item.name}
      footerNote="Evidências só podem apontar para experiências e projetos já salvos."
      renderItem={(item, update) => (
        <>
          <TextField
            label="Competência"
            value={item.name}
            onChange={(name) => update({ name })}
            maxLength={60}
            required
          />
          <SelectField
            label="Categoria"
            value={item.category}
            onChange={(category) => update({ category })}
            options={SKILL_CATEGORY_OPTIONS}
            emptyLabel="Não informada"
          />
          <SelectField
            label="Nível"
            value={item.level}
            onChange={(level) => update({ level })}
            options={SKILL_LEVEL_OPTIONS}
            emptyLabel="Não informado"
          />
          <TextField
            label="Anos de experiência"
            value={item.yearsText}
            onChange={(yearsText) => update({ yearsText })}
            inputMode="decimal"
            maxLength={4}
          />
          <TextField
            label="Contexto de uso"
            value={item.context}
            onChange={(context) => update({ context })}
            maxLength={300}
            wide
          />
          <VisibilityField
            value={item.visibility}
            onChange={(visibility) => update({ visibility })}
          />
          <fieldset className="profile-evidence wide">
            <legend>Evidências</legend>
            {item.evidence.length === 0 && (
              <small>Nenhuma evidência vinculada.</small>
            )}
            {item.evidence.map((evidence, evidenceIndex) => (
              <div className="profile-evidence-row" key={evidence.key}>
                <SelectField
                  label={`Vínculo ${evidenceIndex + 1}`}
                  value={evidence.link}
                  onChange={(link) =>
                    update({
                      evidence: replaceAt(item.evidence, evidenceIndex, {
                        ...evidence,
                        link,
                      }),
                    })
                  }
                  options={options}
                  emptyLabel="Somente descrição"
                />
                <TextField
                  label="Descrição"
                  value={evidence.description}
                  onChange={(description) =>
                    update({
                      evidence: replaceAt(item.evidence, evidenceIndex, {
                        ...evidence,
                        description,
                      }),
                    })
                  }
                  maxLength={300}
                  required={evidence.link === ""}
                />
                <Button
                  className="secondary-button"
                  type="button"
                  aria-label={`Remover evidência ${evidenceIndex + 1}`}
                  onClick={() =>
                    update({
                      evidence: removeAt(item.evidence, evidenceIndex),
                    })
                  }
                >
                  Remover
                </Button>
              </div>
            ))}
            <Button
              className="secondary-button"
              type="button"
              disabled={item.evidence.length >= 10}
              onClick={() =>
                update({ evidence: [...item.evidence, newEvidence()] })
              }
            >
              <Plus size={14} />
              Adicionar evidência
            </Button>
          </fieldset>
        </>
      )}
    />
  );
}
