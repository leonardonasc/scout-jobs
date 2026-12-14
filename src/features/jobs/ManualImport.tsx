import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import {
  AlertCircle,
  Download,
  Eye,
  LoaderCircle,
  Save,
  X,
} from "lucide-react";
import { useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage } from "@/lib/tauri";
import {
  EMPTY_MANUAL_JOB,
  type ManualJob,
  type ManualPreview,
  mergeReading,
  orNull,
  previewManualJob,
  readManualJobUrl,
  saveManualJob,
} from "./manualImportApi";
import { SENIORITY_OPTIONS } from "./seniorities";

function Field({
  label,
  children,
}: {
  label: string;
  children: (id: string) => React.ReactNode;
}) {
  const id = useId();
  return (
    <div className="resume-field">
      <label className="resume-label" htmlFor={id}>
        {label}
      </label>
      {children(id)}
    </div>
  );
}

/** Importar vaga colando o texto ou lendo a página indicada, com revisão. */
export function ManualImport({ onClose }: { onClose: () => void }) {
  const queryClient = useQueryClient();
  const [job, setJob] = useState<ManualJob>(EMPTY_MANUAL_JOB);
  const [url, setUrl] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const [preview, setPreview] = useState<ManualPreview | null>(null);
  const [saved, setSaved] = useState<string | null>(null);

  const change = (patch: Partial<ManualJob>) => {
    setJob((current) => ({ ...current, ...patch }));
    setPreview(null);
  };

  const read = useMutation({
    mutationFn: () => readManualJobUrl(url),
    onSuccess: (reading) => {
      setJob((current) => mergeReading(current, reading.job));
      setPreview(null);
      setNotice(
        reading.found
          ? "Li a vaga da página. Confira os campos antes de salvar."
          : reading.notice,
      );
    },
  });
  const check = useMutation({
    mutationFn: () => previewManualJob(job),
    onSuccess: (result) => {
      setJob(result.job);
      setPreview(result);
    },
  });
  const save = useMutation({
    mutationFn: () => saveManualJob(job),
    onSuccess: (publicId) => {
      setSaved(publicId);
      void queryClient.invalidateQueries({ queryKey: ["jobs"] });
    },
  });
  const failure = read.error ?? check.error ?? save.error;

  if (saved) {
    return (
      <section className="manual-import" aria-label="Vaga importada">
        <p className="resume-saved" role="status">
          Vaga salva na sua lista, com a compatibilidade calculada.
        </p>
        <div className="resume-actions">
          <Link
            className="secondary-button primary"
            to="/resumes/$jobId"
            params={{ jobId: saved }}
          >
            Otimizar currículo para esta vaga
          </Link>
          <Button
            className="secondary-button"
            type="button"
            onClick={() => {
              setSaved(null);
              setJob(EMPTY_MANUAL_JOB);
              setUrl("");
              setNotice(null);
              setPreview(null);
            }}
          >
            Importar outra
          </Button>
          <Button className="secondary-button" type="button" onClick={onClose}>
            Fechar
          </Button>
        </div>
      </section>
    );
  }

  return (
    <section className="manual-import" aria-label="Importar vaga">
      <div className="resume-item-head">
        <span>
          <strong>Importar vaga</strong>
          <small className="resume-period">
            Cole o texto de qualquer site (LinkedIn, Indeed, Gupy…) ou indique o
            link. Nada é salvo antes de você revisar.
          </small>
        </span>
        <Button
          className="icon-button"
          type="button"
          aria-label="Fechar importação"
          onClick={onClose}
        >
          <X size={14} />
        </Button>
      </div>

      <div className="manual-url">
        <Field label="Link da vaga (opcional)">
          {(id) => (
            <input
              className="manual-input"
              id={id}
              type="url"
              inputMode="url"
              placeholder="https://"
              value={url}
              onChange={(event) => setUrl(event.target.value)}
            />
          )}
        </Field>
        <Button
          className="secondary-button resume-generate"
          type="button"
          disabled={!url.trim() || read.isPending}
          onClick={() => read.mutate()}
        >
          {read.isPending ? (
            <LoaderCircle className="spin" size={14} />
          ) : (
            <Download size={14} />
          )}
          Ler página
        </Button>
      </div>
      <small className="resume-hint">
        O app faz uma única leitura da página para buscar os dados estruturados
        da vaga. Sites que proíbem leitura automática ficam só como link.
      </small>
      {notice && (
        <p className="resume-note" role="status">
          {notice}
        </p>
      )}

      <div className="manual-grid">
        <Field label="Título da vaga">
          {(id) => (
            <input
              className="manual-input"
              id={id}
              required
              value={job.title}
              onChange={(event) => change({ title: event.target.value })}
            />
          )}
        </Field>
        <Field label="Empresa">
          {(id) => (
            <input
              className="manual-input"
              id={id}
              value={job.company ?? ""}
              onChange={(event) =>
                change({ company: orNull(event.target.value) })
              }
            />
          )}
        </Field>
        <Field label="Local">
          {(id) => (
            <input
              className="manual-input"
              id={id}
              value={job.location ?? ""}
              onChange={(event) =>
                change({ location: orNull(event.target.value) })
              }
            />
          )}
        </Field>
        <Field label="Modalidade">
          {(id) => (
            <select
              id={id}
              value={job.workplace ?? ""}
              onChange={(event) =>
                change({
                  workplace: (event.target.value ||
                    null) as ManualJob["workplace"],
                })
              }
            >
              <option value="">Não informada</option>
              <option value="remote">Remoto</option>
              <option value="hybrid">Híbrido</option>
              <option value="onsite">Presencial</option>
            </select>
          )}
        </Field>
        <Field label="Senioridade">
          {(id) => (
            <select
              id={id}
              value={job.seniority ?? ""}
              onChange={(event) =>
                change({ seniority: event.target.value || null })
              }
            >
              <option value="">Detectar pelo título</option>
              {SENIORITY_OPTIONS.filter((item) => item.value !== "unknown").map(
                (item) => (
                  <option key={item.value} value={item.value}>
                    {item.label}
                  </option>
                ),
              )}
            </select>
          )}
        </Field>
      </div>
      <Field label="Descrição completa">
        {(id) => (
          <textarea
            id={id}
            rows={10}
            value={job.description}
            onChange={(event) => change({ description: event.target.value })}
          />
        )}
      </Field>

      {failure && (
        <p className="inline-error" role="alert">
          <AlertCircle size={14} /> {getIpcErrorMessage(failure)}
        </p>
      )}

      {preview && (
        <div className="resume-note" role="status">
          {preview.duplicateOf ? (
            <p>
              <strong>Essa vaga já está na sua lista.</strong>
            </p>
          ) : (
            <p>Confira o que o app entendeu da vaga:</p>
          )}
          <p>
            <strong>Pedidos:</strong>{" "}
            {preview.skills.length
              ? preview.skills
                  .map((skill) =>
                    skill.required ? skill.name : `${skill.name} (desejável)`,
                  )
                  .join(", ")
              : "nenhuma competência reconhecida"}
            {preview.minYears !== null &&
              ` · ${preview.minYears}+ anos de experiência`}
            {preview.languages.length > 0 &&
              ` · ${preview.languages.join(", ")}`}
          </p>
        </div>
      )}

      <div className="resume-actions">
        <Button
          className="secondary-button"
          type="button"
          disabled={check.isPending}
          onClick={() => check.mutate()}
        >
          <Eye size={14} /> Revisar
        </Button>
        <Button
          className="secondary-button primary"
          type="button"
          disabled={!preview || !!preview.duplicateOf || save.isPending}
          title={preview ? undefined : "Revise antes de salvar."}
          onClick={() => save.mutate()}
        >
          <Save size={14} /> Salvar vaga
        </Button>
      </div>
    </section>
  );
}
