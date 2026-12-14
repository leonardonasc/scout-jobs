import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  Check,
  DatabaseBackup,
  Download,
  Trash2,
  Upload,
} from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  cancelDataImport,
  cancelLockedImport,
  clearProfile,
  confirmDataImport,
  createBackupNow,
  type DataCounts,
  exportData,
  getBackupStatus,
  getIpcErrorMessage,
  type ImportSummary,
  inspectDataImport,
  inspectLocalBackup,
  isIpcError,
  setAutoBackup,
  unlockDataImport,
} from "../../lib/tauri";
import { BackgroundCard } from "./BackgroundCard";
import { StorageCard } from "./StorageCard";

const ROWS: { key: Exclude<keyof DataCounts, "profileName">; label: string }[] =
  [
    { key: "experiences", label: "Experiências" },
    { key: "projects", label: "Projetos" },
    { key: "skills", label: "Competências" },
    { key: "educations", label: "Formação e cursos" },
    { key: "certifications", label: "Certificações" },
    { key: "languages", label: "Idiomas" },
    { key: "directions", label: "Direcionamentos" },
    { key: "sources", label: "Fontes de vagas" },
    { key: "jobs", label: "Vagas salvas" },
    { key: "scanRuns", label: "Histórico de coletas" },
    { key: "applications", label: "Candidaturas" },
  ];

const MIN_PASSWORD = 8;

function formatBytes(bytes: number) {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function formatDate(millis: number) {
  return new Intl.DateTimeFormat("pt-BR", {
    dateStyle: "short",
    timeStyle: "short",
  }).format(millis);
}

export function SettingsPage() {
  const queryClient = useQueryClient();
  const headingId = useId();
  const [notice, setNotice] = useState<string | null>(null);
  const [pending, setPending] = useState<ImportSummary | null>(null);
  const restoreRef = useRef<HTMLElement>(null);
  const pendingToken = pending?.token;
  useEffect(() => {
    if (pendingToken) restoreRef.current?.focus();
  }, [pendingToken]);

  const [protect, setProtect] = useState(false);
  const [exportPassword, setExportPassword] = useState("");
  const [exportConfirm, setExportConfirm] = useState("");
  const passwordProblem = !protect
    ? null
    : exportPassword.length < MIN_PASSWORD
      ? `A senha precisa ter pelo menos ${MIN_PASSWORD} caracteres.`
      : exportPassword !== exportConfirm
        ? "As duas senhas não são iguais."
        : null;
  const exporter = useMutation({
    networkMode: "always",
    mutationFn: () => exportData(protect ? exportPassword : undefined),
    onSuccess: (summary) => {
      if (summary) {
        setNotice(
          protect
            ? `Arquivo protegido salvo: ${summary.fileName} (${formatBytes(summary.bytes)}). Sem a senha ninguém abre o arquivo, nem você: o Scout não guarda a senha.`
            : `Arquivo salvo: ${summary.fileName} (${formatBytes(summary.bytes)}). Guarde-o fora deste computador.`,
        );
        setExportPassword("");
        setExportConfirm("");
      }
    },
  });
  const [locked, setLocked] = useState(false);
  const [importPassword, setImportPassword] = useState("");
  const inspector = useMutation({
    networkMode: "always",
    mutationFn: inspectDataImport,
    onSuccess: (summary) => {
      setNotice(null);
      if (summary) setPending(summary);
    },
    onError: (failure) => {
      if (isIpcError(failure) && failure.code === "password_required") {
        setLocked(true);
        inspector.reset();
      }
    },
  });
  const unlocker = useMutation({
    networkMode: "always",
    mutationFn: unlockDataImport,
    onSuccess: (summary) => {
      setLocked(false);
      setImportPassword("");
      setPending(summary);
    },
  });
  function cancelLocked() {
    void cancelLockedImport();
    setLocked(false);
    setImportPassword("");
    unlocker.reset();
  }
  const backupStatus = useQuery({
    queryKey: ["backup-status"],
    queryFn: getBackupStatus,
    retry: 0,
  });
  const backupNow = useMutation({
    networkMode: "always",
    mutationFn: createBackupNow,
    onSuccess: (file) => {
      setNotice(
        `Backup criado: ${file.name} (${formatBytes(file.bytes)}). Para proteger contra falha do disco, exporte uma cópia para outro lugar.`,
      );
      void queryClient.invalidateQueries({ queryKey: ["backup-status"] });
      void queryClient.invalidateQueries({ queryKey: ["storage-usage"] });
    },
  });
  const toggleAuto = useMutation({
    networkMode: "always",
    mutationFn: setAutoBackup,
    onSuccess: () =>
      void queryClient.invalidateQueries({ queryKey: ["backup-status"] }),
  });
  const localInspector = useMutation({
    networkMode: "always",
    mutationFn: inspectLocalBackup,
    onSuccess: (summary) => {
      setNotice(null);
      setPending(summary);
    },
  });
  const restorer = useMutation({
    networkMode: "always",
    mutationFn: (token: string) => confirmDataImport(token),
    onSuccess: async () => {
      setPending(null);
      setNotice(
        "Dados restaurados. Uma cópia de segurança do estado anterior foi guardada na pasta de recuperação do Scout.",
      );
      await queryClient.invalidateQueries();
    },
  });

  const [confirmClear, setConfirmClear] = useState(false);
  const clearer = useMutation({
    networkMode: "always",
    mutationFn: clearProfile,
    onSuccess: async () => {
      setConfirmClear(false);
      setNotice(
        "Perfil apagado. Uma cópia de segurança foi guardada na pasta de recuperação do Scout.",
      );
      await queryClient.invalidateQueries();
    },
  });

  const busy =
    exporter.isPending ||
    inspector.isPending ||
    backupNow.isPending ||
    unlocker.isPending ||
    localInspector.isPending ||
    restorer.isPending ||
    clearer.isPending;
  const error =
    exporter.error ??
    inspector.error ??
    restorer.error ??
    clearer.error ??
    backupNow.error ??
    localInspector.error ??
    toggleAuto.error ??
    unlocker.error;

  function cancel() {
    if (pending) void cancelDataImport(pending.token);
    setPending(null);
    restorer.reset();
  }

  return (
    <div className="settings-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">SISTEMA</p>
          <h1>Configurações</h1>
          <p className="page-lede">
            Seus dados ficam só neste computador. Use o backup para levá-los a
            outro.
          </p>
        </div>
      </div>

      <section
        className="diagnostic-card settings-card"
        aria-labelledby={headingId}
      >
        <div className="card-heading">
          <div className="heading-icon">
            <DatabaseBackup size={15} />
          </div>
          <div>
            <h2 id={headingId}>Backup dos dados</h2>
            <p>
              Um único arquivo .scoutbackup com perfil, vagas, fontes, filtros e
              histórico. Não contém senhas nem é enviado para lugar nenhum.
            </p>
          </div>
        </div>
        <div className="settings-actions">
          <Button
            className="secondary-button"
            type="button"
            disabled={busy || pending !== null || passwordProblem !== null}
            onClick={() => {
              setNotice(null);
              exporter.mutate();
            }}
          >
            <Download size={14} />
            {exporter.isPending ? "Exportando…" : "Exportar dados"}
          </Button>
          <Button
            className="secondary-button"
            type="button"
            disabled={busy || pending !== null || locked}
            onClick={() => inspector.mutate()}
          >
            <Upload size={14} />
            {inspector.isPending ? "Verificando arquivo…" : "Importar dados"}
          </Button>
          <Button
            className="secondary-button"
            type="button"
            disabled={busy || pending !== null}
            onClick={() => {
              setNotice(null);
              backupNow.mutate();
            }}
          >
            <DatabaseBackup size={14} />
            {backupNow.isPending ? "Criando backup…" : "Fazer backup agora"}
          </Button>
        </div>

        <div className="settings-protect">
          <label className="settings-toggle" htmlFor={`${headingId}-protect`}>
            <input
              id={`${headingId}-protect`}
              className="settings-toggle-input"
              type="checkbox"
              checked={protect}
              onChange={(event) => setProtect(event.target.checked)}
            />
            <span>
              Proteger o arquivo exportado com senha
              <small className="settings-toggle-note">
                Opcional. Se você esquecer a senha, o arquivo não pode ser
                aberto: o Scout não guarda nem recupera a senha.
              </small>
            </span>
          </label>
          {protect && (
            <div className="settings-password-row">
              <label className="profile-field">
                Senha
                <input
                  type="password"
                  value={exportPassword}
                  onChange={(event) => setExportPassword(event.target.value)}
                  autoComplete="new-password"
                  maxLength={256}
                />
              </label>
              <label className="profile-field">
                Repita a senha
                <input
                  type="password"
                  value={exportConfirm}
                  onChange={(event) => setExportConfirm(event.target.value)}
                  autoComplete="new-password"
                  maxLength={256}
                />
              </label>
              {passwordProblem && exportPassword.length > 0 && (
                <small className="settings-toggle-note">
                  {passwordProblem}
                </small>
              )}
            </div>
          )}
        </div>

        {locked && (
          <form
            className="settings-restore"
            aria-label="Senha do backup"
            onSubmit={(event) => {
              event.preventDefault();
              if (importPassword) unlocker.mutate(importPassword);
            }}
          >
            <p>Este backup é protegido por senha.</p>
            <label className="profile-field">
              Senha do backup
              <input
                type="password"
                value={importPassword}
                onChange={(event) => setImportPassword(event.target.value)}
                autoComplete="current-password"
                maxLength={256}
                // biome-ignore lint/a11y/noAutofocus: o campo aparece logo após a escolha do arquivo
                autoFocus
              />
            </label>
            <div className="settings-actions">
              <Button
                className="secondary-button primary"
                type="submit"
                disabled={!importPassword || unlocker.isPending}
              >
                {unlocker.isPending ? "Abrindo…" : "Abrir backup"}
              </Button>
              <Button
                className="secondary-button"
                type="button"
                disabled={unlocker.isPending}
                onClick={cancelLocked}
              >
                Cancelar
              </Button>
            </div>
          </form>
        )}

        {backupStatus.data && (
          <div className="settings-backups">
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={backupStatus.data.autoEnabled}
                disabled={toggleAuto.isPending}
                onChange={(event) => toggleAuto.mutate(event.target.checked)}
              />
              Backup automático diário (guarda os {backupStatus.data.keep} mais
              recentes nesta pasta do Scout)
            </label>
            {backupStatus.data.lastError && (
              <p className="query-error inline-error" role="alert">
                Último backup automático falhou: {backupStatus.data.lastError}
              </p>
            )}
            {backupStatus.data.backups.length === 0 ? (
              <p className="resume-hint">Nenhum backup guardado ainda.</p>
            ) : (
              <ul className="plain-list">
                {backupStatus.data.backups.map((file) => (
                  <li key={file.name} className="settings-backup-row">
                    <span>
                      {formatDate(file.createdAt)} ·{" "}
                      {file.origin === "auto" ? "automático" : "manual"} ·{" "}
                      {formatBytes(file.bytes)}
                    </span>
                    <Button
                      className="link-button"
                      type="button"
                      disabled={busy || pending !== null}
                      onClick={() => localInspector.mutate(file.name)}
                    >
                      Restaurar…
                    </Button>
                  </li>
                ))}
              </ul>
            )}
            <p className="resume-hint">
              Estes backups ficam no mesmo disco. Exporte uma cópia para outro
              lugar de vez em quando.
            </p>
          </div>
        )}

        {notice && (
          <p className="settings-notice" role="status">
            <Check size={14} />
            <span>{notice}</span>
          </p>
        )}
        {error && (
          <p className="query-error inline-error settings-error" role="alert">
            {getIpcErrorMessage(error)}
          </p>
        )}

        {pending && (
          <section
            ref={restoreRef}
            tabIndex={-1}
            className="settings-restore"
            aria-label="Confirmar importação"
          >
            <p className="settings-restore-title">
              <strong>{pending.fileName}</strong>
              <span>
                Criado em {formatDate(pending.createdAt)} · Scout{" "}
                {pending.appVersion}
              </span>
            </p>
            {pending.migrated && (
              <p className="settings-restore-note">
                O arquivo é de uma versão anterior e foi atualizado para a
                versão atual na cópia temporária.
              </p>
            )}
            <table className="settings-compare">
              <caption className="sr-only">
                Comparação entre os dados atuais e os do arquivo
              </caption>
              <thead>
                <tr>
                  <th scope="col">Conteúdo</th>
                  <th scope="col">Neste computador</th>
                  <th scope="col">No arquivo</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <th scope="row">Perfil</th>
                  <td>{pending.current.profileName ?? "Vazio"}</td>
                  <td>{pending.incoming.profileName ?? "Vazio"}</td>
                </tr>
                {ROWS.map((row) => (
                  <tr key={row.key}>
                    <th scope="row">{row.label}</th>
                    <td>{pending.current[row.key]}</td>
                    <td>{pending.incoming[row.key]}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="settings-restore-warning">
              <AlertTriangle size={14} />
              <span>
                Todos os dados atuais serão substituídos pelos do arquivo. Antes
                disso, o Scout guarda uma cópia de segurança do estado atual.
              </span>
            </p>
            <div className="settings-actions">
              <Button
                className="secondary-button primary"
                type="button"
                disabled={restorer.isPending}
                onClick={() => restorer.mutate(pending.token)}
              >
                {restorer.isPending
                  ? "Restaurando…"
                  : "Substituir pelos dados do arquivo"}
              </Button>
              <Button
                className="secondary-button"
                type="button"
                disabled={restorer.isPending}
                onClick={cancel}
              >
                Cancelar
              </Button>
            </div>
          </section>
        )}
      </section>

      <section
        className="diagnostic-card settings-card"
        aria-labelledby={`${headingId}-clear`}
      >
        <div className="card-heading">
          <div className="heading-icon">
            <Trash2 size={15} />
          </div>
          <div>
            <h2 id={`${headingId}-clear`}>Recomeçar o perfil</h2>
            <p>
              Apaga dados pessoais, experiências, projetos, competências,
              formação, idiomas, direcionamentos e preferências. Vagas, fontes e
              histórico continuam. Exporte antes se quiser guardar uma cópia.
            </p>
          </div>
        </div>
        <div className="settings-actions">
          {confirmClear ? (
            <>
              <Button
                className="secondary-button danger"
                type="button"
                disabled={busy}
                onClick={() => clearer.mutate()}
              >
                {clearer.isPending ? "Apagando…" : "Sim, apagar meu perfil"}
              </Button>
              <Button
                className="secondary-button"
                type="button"
                disabled={clearer.isPending}
                onClick={() => setConfirmClear(false)}
              >
                Cancelar
              </Button>
            </>
          ) : (
            <Button
              className="secondary-button"
              type="button"
              disabled={busy || pending !== null}
              onClick={() => {
                setNotice(null);
                setConfirmClear(true);
              }}
            >
              <Trash2 size={14} />
              Apagar perfil…
            </Button>
          )}
        </div>
      </section>

      <BackgroundCard />

      <StorageCard />

      <section className="diagnostic-card settings-card settings-planned">
        <div className="card-heading">
          <div>
            <h2>Em breve</h2>
            <p>Modos econômico e jogo (roadmap).</p>
          </div>
        </div>
      </section>
    </div>
  );
}
