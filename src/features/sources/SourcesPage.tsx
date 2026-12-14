import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { listen } from "@tauri-apps/api/event";
import {
  AlertCircle,
  BriefcaseBusiness,
  Check,
  CircleHelp,
  Plus,
  RefreshCw,
  ShieldCheck,
} from "lucide-react";
import { type FormEvent, useCallback, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { SeniorityCheckboxes } from "@/features/jobs/SeniorityCheckboxes";
import { SENIORITY_OPTIONS } from "@/features/jobs/seniorities";
import {
  activateSource as activateSourceCommand,
  addJobSource,
  collectSource as collectSourceCommand,
  deactivateSource,
  getIpcErrorMessage,
  getSourceFilters,
  type JobSource,
  listScanHistory,
  listSources,
  saveSourceFilters,
  type ValidationPreview,
  validateSource as validateSourceCommand,
} from "@/lib/tauri";

function splitValues(value: string) {
  return value
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
}

function timestamp(value: number) {
  return new Intl.DateTimeFormat("pt-BR", {
    dateStyle: "short",
    timeStyle: "short",
  }).format(value);
}

export function SourcesPage() {
  const queryClient = useQueryClient();
  const [name, setName] = useState("");
  const [adapter, setAdapter] = useState("greenhouse");
  const [boardUrl, setBoardUrl] = useState("");
  const [roles, setRoles] = useState("");
  const [seniorities, setSeniorities] = useState<string[]>(
    SENIORITY_OPTIONS.map((item) => item.value),
  );
  const [region, setRegion] = useState("");
  const [remoteBrazil, setRemoteBrazil] = useState(false);
  const [consents, setConsents] = useState<Record<string, boolean>>({});
  const [previews, setPreviews] = useState<Record<string, ValidationPreview>>(
    {},
  );
  const [editingSourceId, setEditingSourceId] = useState<string | null>(null);
  const [editRoles, setEditRoles] = useState("");
  const [editSeniorities, setEditSeniorities] = useState<string[]>([]);
  const [editRegion, setEditRegion] = useState("");
  const [editRemoteBrazil, setEditRemoteBrazil] = useState(false);
  const [editLoadError, setEditLoadError] = useState<string | null>(null);
  const [listenerError, setListenerError] = useState(false);

  const sources = useQuery({
    queryKey: ["sources"],
    queryFn: listSources,
    networkMode: "always",
    retry: 0,
  });
  const history = useQuery({
    queryKey: ["scan-history"],
    queryFn: () => listScanHistory(20),
    networkMode: "always",
    retry: 0,
  });

  const invalidateSourceQueries = useCallback(async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ["sources"] }),
      queryClient.invalidateQueries({ queryKey: ["scan-history"] }),
    ]);
  }, [queryClient]);

  const addSource = useMutation({
    networkMode: "always",
    mutationFn: () =>
      addJobSource(
        name,
        adapter,
        boardUrl,
        splitValues(roles),
        seniorities,
        region,
        remoteBrazil,
      ),
    onSuccess: async () => {
      setName("");
      setBoardUrl("");
      setRoles("");
      await queryClient.invalidateQueries({ queryKey: ["sources"] });
    },
    onSettled: async () => {
      await queryClient.invalidateQueries({ queryKey: ["sources"] });
    },
  });
  const validateSource = useMutation({
    networkMode: "always",
    mutationFn: (source: JobSource) =>
      validateSourceCommand(
        source.publicId,
        consents[source.publicId] === true,
      ),
    onSuccess: async (preview, source) => {
      setPreviews((current) => ({ ...current, [source.publicId]: preview }));
      await invalidateSourceQueries();
    },
    onError: invalidateSourceQueries,
  });
  const activateSource = useMutation({
    networkMode: "always",
    mutationFn: activateSourceCommand,
    onSuccess: invalidateSourceQueries,
  });
  const collectSource = useMutation({
    networkMode: "always",
    mutationFn: collectSourceCommand,
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ["jobs"] });
      await invalidateSourceQueries();
    },
    onError: invalidateSourceQueries,
  });
  const saveEditedFilters = useMutation({
    networkMode: "always",
    mutationFn: () =>
      editingSourceId
        ? saveSourceFilters(
            editingSourceId,
            splitValues(editRoles),
            editSeniorities,
            editRegion,
            editRemoteBrazil,
          )
        : Promise.resolve(),
    onSuccess: async () => {
      setEditingSourceId(null);
      await invalidateSourceQueries();
    },
  });
  const deactivate = useMutation({
    networkMode: "always",
    mutationFn: deactivateSource,
    onSuccess: invalidateSourceQueries,
  });

  async function startEditing(source: JobSource) {
    setEditLoadError(null);
    try {
      const filters = await getSourceFilters(source.publicId);
      setEditingSourceId(source.publicId);
      setEditRoles(filters.desiredRoles.join(", "));
      setEditSeniorities(filters.seniorities);
      setEditRegion(filters.region);
      setEditRemoteBrazil(filters.remoteBrazil);
    } catch (error) {
      setEditLoadError(getIpcErrorMessage(error));
    }
  }

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void listen("scan:updated", () => {
      void invalidateSourceQueries();
      void queryClient.invalidateQueries({ queryKey: ["jobs"] });
    })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => setListenerError(true));
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [queryClient, invalidateSourceQueries]);

  function saveDraft(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    addSource.mutate();
  }

  return (
    <div>
      <div className="page-title-row">
        <div>
          <p className="eyebrow">COLETA LOCAL</p>
          <h1>Fontes</h1>
          <p className="page-lede">
            Cadastre uma fonte inativa, revise os filtros e valide uma amostra
            antes de ativar.
          </p>
        </div>
        <div className="activity-actions">
          <Link className="secondary-button primary" to="/sources/find">
            Fontes do Scout
          </Link>
          <Button
            className="secondary-button"
            onClick={() => void invalidateSourceQueries()}
            disabled={sources.isFetching || history.isFetching}
            type="button"
          >
            <RefreshCw
              size={14}
              className={
                sources.isFetching || history.isFetching ? "spin" : undefined
              }
            />
            Atualizar
          </Button>
        </div>
      </div>
      {listenerError && (
        <p className="query-error" role="status">
          Atualizações automáticas indisponíveis; atualize os históricos
          manualmente.
        </p>
      )}

      <section className="diagnostic-card source-form-card">
        <div className="card-heading">
          <div className="heading-icon">
            <Plus size={16} />
          </div>
          <div>
            <h2>Novo board público</h2>
            <p>Greenhouse, Lever e Ashby usam APIs públicas documentadas.</p>
          </div>
        </div>
        <form className="source-form source-form-expanded" onSubmit={saveDraft}>
          <label>
            Nome da fonte
            <input
              value={name}
              onChange={(event) => setName(event.target.value)}
              maxLength={100}
              required
              autoComplete="off"
            />
          </label>
          <label>
            Adapter
            <select
              value={adapter}
              onChange={(event) => setAdapter(event.target.value)}
            >
              <option value="greenhouse">Greenhouse</option>
              <option value="lever">Lever</option>
              <option value="ashby">Ashby</option>
            </select>
          </label>
          <label>
            URL raiz do board
            <input
              value={boardUrl}
              onChange={(event) => setBoardUrl(event.target.value)}
              type="url"
              placeholder={
                adapter === "greenhouse"
                  ? "https://boards.greenhouse.io/empresa"
                  : adapter === "lever"
                    ? "https://jobs.lever.co/empresa"
                    : "https://jobs.ashbyhq.com/empresa"
              }
              maxLength={100}
              required
              autoComplete="off"
              spellCheck={false}
            />
          </label>
          <label>
            Cargos e aliases (separados por vírgula)
            <input
              value={roles}
              onChange={(event) => setRoles(event.target.value)}
              placeholder="software engineer, desenvolvedor full stack"
              maxLength={800}
              required
              autoComplete="off"
            />
          </label>
          <div className="source-seniority-filter">
            <span>Senioridades para coleta</span>
            <SeniorityCheckboxes
              selected={seniorities}
              onChange={setSeniorities}
            />
            <small>Nenhuma seleção inclui todas as senioridades.</small>
          </div>
          <label>
            Região para vagas presenciais/híbridas
            <input
              value={region}
              onChange={(event) => setRegion(event.target.value)}
              placeholder="Informe sua região"
              maxLength={100}
              autoComplete="off"
            />
          </label>
          <label className="source-checkbox-label">
            <input
              type="checkbox"
              checked={remoteBrazil}
              onChange={(event) => setRemoteBrazil(event.target.checked)}
            />
            Incluir vagas explicitamente remotas no Brasil
          </label>
          <Button
            className="secondary-button"
            disabled={addSource.isPending}
            type="submit"
          >
            {addSource.isPending ? "Salvando…" : "Salvar como rascunho"}
          </Button>
        </form>
        <p className="source-policy-note">
          Salvar não consulta o board. A validação online só começa após você
          confirmar, para a fonte específica, que tem autorização e revisou as
          condições de acesso.
        </p>
        {addSource.isError && (
          <p className="query-error inline-error" role="alert">
            <AlertCircle size={16} />
            {getIpcErrorMessage(addSource.error)}
          </p>
        )}
      </section>

      <section className="diagnostic-card source-list-card">
        <div className="card-heading">
          <div className="heading-icon">
            <BriefcaseBusiness size={16} />
          </div>
          <div>
            <h2>Fontes cadastradas</h2>
            <p>Ativação e coleta são sempre ações manuais.</p>
          </div>
        </div>
        {sources.isPending && (
          <div className="query-state" role="status">
            Consultando fontes locais…
          </div>
        )}
        {sources.isError && (
          <div className="query-error" role="alert">
            <AlertCircle size={16} />
            {getIpcErrorMessage(sources.error)}
          </div>
        )}
        {sources.data?.length === 0 && (
          <div className="query-state">Nenhuma fonte cadastrada.</div>
        )}
        {sources.data?.map((source) => {
          const preview = previews[source.publicId];
          const validating =
            validateSource.isPending &&
            validateSource.variables?.publicId === source.publicId;
          const collecting =
            collectSource.isPending &&
            collectSource.variables === source.publicId;
          return (
            <article className="source-row source-card" key={source.publicId}>
              <div className="source-card-top">
                <div>
                  <strong>{source.name}</strong>
                  <span>{source.url}</span>
                </div>
                <span className={`source-status ${source.status}`}>
                  {source.status === "draft"
                    ? "Rascunho · inativa"
                    : source.status === "ready"
                      ? "Validada · inativa"
                      : source.status === "active"
                        ? "Ativa"
                        : source.status === "error"
                          ? "Com erro"
                          : source.status === "paused"
                            ? "Pausada"
                            : source.status}
                </span>
              </div>
              {source.status !== "active" && (
                <label className="source-consent">
                  <input
                    type="checkbox"
                    checked={consents[source.publicId] === true}
                    onChange={(event) =>
                      setConsents((current) => ({
                        ...current,
                        [source.publicId]: event.target.checked,
                      }))
                    }
                  />
                  <span>
                    Confirmo que tenho autorização para consultar este board e
                    revisei suas condições de acesso: <code>{source.url}</code>
                  </span>
                </label>
              )}
              <div className="source-actions">
                <Button
                  className="secondary-button"
                  onClick={() => void startEditing(source)}
                  type="button"
                >
                  Editar filtros
                </Button>
                {source.status !== "active" && (
                  <Button
                    className="secondary-button"
                    disabled={validating || !consents[source.publicId]}
                    onClick={() => validateSource.mutate(source)}
                    type="button"
                  >
                    <ShieldCheck size={14} />
                    {validating
                      ? "Validando amostra…"
                      : "Validar amostra online"}
                  </Button>
                )}
                {source.status === "ready" && (
                  <Button
                    className="secondary-button"
                    disabled={activateSource.isPending}
                    onClick={() => activateSource.mutate(source.publicId)}
                    type="button"
                  >
                    Ativar fonte
                  </Button>
                )}
                {source.status === "active" && (
                  <Button
                    className="secondary-button"
                    disabled={collecting || collectSource.isPending}
                    onClick={() => collectSource.mutate(source.publicId)}
                    type="button"
                  >
                    {collecting ? "Coletando…" : "Coletar agora"}
                  </Button>
                )}
                {source.status === "active" && (
                  <Button
                    className="secondary-button"
                    disabled={deactivate.isPending}
                    onClick={() => deactivate.mutate(source.publicId)}
                    type="button"
                  >
                    Desativar fonte
                  </Button>
                )}
                {source.lastAttemptAt !== null && (
                  <span className="source-last-attempt">
                    Última tentativa: {timestamp(source.lastAttemptAt)}
                  </span>
                )}
                {source.lastSuccessAt !== null && (
                  <span className="source-last-attempt">
                    Último sucesso: {timestamp(source.lastSuccessAt)}
                  </span>
                )}
              </div>
              {editingSourceId === source.publicId && (
                <form
                  className="source-edit-filters"
                  onSubmit={(event) => {
                    event.preventDefault();
                    saveEditedFilters.mutate();
                  }}
                >
                  <label>
                    Cargos e aliases
                    <input
                      value={editRoles}
                      onChange={(event) => setEditRoles(event.target.value)}
                      maxLength={800}
                      required
                    />
                  </label>
                  <SeniorityCheckboxes
                    selected={editSeniorities}
                    onChange={setEditSeniorities}
                  />
                  <label>
                    Região
                    <input
                      value={editRegion}
                      onChange={(event) => setEditRegion(event.target.value)}
                      maxLength={100}
                    />
                  </label>
                  <label className="source-checkbox-label">
                    <input
                      type="checkbox"
                      checked={editRemoteBrazil}
                      onChange={(event) =>
                        setEditRemoteBrazil(event.target.checked)
                      }
                    />
                    Incluir vagas explicitamente remotas no Brasil
                  </label>
                  <Button
                    className="secondary-button"
                    disabled={saveEditedFilters.isPending}
                    type="submit"
                  >
                    Salvar filtros e revalidar
                  </Button>
                  <Button
                    className="secondary-button"
                    onClick={() => setEditingSourceId(null)}
                    type="button"
                  >
                    Cancelar
                  </Button>
                  {saveEditedFilters.isError && (
                    <p role="alert" className="query-error">
                      {getIpcErrorMessage(saveEditedFilters.error)}
                    </p>
                  )}
                </form>
              )}
              {editLoadError && (
                <p role="alert" className="query-error">
                  {editLoadError}
                </p>
              )}
              {preview && (
                <div className="source-preview" role="status">
                  <strong>
                    {preview.complete ? "Amostra completa" : "Amostra parcial"}
                  </strong>
                  <span>
                    {preview.receivedCount} vagas recebidas ·{" "}
                    {preview.matchingCount} dentro dos filtros
                  </span>
                  {preview.sampleTitles.length > 0 && (
                    <ul>
                      {preview.sampleTitles.map((title) => (
                        <li key={title}>{title}</li>
                      ))}
                    </ul>
                  )}
                  {preview.warning && <span>{preview.warning}</span>}
                </div>
              )}
              {validateSource.isError &&
                validateSource.variables?.publicId === source.publicId && (
                  <p className="query-error inline-error" role="alert">
                    <AlertCircle size={16} />
                    {getIpcErrorMessage(validateSource.error)}
                  </p>
                )}
              {collectSource.isError &&
                collectSource.variables === source.publicId && (
                  <p className="query-error inline-error" role="alert">
                    <AlertCircle size={16} />
                    {getIpcErrorMessage(collectSource.error)}
                  </p>
                )}
            </article>
          );
        })}
      </section>

      <section className="diagnostic-card source-list-card">
        <div className="card-heading">
          <div className="heading-icon">
            <CircleHelp size={16} />
          </div>
          <div>
            <h2>Histórico de coleta</h2>
            <p>Tentativas e erros sanitizados salvos localmente.</p>
          </div>
        </div>
        {history.isPending && (
          <div className="query-state" role="status">
            Consultando histórico…
          </div>
        )}
        {history.isError && (
          <div className="query-error" role="alert">
            <AlertCircle size={16} />
            {getIpcErrorMessage(history.error)}
          </div>
        )}
        {history.data?.length === 0 && (
          <div className="query-state">Ainda não há tentativas.</div>
        )}
        {history.data?.map((item) => (
          <div
            className="scan-history-row"
            key={`${item.runId}-${item.sourceName}`}
          >
            <div>
              <strong>{item.sourceName}</strong>
              <span>
                {timestamp(item.startedAt)} · {item.pagesScanned} página(s) ·{" "}
                {SCAN_STATE_LABEL[item.state] ?? item.state}
              </span>
            </div>
            {item.errorMessage ? (
              <span className="scan-error-text">{item.errorMessage}</span>
            ) : (
              <span>{formatCounts(item.countsJson)}</span>
            )}
          </div>
        ))}
      </section>
      <p className="diagnostic-footnote">
        <Check size={13} /> A validação não grava vagas; a coleta manual
        persiste dados completos ou parciais sem encerrar vagas por ausência.
      </p>
    </div>
  );
}

export const SCAN_STATE_LABEL: Record<string, string> = {
  succeeded: "concluída",
  partial: "parcial",
  failed: "falhou",
  running: "em andamento",
  cancelled: "cancelada",
};

/** Contagens gravadas como JSON pelo backend, em texto legível. */
export function formatCounts(countsJson: string): string {
  try {
    const counts = JSON.parse(countsJson) as Record<string, unknown>;
    const value = (key: string) =>
      typeof counts[key] === "number" ? (counts[key] as number) : 0;
    const parts = [
      `${value("inserted")} nova(s)`,
      `${value("updated")} atualizada(s)`,
      `${value("ignored")} fora dos filtros`,
    ];
    const warnings = value("locationWarnings");
    if (warnings > 0) parts.push(`${warnings} aviso(s) de local`);
    return parts.join(" · ");
  } catch {
    return "Sem contagens";
  }
}
