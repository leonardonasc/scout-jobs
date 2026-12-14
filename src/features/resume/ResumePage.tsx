import {
  keepPreviousData,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { Link, useBlocker } from "@tanstack/react-router";
import {
  AlertCircle,
  ArrowLeft,
  FileDown,
  LoaderCircle,
  Mail,
  RefreshCw,
  Save,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage, getJob } from "@/lib/tauri";
import { AtsPanel } from "./AtsPanel";
import {
  analyzeResume,
  cancelAiGeneration,
  exportResumeDocx,
  exportResumePdf,
  generateResume,
  getResumeAiStatus,
  getResumeVersion,
  isCancelled,
  listResumeVersions,
  previewResume,
  type ResumeDocument,
  type ResumeDraft,
  saveResumeVersion,
} from "./api";
import {
  FONT_SIZES,
  fromLines,
  fromList,
  generatorLabel,
  svgSource,
  toLines,
} from "./model";

const LEAVE_MESSAGE =
  "Há alterações no currículo que ainda não viraram uma versão salva. Sair mesmo assim?";

type Working = {
  document: ResumeDocument;
  generator: string;
  /** Versão salva que este documento representa, se não foi editado depois. */
  savedVersionId: number | null;
  missing: string[];
  trimmed: string[];
  aiNotice: string | null;
  languageNotice: string | null;
};

function fromDraft(draft: ResumeDraft): Working {
  return {
    document: draft.document,
    generator: draft.generator,
    savedVersionId: null,
    missing: draft.missingRequirements,
    trimmed: draft.trimmed,
    aiNotice: draft.aiNotice,
    languageNotice: draft.languageNotice,
  };
}

function TextArea({
  label,
  value,
  onChange,
  rows = 3,
  hint,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  rows?: number;
  hint?: string;
}) {
  const id = useId();
  return (
    <div className="resume-field">
      <label className="resume-label" htmlFor={id}>
        {label}
      </label>
      <textarea
        id={id}
        rows={rows}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
      {hint && <small className="resume-hint">{hint}</small>}
    </div>
  );
}

/** Campo de lista editado como texto; só converte ao sair do campo. */
function ListArea({
  label,
  items,
  onChange,
  parse,
  join,
  rows = 3,
  hint,
}: {
  label: string;
  items: string[];
  onChange: (items: string[]) => void;
  parse: (text: string) => string[];
  join: (items: string[]) => string;
  rows?: number;
  hint?: string;
}) {
  const [text, setText] = useState(() => join(items));
  const joined = join(items);
  const last = useRef(joined);
  // Documento trocado por fora (nova geração ou versão aberta).
  if (last.current !== joined && join(parse(text)) !== joined) {
    last.current = joined;
    setText(joined);
  }
  return (
    <TextArea
      label={label}
      rows={rows}
      hint={hint}
      value={text}
      onChange={(value) => {
        setText(value);
        const parsed = parse(value);
        last.current = join(parsed);
        onChange(parsed);
      }}
    />
  );
}

const joinComma = (items: string[]) => items.join(", ");

export function ResumePage({ jobId }: { jobId: string }) {
  const queryClient = useQueryClient();
  const languageId = useId();
  const modelId = useId();
  const fontId = useId();
  const job = useQuery({
    queryKey: ["job-detail", jobId],
    queryFn: () => getJob(jobId),
    retry: 0,
  });
  const aiStatus = useQuery({
    queryKey: ["resume-ai-status"],
    queryFn: getResumeAiStatus,
    retry: 0,
    staleTime: 30_000,
  });
  const versions = useQuery({
    queryKey: ["resume-versions", jobId],
    queryFn: () => listResumeVersions(jobId),
    retry: 0,
  });

  const [language, setLanguage] = useState<"auto" | "pt" | "en">("auto");
  const [model, setModel] = useState("");
  const [working, setWorking] = useState<Working | null>(null);
  const [pages, setPages] = useState<string[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  // JSON do documento cuja prévia está na tela (do backend ou já pedida).
  const shownJson = useRef("");
  const dirty = working !== null && working.savedVersionId === null;
  const dirtyRef = useRef(dirty);
  dirtyRef.current = dirty;

  useBlocker({
    shouldBlockFn: () => dirtyRef.current && !window.confirm(LEAVE_MESSAGE),
    enableBeforeUnload: () => dirtyRef.current,
  });

  const generate = useMutation({
    mutationFn: () =>
      generateResume(
        jobId,
        language === "auto" ? null : language,
        model || null,
      ),
    onSuccess: (draft) => {
      shownJson.current = JSON.stringify(draft.document);
      setWorking(fromDraft(draft));
      setPages(draft.pages);
      setMessage(null);
    },
  });

  const openVersion = useMutation({
    mutationFn: (versionId: number) => getResumeVersion(jobId, versionId),
    onSuccess: (saved, versionId) => {
      shownJson.current = JSON.stringify(saved.document);
      const version = versions.data?.find((item) => item.id === versionId);
      setWorking({
        document: saved.document,
        generator: version?.generator ?? "ats-classic",
        savedVersionId: versionId,
        missing: [],
        trimmed: [],
        aiNotice: null,
        languageNotice: null,
      });
      setPages(saved.pages);
      setMessage(null);
    },
  });

  // Primeira visita: abre a versão mais recente ou gera um rascunho sem IA.
  const started = useRef(false);
  useEffect(() => {
    if (started.current || !versions.isSuccess) return;
    started.current = true;
    const latest = versions.data[0];
    if (latest) openVersion.mutate(latest.id);
    else generate.mutate();
  }, [versions.isSuccess, versions.data, openVersion, generate]);

  // Prévia acompanha a edição, com uma pequena espera.
  const preview = useMutation({ mutationFn: previewResume });
  const previewMutate = preview.mutate;
  const documentJson = working ? JSON.stringify(working.document) : "";
  useEffect(() => {
    if (!documentJson || documentJson === shownJson.current) return;
    const timer = window.setTimeout(() => {
      shownJson.current = documentJson;
      previewMutate(JSON.parse(documentJson) as ResumeDocument, {
        onSuccess: (result) => setPages(result.pages),
      });
    }, 600);
    return () => window.clearTimeout(timer);
  }, [documentJson, previewMutate]);

  // Métrica ATS do documento em edição (também com uma pequena espera).
  const [atsJson, setAtsJson] = useState("");
  useEffect(() => {
    if (!documentJson) return;
    const timer = window.setTimeout(() => setAtsJson(documentJson), 700);
    return () => window.clearTimeout(timer);
  }, [documentJson]);
  const ats = useQuery({
    queryKey: ["resume-ats", jobId, atsJson],
    queryFn: () => analyzeResume(jobId, JSON.parse(atsJson) as ResumeDocument),
    enabled: atsJson !== "",
    placeholderData: keepPreviousData,
    retry: 0,
  });

  const save = useMutation({
    mutationFn: () => {
      if (!working) throw new Error("Nada para salvar.");
      return saveResumeVersion(jobId, working.document, working.generator);
    },
    onSuccess: (version) => {
      setWorking((current) =>
        current ? { ...current, savedVersionId: version.id } : current,
      );
      setMessage(`Versão ${version.versionNo} salva.`);
      void queryClient.invalidateQueries({
        queryKey: ["resume-versions", jobId],
      });
      void queryClient.invalidateQueries({ queryKey: ["resumes"] });
    },
  });

  const exportPdf = useMutation({
    mutationFn: ({
      versionId,
      format,
    }: {
      versionId: number;
      format: "pdf" | "docx";
    }) =>
      format === "pdf"
        ? exportResumePdf(jobId, versionId)
        : exportResumeDocx(jobId, versionId),
    onSuccess: (name) => {
      if (name) setMessage(`Arquivo salvo: ${name}`);
      void queryClient.invalidateQueries({
        queryKey: ["resume-versions", jobId],
      });
    },
  });

  function edit(change: (document: ResumeDocument) => ResumeDocument) {
    setWorking((current) =>
      current
        ? {
            ...current,
            document: change(current.document),
            savedVersionId: null,
          }
        : current,
    );
    setMessage(null);
  }

  const pageCount = pages.length;
  const tooLong = pageCount > 1;
  const busy = generate.isPending || openVersion.isPending;
  const generateError = isCancelled(generate.error) ? null : generate.error;
  const failure =
    generateError ?? openVersion.error ?? save.error ?? exportPdf.error;
  const doc = working?.document;
  const title = job.data
    ? `${job.data.title}${job.data.company ? ` — ${job.data.company}` : ""}`
    : "Vaga";

  return (
    <div className="resume-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">CURRÍCULO POR VAGA</p>
          <h1>Otimizar currículo</h1>
          <p className="page-lede">{title}</p>
        </div>
        <div className="resume-actions">
          <Link
            className="secondary-button"
            to="/resumes/$jobId/letters"
            params={{ jobId }}
          >
            <Mail size={14} /> Carta e respostas
          </Link>
          <Link className="secondary-button" to="/jobs">
            <ArrowLeft size={14} /> Voltar às vagas
          </Link>
        </div>
      </div>

      <fieldset className="resume-toolbar">
        <legend className="sr-only">Como gerar</legend>
        <div className="resume-field">
          <label className="resume-label" htmlFor={modelId}>
            Gerar com
          </label>
          <select
            id={modelId}
            value={model}
            onChange={(event) => setModel(event.target.value)}
          >
            <option value="">Modelo sem IA (sempre disponível)</option>
            {aiStatus.data?.models.map((name) => (
              <option key={name} value={name}>
                IA local: {name}
              </option>
            ))}
          </select>
          <small className="resume-hint">
            {aiStatus.isPending
              ? "Procurando Ollama neste computador…"
              : aiStatus.data?.available
                ? aiStatus.data.models.length
                  ? "Ollama local encontrado. Itens privados ou “sem IA” não são enviados."
                  : "Ollama encontrado, mas sem modelos instalados."
                : "Ollama não encontrado: use o modelo sem IA."}
          </small>
        </div>
        <div className="resume-field">
          <label className="resume-label" htmlFor={languageId}>
            Idioma
          </label>
          <select
            id={languageId}
            value={language}
            onChange={(event) =>
              setLanguage(event.target.value as "auto" | "pt" | "en")
            }
          >
            <option value="auto">Igual ao da vaga</option>
            <option value="pt">Português</option>
            <option value="en">Inglês</option>
          </select>
          <small>
            Um idioma só para tudo. Sem a IA local, o currículo sai no idioma em
            que seu perfil foi escrito.
          </small>
        </div>
        <Button
          className="secondary-button resume-generate"
          type="button"
          disabled={busy}
          onClick={() => {
            if (dirty && !window.confirm(LEAVE_MESSAGE)) return;
            generate.mutate();
          }}
        >
          {generate.isPending ? (
            <LoaderCircle className="spin" size={14} />
          ) : model ? (
            <Sparkles size={14} />
          ) : (
            <RefreshCw size={14} />
          )}
          {working ? "Gerar novo rascunho" : "Gerar rascunho"}
        </Button>
      </fieldset>

      {failure && (
        <p className="inline-error" role="alert">
          <AlertCircle size={14} /> {getIpcErrorMessage(failure)}
        </p>
      )}
      {generate.isPending && model && (
        <div role="status" className="resume-note resume-running">
          <span>
            A IA local pode levar alguns minutos, dependendo do computador.
          </span>
          <Button
            className="secondary-button"
            type="button"
            onClick={() => void cancelAiGeneration()}
          >
            <X size={14} /> Cancelar
          </Button>
        </div>
      )}
      {isCancelled(generate.error) && (
        <p role="status" className="resume-note">
          Geração cancelada. O rascunho anterior continua na tela.
        </p>
      )}

      <div className="resume-layout">
        <section className="resume-editor" aria-label="Conteúdo do currículo">
          {!doc ? (
            <p role="status" className="profile-empty">
              {busy ? "Montando o currículo…" : "Nenhum rascunho ainda."}
            </p>
          ) : (
            <>
              {working.aiNotice && (
                <p className="resume-note warning" role="note">
                  {working.aiNotice}
                </p>
              )}
              {working.languageNotice && (
                <p className="resume-note warning" role="note">
                  {working.languageNotice}
                </p>
              )}
              {working.missing.length > 0 && (
                <p className="resume-note" role="note">
                  A vaga pede, mas seu perfil não comprova (não foi incluído):{" "}
                  <strong>{working.missing.join(", ")}</strong>.
                </p>
              )}
              {working.trimmed.length > 0 && (
                <p className="resume-note" role="note">
                  Para caber em uma página, cortei: {working.trimmed.join("; ")}
                  .
                </p>
              )}
              <p className="resume-identity">
                <strong>{doc.name}</strong>
                {doc.contact.length > 0 && ` · ${doc.contact.join(" · ")}`}
                <small className="resume-hint">
                  Nome, contato, empresas e datas vêm do seu perfil.
                </small>
              </p>
              <TextArea
                label="Título profissional"
                rows={1}
                value={doc.title}
                onChange={(value) => edit((d) => ({ ...d, title: value }))}
              />
              <TextArea
                label="Resumo"
                rows={4}
                value={doc.summary}
                onChange={(value) => edit((d) => ({ ...d, summary: value }))}
              />
              <ListArea
                label="Competências"
                hint="Separadas por vírgula, na ordem em que aparecem."
                items={doc.skills}
                parse={fromList}
                join={joinComma}
                onChange={(skills) => edit((d) => ({ ...d, skills }))}
              />
              {doc.experiences.map((item, index) => (
                <div
                  className="resume-item"
                  key={`${item.experienceId ?? "x"}-${item.company}-${item.period}`}
                >
                  <div className="resume-item-head">
                    <span>
                      <strong>{item.role}</strong> — {item.company}
                      <small className="resume-period">{item.period}</small>
                    </span>
                    <Button
                      className="icon-button"
                      type="button"
                      aria-label={`Tirar ${item.company} desta versão`}
                      onClick={() =>
                        edit((d) => ({
                          ...d,
                          experiences: d.experiences.filter(
                            (_, i) => i !== index,
                          ),
                        }))
                      }
                    >
                      <Trash2 size={14} />
                    </Button>
                  </div>
                  <ListArea
                    label="Destaques (um por linha)"
                    rows={4}
                    items={item.highlights}
                    parse={fromLines}
                    join={toLines}
                    onChange={(highlights) =>
                      edit((d) => ({
                        ...d,
                        experiences: d.experiences.map((e, i) =>
                          i === index ? { ...e, highlights } : e,
                        ),
                      }))
                    }
                  />
                </div>
              ))}
              {doc.projects.map((item, index) => (
                <div
                  className="resume-item"
                  key={`${item.projectId ?? "x"}-${item.name}`}
                >
                  <div className="resume-item-head">
                    <span>
                      <strong>Projeto: {item.name}</strong>
                    </span>
                    <Button
                      className="icon-button"
                      type="button"
                      aria-label={`Tirar o projeto ${item.name} desta versão`}
                      onClick={() =>
                        edit((d) => ({
                          ...d,
                          projects: d.projects.filter((_, i) => i !== index),
                        }))
                      }
                    >
                      <Trash2 size={14} />
                    </Button>
                  </div>
                  <TextArea
                    label="Descrição"
                    rows={2}
                    value={item.description}
                    onChange={(description) =>
                      edit((d) => ({
                        ...d,
                        projects: d.projects.map((p, i) =>
                          i === index ? { ...p, description } : p,
                        ),
                      }))
                    }
                  />
                </div>
              ))}
              <ListArea
                label="Formação (uma por linha)"
                items={doc.educations}
                parse={fromLines}
                join={toLines}
                onChange={(educations) => edit((d) => ({ ...d, educations }))}
              />
              <ListArea
                label="Certificações (uma por linha)"
                items={doc.certifications}
                parse={fromLines}
                join={toLines}
                onChange={(certifications) =>
                  edit((d) => ({ ...d, certifications }))
                }
              />
              <ListArea
                label="Idiomas (um por linha)"
                rows={2}
                items={doc.languages}
                parse={fromLines}
                join={toLines}
                onChange={(languages) => edit((d) => ({ ...d, languages }))}
              />
              <div className="resume-field">
                <label className="resume-label" htmlFor={fontId}>
                  Tamanho da fonte
                </label>
                <select
                  id={fontId}
                  value={doc.fontSize}
                  onChange={(event) =>
                    edit((d) => ({
                      ...d,
                      fontSize: Number(event.target.value),
                    }))
                  }
                >
                  {FONT_SIZES.map((size) => (
                    <option key={size} value={size}>
                      {String(size).replace(".", ",")} pt
                    </option>
                  ))}
                </select>
              </div>
            </>
          )}
        </section>

        <aside className="resume-side" aria-label="Pré-visualização e versões">
          <div className="resume-actions">
            <span
              className={tooLong ? "resume-pages too-long" : "resume-pages"}
              role="status"
            >
              {preview.isPending && <LoaderCircle className="spin" size={12} />}
              {pageCount === 0
                ? "Sem prévia"
                : tooLong
                  ? `${pageCount} páginas: corte algo até caber em uma`
                  : "1 página"}
            </span>
            <Button
              className="secondary-button primary"
              type="button"
              disabled={!working || !dirty || tooLong || save.isPending}
              onClick={() => save.mutate()}
            >
              <Save size={14} /> Salvar versão
            </Button>
            <Button
              className="secondary-button"
              type="button"
              disabled={
                !working?.savedVersionId || dirty || exportPdf.isPending
              }
              title={dirty ? "Salve a versão antes de exportar." : undefined}
              onClick={() =>
                working?.savedVersionId &&
                exportPdf.mutate({
                  versionId: working.savedVersionId,
                  format: "pdf",
                })
              }
            >
              <FileDown size={14} /> Exportar PDF
            </Button>
            <Button
              className="secondary-button"
              type="button"
              disabled={
                !working?.savedVersionId || dirty || exportPdf.isPending
              }
              title="No Word ou LibreOffice a fonte pode mudar e passar de uma página; o PDF é a versão fiel."
              onClick={() =>
                working?.savedVersionId &&
                exportPdf.mutate({
                  versionId: working.savedVersionId,
                  format: "docx",
                })
              }
            >
              <FileDown size={14} /> DOCX
            </Button>
          </div>
          {message && (
            <p className="resume-saved" role="status">
              {message}
            </p>
          )}
          {working && (
            <p className="resume-origin">
              Origem: {generatorLabel(working.generator)}
              {dirty ? " · não salvo (revise antes de salvar)" : ""}
            </p>
          )}
          {ats.data && working && <AtsPanel report={ats.data} />}
          <div className="resume-preview">
            {pages.map((page, index) => (
              <img
                // biome-ignore lint/suspicious/noArrayIndexKey: páginas não têm id
                key={index}
                src={svgSource(page)}
                alt={`Página ${index + 1} do currículo`}
              />
            ))}
          </div>
          {versions.data && versions.data.length > 0 && (
            <section className="resume-versions" aria-label="Versões salvas">
              <h2>Versões salvas</h2>
              <ol>
                {versions.data.map((version) => (
                  <li key={version.id}>
                    <button
                      type="button"
                      className={
                        working?.savedVersionId === version.id
                          ? "resume-version current"
                          : "resume-version"
                      }
                      onClick={() => {
                        if (dirty && !window.confirm(LEAVE_MESSAGE)) return;
                        openVersion.mutate(version.id);
                      }}
                    >
                      <strong>Versão {version.versionNo}</strong>
                      <span className="resume-version-meta">
                        {new Intl.DateTimeFormat("pt-BR", {
                          dateStyle: "short",
                          timeStyle: "short",
                        }).format(version.createdAt)}{" "}
                        · {generatorLabel(version.generator)}
                        {version.exports > 0 &&
                          ` · exportada ${version.exports}×`}
                      </span>
                    </button>
                  </li>
                ))}
              </ol>
            </section>
          )}
        </aside>
      </div>
    </div>
  );
}
