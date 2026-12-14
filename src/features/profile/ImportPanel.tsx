import { Link } from "@tanstack/react-router";
import { CheckCircle2, FileUp, GitBranch, Import, X } from "lucide-react";
import { type FormEvent, useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage } from "@/lib/tauri";
import {
  fetchGithubImport,
  type ImportProposal,
  MAX_RESUME_BYTES,
  type ProfileDocument,
  parseResumeImport,
} from "./api.ts";
import {
  buildReview,
  countSelected,
  type ImportReview,
  type ReviewItem,
} from "./importModel.ts";

type ListGroup = Exclude<
  keyof ImportReview,
  "source" | "warnings" | "textPreview" | "basics"
>;

const GROUPS: { group: ListGroup; label: string }[] = [
  { group: "experiences", label: "Experiência profissional" },
  { group: "projects", label: "Projetos" },
  { group: "skills", label: "Competências" },
  { group: "educations", label: "Formação e cursos" },
  { group: "certifications", label: "Certificações" },
  { group: "languages", label: "Idiomas" },
];

const SOURCE_LABEL: Record<ImportProposal["source"], string> = {
  resume: "currículo",
  github: "GitHub",
};

type Status =
  | { kind: "idle" }
  | { kind: "busy"; message: string }
  | { kind: "error"; message: string }
  | { kind: "applied"; count: number };

export function ImportPanel({
  document,
  locked,
  onApply,
}: {
  document: ProfileDocument;
  locked: boolean;
  onApply: (review: ImportReview) => void;
}) {
  const [status, setStatus] = useState<Status>({ kind: "idle" });
  const [review, setReview] = useState<ImportReview | null>(null);
  const [login, setLogin] = useState("");
  const [dragOver, setDragOver] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);
  const loginId = useId();
  const busy = status.kind === "busy";

  async function load(message: string, task: () => Promise<ImportProposal>) {
    setStatus({ kind: "busy", message });
    setReview(null);
    try {
      const proposal = await task();
      setReview(buildReview(proposal, document));
      setStatus({ kind: "idle" });
    } catch (error) {
      setStatus({ kind: "error", message: getIpcErrorMessage(error) });
    }
  }

  function chooseFile(file: File | undefined) {
    if (fileInput.current) fileInput.current.value = "";
    if (!file) return;
    void load("Lendo currículo localmente…", () => parseResumeImport(file));
  }

  function searchGithub(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const value = login.trim();
    if (!value) return;
    void load("Consultando a API pública do GitHub…", () =>
      fetchGithubImport(value),
    );
  }

  function apply() {
    if (!review) return;
    const count = countSelected(review);
    onApply(review);
    setReview(null);
    setStatus({ kind: "applied", count });
  }

  function toggleBasics(index: number) {
    setReview((current) =>
      current
        ? {
            ...current,
            basics: current.basics.map((item, position) =>
              position === index ? { ...item, selected: !item.selected } : item,
            ),
          }
        : current,
    );
  }

  function toggleItem(group: ListGroup, key: string) {
    setReview((current) => {
      if (!current) return current;
      const items = current[group] as ReviewItem<unknown>[];
      return {
        ...current,
        [group]: items.map((item) =>
          item.key === key && !item.locked
            ? { ...item, selected: !item.selected }
            : item,
        ),
      };
    });
  }

  const selected = review ? countSelected(review) : 0;
  const total = review
    ? review.basics.length +
      GROUPS.reduce((sum, { group }) => sum + review[group].length, 0)
    : 0;

  return (
    <section
      className="diagnostic-card profile-section profile-import"
      id="profile-import"
      aria-labelledby="profile-import-heading"
    >
      <div className="card-heading">
        <div className="heading-icon">
          <Import size={16} />
        </div>
        <div>
          <h2 id="profile-import-heading">Importar dados</h2>
          <p>
            Currículo PDF/DOCX (lido neste computador, sem IA) ou perfil público
            do GitHub. Nada é gravado até você revisar e salvar cada seção.
          </p>
        </div>
      </div>
      <div className="profile-form">
        <div className="profile-import-sources">
          <fieldset
            className="profile-import-source profile-import-drop"
            data-over={dragOver || undefined}
            onDragOver={(event) => {
              if (busy || locked) return;
              event.preventDefault();
              setDragOver(true);
            }}
            onDragLeave={() => setDragOver(false)}
            onDrop={(event) => {
              event.preventDefault();
              setDragOver(false);
              if (!busy && !locked) chooseFile(event.dataTransfer.files[0]);
            }}
          >
            <legend className="sr-only">Currículo em PDF ou DOCX</legend>
            <input
              ref={fileInput}
              className="sr-only"
              type="file"
              accept=".pdf,.docx,application/pdf,application/vnd.openxmlformats-officedocument.wordprocessingml.document"
              tabIndex={-1}
              aria-hidden="true"
              onChange={(event) => chooseFile(event.target.files?.[0])}
            />
            <Button
              className="secondary-button"
              type="button"
              disabled={busy || locked}
              onClick={() => fileInput.current?.click()}
            >
              <FileUp size={14} />
              Escolher currículo
            </Button>
            <small>
              ou arraste o arquivo para cá · PDF com texto ou DOCX, até{" "}
              {Math.round(MAX_RESUME_BYTES / 1024 / 1024)} MB
            </small>
          </fieldset>
          <form className="profile-import-source" onSubmit={searchGithub}>
            <label className="profile-field" htmlFor={loginId}>
              Usuário ou URL do GitHub
              <input
                id={loginId}
                value={login}
                onChange={(event) => setLogin(event.target.value)}
                maxLength={120}
                placeholder="usuario ou https://github.com/usuario"
                autoComplete="off"
                spellCheck={false}
              />
            </label>
            <Button
              className="secondary-button"
              type="submit"
              disabled={busy || locked || login.trim() === ""}
            >
              <GitBranch size={14} />
              Buscar no GitHub
            </Button>
          </form>
        </div>
        <small className="profile-import-hint">
          O GitHub é consultado sem token (limite público de requisições).
          Repositórios entram como projetos pessoais, nunca como experiência
          profissional.
        </small>

        {status.kind === "busy" && (
          <p className="query-state" role="status">
            {status.message}
          </p>
        )}
        {status.kind === "error" && (
          <p className="inline-error" role="alert">
            {status.message}
          </p>
        )}
        {status.kind === "applied" && (
          <p className="profile-saved" role="status">
            <CheckCircle2 size={13} />
            {status.count === 1
              ? "1 item aplicado aos rascunhos."
              : `${status.count} itens aplicados aos rascunhos.`}{" "}
            Confira as seções marcadas como “Não salvo” e clique em “Salvar
            tudo” na barra inferior para gravar. Depois,{" "}
            <Link to="/sources/find">encontre vagas para o seu perfil</Link>.
          </p>
        )}

        {review && (
          <div className="profile-import-review">
            <h3>Prévia do {SOURCE_LABEL[review.source]}</h3>
            {review.warnings.length > 0 && (
              <ul className="profile-import-warnings">
                {review.warnings.map((warning) => (
                  <li key={warning}>{warning}</li>
                ))}
              </ul>
            )}
            {total === 0 && (
              <p className="profile-empty">
                Nada novo encontrado: tudo o que foi extraído já está no perfil.
              </p>
            )}

            {review.basics.length > 0 && (
              <fieldset className="profile-checkboxes">
                <legend>Dados pessoais</legend>
                {review.basics.map((item, index) => (
                  <label className="profile-import-item" key={item.field}>
                    <input
                      type="checkbox"
                      checked={item.selected}
                      onChange={() => toggleBasics(index)}
                    />
                    <span>
                      <strong>{item.label}:</strong> {item.importedLabel}
                      {item.conflict && (
                        <small className="profile-import-conflict">
                          Substitui o valor atual “{item.currentLabel}”. Marque
                          só se quiser trocar.
                        </small>
                      )}
                    </span>
                  </label>
                ))}
              </fieldset>
            )}

            {GROUPS.map(({ group, label }) => {
              const items = review[group] as ReviewItem<unknown>[];
              if (items.length === 0) return null;
              return (
                <fieldset className="profile-checkboxes" key={group}>
                  <legend>{label}</legend>
                  {items.map((item) => (
                    <label
                      className="profile-import-item"
                      key={item.key}
                      data-locked={item.locked || undefined}
                    >
                      <input
                        type="checkbox"
                        checked={item.selected && !item.locked}
                        disabled={item.locked}
                        onChange={() => toggleItem(group, item.key)}
                      />
                      <span>
                        <strong>{item.title}</strong>
                        {item.detail && <> · {item.detail}</>}
                        {item.locked && <small>Já está no perfil.</small>}
                        {item.existingId !== null && (
                          <small>
                            Já existe no perfil: só completa campos vazios e
                            acrescenta itens de lista.
                          </small>
                        )}
                      </span>
                    </label>
                  ))}
                </fieldset>
              );
            })}

            {review.textPreview && (
              <details className="profile-import-preview">
                <summary>Texto extraído (início)</summary>
                <pre>{review.textPreview}</pre>
              </details>
            )}

            <div className="profile-section-footer">
              <small>
                Os itens marcados entram nos rascunhos das seções. Nada é salvo
                automaticamente.
              </small>
              <div className="profile-status" />
              <Button
                className="secondary-button"
                type="button"
                onClick={() => {
                  setReview(null);
                  setStatus({ kind: "idle" });
                }}
              >
                <X size={14} />
                Descartar prévia
              </Button>
              <Button
                className="secondary-button primary"
                type="button"
                disabled={selected === 0 || locked}
                onClick={apply}
              >
                Aplicar {selected} {selected === 1 ? "item" : "itens"}
              </Button>
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
