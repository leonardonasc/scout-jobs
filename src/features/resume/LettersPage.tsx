import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useBlocker } from "@tanstack/react-router";
import {
  AlertCircle,
  ArrowLeft,
  Copy,
  FileDown,
  LoaderCircle,
  RefreshCw,
  Save,
  Sparkles,
  X,
} from "lucide-react";
import { useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage, getJob } from "@/lib/tauri";
import {
  cancelAiGeneration,
  exportLetterPdf,
  generateLetter,
  getResumeAiStatus,
  isCancelled,
  type LetterKind,
  listLetters,
  type SavedLetter,
  saveLetter,
} from "./api";
import { generatorLabel } from "./model";

const LEAVE_MESSAGE =
  "O texto tem alterações que ainda não foram salvas. Sair mesmo assim?";

type Working = {
  kind: LetterKind;
  question: string | null;
  language: "pt" | "en";
  generator: string;
  text: string;
  savedId: number | null;
  aiNotice: string | null;
};

/** Carta de apresentação e respostas a perguntas da candidatura. */
export function LettersPage({ jobId }: { jobId: string }) {
  const queryClient = useQueryClient();
  const kindId = useId();
  const questionId = useId();
  const modelId = useId();
  const languageId = useId();
  const textId = useId();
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
  const letters = useQuery({
    queryKey: ["letters", jobId],
    queryFn: () => listLetters(jobId),
    retry: 0,
  });

  const [kind, setKind] = useState<LetterKind>("letter");
  const [question, setQuestion] = useState("");
  const [model, setModel] = useState("");
  const [language, setLanguage] = useState<"auto" | "pt" | "en">("auto");
  const [working, setWorking] = useState<Working | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const dirty = working !== null && working.savedId === null;
  const dirtyRef = useRef(dirty);
  dirtyRef.current = dirty;
  useBlocker({
    shouldBlockFn: () => dirtyRef.current && !window.confirm(LEAVE_MESSAGE),
    enableBeforeUnload: () => dirtyRef.current,
  });

  const generate = useMutation({
    mutationFn: () =>
      generateLetter({
        jobId,
        kind,
        question: kind === "answer" ? question : null,
        language: language === "auto" ? null : language,
        model: model || null,
      }),
    onSuccess: (draft) => {
      setWorking({
        kind,
        question: kind === "answer" ? question.trim() : null,
        language: draft.language,
        generator: draft.generator,
        text: draft.text,
        savedId: null,
        aiNotice: draft.aiNotice,
      });
      setMessage(null);
    },
  });
  const save = useMutation({
    mutationFn: () => {
      if (!working) throw new Error("Nada para salvar.");
      return saveLetter({
        jobId,
        kind: working.kind,
        question: working.question,
        language: working.language,
        generator: working.generator,
        content: working.text,
      });
    },
    onSuccess: (saved) => {
      setWorking((current) =>
        current ? { ...current, savedId: saved.id } : current,
      );
      setMessage("Texto salvo.");
      void queryClient.invalidateQueries({ queryKey: ["letters", jobId] });
    },
  });
  const exportPdf = useMutation({
    mutationFn: (letterId: number) => exportLetterPdf(jobId, letterId),
    onSuccess: (name) => {
      if (name) setMessage(`PDF salvo: ${name}`);
    },
  });

  function open(saved: SavedLetter) {
    if (dirty && !window.confirm(LEAVE_MESSAGE)) return;
    setWorking({
      kind: saved.kind,
      question: saved.question,
      language: saved.language,
      generator: saved.generator,
      text: saved.content,
      savedId: saved.id,
      aiNotice: null,
    });
    setMessage(null);
  }

  async function copy() {
    if (!working) return;
    try {
      await navigator.clipboard.writeText(working.text);
      setMessage("Texto copiado.");
    } catch {
      setMessage("Não foi possível copiar; selecione o texto e use Ctrl+C.");
    }
  }

  const generateError = isCancelled(generate.error) ? null : generate.error;
  const failure = generateError ?? save.error ?? exportPdf.error;
  const title = job.data
    ? `${job.data.title}${job.data.company ? ` — ${job.data.company}` : ""}`
    : "Vaga";

  return (
    <div className="resume-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">CANDIDATURA</p>
          <h1>Carta e respostas</h1>
          <p className="page-lede">{title}</p>
        </div>
        <Link
          className="secondary-button"
          to="/resumes/$jobId"
          params={{ jobId }}
        >
          <ArrowLeft size={14} /> Voltar ao currículo
        </Link>
      </div>

      <fieldset className="resume-toolbar">
        <legend className="sr-only">O que escrever</legend>
        <div className="resume-field">
          <label className="resume-label" htmlFor={kindId}>
            Texto
          </label>
          <select
            id={kindId}
            value={kind}
            onChange={(event) => setKind(event.target.value as LetterKind)}
          >
            <option value="letter">Carta de apresentação</option>
            <option value="answer">Resposta a uma pergunta</option>
          </select>
        </div>
        <div className="resume-field">
          <label className="resume-label" htmlFor={modelId}>
            Gerar com
          </label>
          <select
            id={modelId}
            value={model}
            onChange={(event) => setModel(event.target.value)}
          >
            <option value="">Sem IA (sempre disponível)</option>
            {aiStatus.data?.models.map((name) => (
              <option key={name} value={name}>
                IA local: {name}
              </option>
            ))}
          </select>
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
        </div>
        <Button
          className="secondary-button resume-generate"
          type="button"
          disabled={
            generate.isPending || (kind === "answer" && !question.trim())
          }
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
          Gerar rascunho
        </Button>
      </fieldset>
      {kind === "answer" && (
        <div className="resume-field letters-question">
          <label className="resume-label" htmlFor={questionId}>
            Pergunta da candidatura
          </label>
          <textarea
            id={questionId}
            rows={2}
            value={question}
            placeholder="Ex.: Por que você quer trabalhar conosco?"
            onChange={(event) => setQuestion(event.target.value)}
          />
        </div>
      )}

      {failure && (
        <p className="inline-error" role="alert">
          <AlertCircle size={14} /> {getIpcErrorMessage(failure)}
        </p>
      )}
      {generate.isPending && model && (
        <div role="status" className="resume-note resume-running">
          <span>A IA local pode levar alguns minutos.</span>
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
          Geração cancelada.
        </p>
      )}

      <div className="resume-layout">
        <section className="resume-editor" aria-label="Texto">
          {!working ? (
            <p className="profile-empty">
              Escolha o tipo de texto e gere um rascunho. Ele usa só fatos do
              seu perfil; revise e ajuste antes de salvar ou enviar.
            </p>
          ) : (
            <>
              {working.aiNotice && (
                <p className="resume-note warning" role="note">
                  {working.aiNotice}
                </p>
              )}
              {working.question && (
                <p className="resume-identity">
                  <strong>Pergunta</strong>
                  {working.question}
                </p>
              )}
              <div className="resume-field">
                <label className="resume-label" htmlFor={textId}>
                  {working.kind === "letter" ? "Carta" : "Resposta"}
                </label>
                <textarea
                  id={textId}
                  rows={18}
                  value={working.text}
                  onChange={(event) =>
                    setWorking((current) =>
                      current
                        ? {
                            ...current,
                            text: event.target.value,
                            savedId: null,
                          }
                        : current,
                    )
                  }
                />
                <small className="resume-hint">
                  Origem: {generatorLabel(working.generator)}
                  {dirty ? " · não salvo" : ""}
                </small>
              </div>
              <div className="resume-actions">
                <Button
                  className="secondary-button primary"
                  type="button"
                  disabled={!dirty || save.isPending}
                  onClick={() => save.mutate()}
                >
                  <Save size={14} /> Salvar
                </Button>
                <Button
                  className="secondary-button"
                  type="button"
                  onClick={() => void copy()}
                >
                  <Copy size={14} /> Copiar
                </Button>
                <Button
                  className="secondary-button"
                  type="button"
                  disabled={!working.savedId || dirty || exportPdf.isPending}
                  title={dirty ? "Salve antes de exportar." : undefined}
                  onClick={() =>
                    working.savedId && exportPdf.mutate(working.savedId)
                  }
                >
                  <FileDown size={14} /> Exportar PDF
                </Button>
              </div>
              {message && (
                <p className="resume-saved" role="status">
                  {message}
                </p>
              )}
            </>
          )}
        </section>
        <aside className="resume-side" aria-label="Textos salvos">
          <section className="resume-versions" aria-label="Textos salvos">
            <h2>Textos salvos</h2>
            {letters.data?.length === 0 && (
              <p className="resume-hint">Nenhum texto salvo para esta vaga.</p>
            )}
            <ol>
              {letters.data?.map((saved) => (
                <li key={saved.id}>
                  <button
                    type="button"
                    className={
                      working?.savedId === saved.id
                        ? "resume-version current"
                        : "resume-version"
                    }
                    onClick={() => open(saved)}
                  >
                    <strong>
                      {saved.kind === "letter"
                        ? "Carta de apresentação"
                        : (saved.question ?? "Resposta")}
                    </strong>
                    <span className="resume-version-meta">
                      {new Intl.DateTimeFormat("pt-BR", {
                        dateStyle: "short",
                        timeStyle: "short",
                      }).format(saved.createdAt)}{" "}
                      · {generatorLabel(saved.generator)}
                    </span>
                  </button>
                </li>
              ))}
            </ol>
          </section>
        </aside>
      </div>
    </div>
  );
}
