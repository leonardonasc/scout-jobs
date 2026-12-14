import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useBlocker } from "@tanstack/react-router";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertCircle,
  Check,
  LoaderCircle,
  RefreshCw,
  Save,
  ShieldCheck,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage, isIpcError } from "@/lib/tauri";
import {
  getProfile,
  PROFILE_CHANGED_EVENT,
  type ProfileDocument,
  type ProfileWrite,
  saveProfileBundle,
} from "./api.ts";
import {
  type DraftEntry,
  type DraftRegistry,
  DraftRegistryContext,
} from "./fields.tsx";
import { ImportPanel } from "./ImportPanel.tsx";
import {
  type ImportPatch,
  type ImportReview,
  reviewToPatch,
} from "./importModel.ts";
import { RevisionTracker } from "./saveModel.ts";
import {
  BasicsSection,
  CertificationsSection,
  DirectionsSection,
  EducationSection,
  ExperiencesSection,
  LanguagesSection,
  PreferencesSection,
  ProjectsSection,
  SenioritySection,
  SkillsSection,
} from "./sections.tsx";

const PROFILE_QUERY_KEY = ["profile"] as const;

const NAV_ITEMS = [
  { id: "profile-seniority", label: "Senioridade" },
  { id: "profile-import", label: "Importar dados" },
  { id: "profile-basics", label: "Dados pessoais" },
  { id: "profile-directions", label: "Direcionamentos" },
  { id: "profile-preferences", label: "Preferências" },
  { id: "profile-experiences", label: "Experiência" },
  { id: "profile-projects", label: "Projetos" },
  { id: "profile-skills", label: "Competências" },
  { id: "profile-education", label: "Formação e cursos" },
  { id: "profile-certifications", label: "Certificações" },
  { id: "profile-languages", label: "Idiomas" },
] as const;

const LEAVE_MESSAGE =
  "Algumas alterações do perfil não puderam ser salvas. Sair agora descarta essas alterações.";

/** Espera após a última edição antes do salvamento automático. */
const AUTOSAVE_DELAY_MS = 1500;

type Waiter = {
  write: ProfileWrite;
  resolve: (document: ProfileDocument) => void;
  reject: (error: unknown) => void;
};

/**
 * Registro das seções com rascunho: alimenta "Salvar tudo" e os avisos ao
 * sair da tela ou fechar a janela com alterações pendentes.
 */
function useDraftRegistry() {
  const entries = useRef(new Map<string, DraftEntry>());
  const [dirtyIds, setDirtyIds] = useState<string[]>([]);
  const registry = useMemo<DraftRegistry>(
    () => ({
      update(entry) {
        entries.current.set(entry.id, entry);
        setDirtyIds((current) => {
          const listed = current.includes(entry.id);
          if (entry.dirty === listed) return current;
          return entry.dirty
            ? [...current, entry.id]
            : current.filter((id) => id !== entry.id);
        });
      },
      remove(id) {
        entries.current.delete(id);
        setDirtyIds((current) => current.filter((item) => item !== id));
      },
    }),
    [],
  );
  const ordered = NAV_ITEMS.map((item) => item.id).filter((id) =>
    dirtyIds.includes(id),
  );
  return { registry, entries, dirtyIds: ordered };
}

/** Seção visível no momento, para destacar a navegação lateral. */
function useActiveSection(ready: boolean) {
  const [active, setActive] = useState<string>(NAV_ITEMS[0].id);
  useEffect(() => {
    if (!ready || typeof IntersectionObserver === "undefined") return;
    const visible = new Map<string, number>();
    const observer = new IntersectionObserver(
      (records) => {
        for (const record of records) {
          visible.set(
            record.target.id,
            record.isIntersecting ? record.intersectionRatio : 0,
          );
        }
        const first = NAV_ITEMS.find((item) => (visible.get(item.id) ?? 0) > 0);
        if (first) setActive(first.id);
      },
      { rootMargin: "-10% 0px -55% 0px", threshold: [0, 0.01, 0.25] },
    );
    for (const item of NAV_ITEMS) {
      const element = document.getElementById(item.id);
      if (element) observer.observe(element);
    }
    return () => observer.disconnect();
  }, [ready]);
  return active;
}

function sectionCount(document: ProfileDocument, id: string): number | null {
  switch (id) {
    case "profile-directions":
      return document.directions.length;
    case "profile-experiences":
      return document.experiences.length;
    case "profile-projects":
      return document.projects.length;
    case "profile-skills":
      return document.skills.length;
    case "profile-education":
      return document.educations.length;
    case "profile-certifications":
      return document.certifications.length;
    case "profile-languages":
      return document.languages.length;
    default:
      return null;
  }
}

/**
 * Ao sair da tela ou fechar a janela, salva o que estiver pendente. Só
 * pergunta se algo não pôde ser salvo (campo inválido, conflito, erro).
 */
function useLeaveGuards(dirty: boolean, flush: () => Promise<boolean>) {
  const dirtyRef = useRef(dirty);
  dirtyRef.current = dirty;
  const flushRef = useRef(flush);
  flushRef.current = flush;
  useBlocker({
    shouldBlockFn: async () => {
      if (!dirtyRef.current) return false;
      if (await flushRef.current()) return false;
      return !window.confirm(LEAVE_MESSAGE);
    },
    enableBeforeUnload: () => dirtyRef.current,
  });
  useEffect(() => {
    if (!dirty) return;
    let unlisten: (() => void) | undefined;
    let disposed = false;
    try {
      void getCurrentWindow()
        .onCloseRequested(async (event) => {
          if (await flushRef.current()) return;
          if (!window.confirm(LEAVE_MESSAGE)) event.preventDefault();
        })
        .then((stop) => {
          if (disposed) stop();
          else unlisten = stop;
        })
        .catch(() => undefined);
    } catch {
      // Fora do Tauri (testes no navegador) não há janela nativa.
    }
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [dirty]);
}

function formatUpdatedAt(value: number | null) {
  if (value === null) return "Perfil ainda não salvo";
  return `Atualizado em ${new Intl.DateTimeFormat("pt-BR", {
    dateStyle: "short",
    timeStyle: "short",
  }).format(value)}`;
}

export function ProfilePage() {
  const queryClient = useQueryClient();
  const profile = useQuery({
    queryKey: PROFILE_QUERY_KEY,
    queryFn: getProfile,
    networkMode: "always",
    retry: 0,
    staleTime: Number.POSITIVE_INFINITY,
  });

  // Revisão que esta tela conhece; distingue nossos salvamentos de
  // alterações feitas em outra janela ou pela tela de Configurações.
  const tracker = useRef(new RevisionTracker());
  const [baseline, setBaseline] = useState<{
    document: ProfileDocument;
    loadKey: number;
  } | null>(null);
  const [saving, setSaving] = useState(false);
  const [savedAt, setSavedAt] = useState<number | null>(null);
  const [blocked, setBlocked] = useState(false);
  const [conflict, setConflict] = useState(false);
  const [externalChange, setExternalChange] = useState(false);
  const [listenerError, setListenerError] = useState(false);
  // Patch de importação aceito na revisão; cada seção aplica uma vez por seq.
  const [patch, setPatch] = useState<ImportPatch | null>(null);
  const patchSeq = useRef(0);

  const { registry, entries, dirtyIds } = useDraftRegistry();
  const dirtyRef = useRef(dirtyIds);
  dirtyRef.current = dirtyIds;
  const conflictRef = useRef(conflict);
  conflictRef.current = conflict;

  useEffect(() => {
    if (profile.data && baseline === null) {
      tracker.current.load(profile.data.revision);
      setBaseline({ document: profile.data, loadKey: 1 });
    }
  }, [profile.data, baseline]);

  const reload = useCallback(async () => {
    const document = await queryClient.fetchQuery({
      queryKey: PROFILE_QUERY_KEY,
      queryFn: getProfile,
      networkMode: "always",
      staleTime: 0,
    });
    tracker.current.load(document.revision);
    setConflict(false);
    setExternalChange(false);
    setBlocked(false);
    // Recarregar remonta as seções: o patch já aplicado não deve voltar.
    setPatch(null);
    setBaseline((current) => ({
      document,
      loadKey: (current?.loadKey ?? 0) + 1,
    }));
  }, [queryClient]);

  const reloadRef = useRef(reload);
  reloadRef.current = reload;
  // Alteração externa: sem edições pendentes recarrega sozinho; com edições,
  // avisa e só recarrega se a pessoa pedir.
  const onExternalChange = useCallback(() => {
    if (dirtyRef.current.length === 0) void reloadRef.current();
    else setExternalChange(true);
  }, []);

  // Seções em coleta: cada save() entra no mesmo envio.
  const collecting = useRef<Waiter[] | null>(null);

  const send = useCallback(
    async (waiters: Waiter[]) => {
      if (waiters.length === 0) return;
      const expected = tracker.current.known;
      if (expected === null) {
        const error = new Error("O perfil ainda não foi carregado.");
        for (const waiter of waiters) waiter.reject(error);
        return;
      }
      tracker.current.start();
      let external = false;
      try {
        const document = await saveProfileBundle(
          expected,
          waiters.map((waiter) => waiter.write),
        );
        external = tracker.current.finish(document.revision);
        queryClient.setQueryData(PROFILE_QUERY_KEY, document);
        for (const waiter of waiters) waiter.resolve(document);
      } catch (error) {
        external = tracker.current.finish();
        if (isIpcError(error) && error.code === "revision_conflict") {
          setConflict(true);
        }
        for (const waiter of waiters) waiter.reject(error);
      }
      if (external) onExternalChange();
    },
    [queryClient, onExternalChange],
  );

  const save = useCallback(
    (write: ProfileWrite) =>
      new Promise<ProfileDocument>((resolve, reject) => {
        const waiter = { write, resolve, reject };
        if (collecting.current) collecting.current.push(waiter);
        else void send([waiter]);
      }),
    [send],
  );

  // Um salvamento por vez; pedidos durante um envio entram na fila.
  const queue = useRef<Promise<boolean>>(Promise.resolve(true));
  const saveAll = useCallback(
    (silent: boolean): Promise<boolean> => {
      const run = async () => {
        const ids = dirtyRef.current;
        if (ids.length === 0) return true;
        if (conflictRef.current) return false;
        setSaving(true);
        const waiters: Waiter[] = [];
        collecting.current = waiters;
        let results: Promise<boolean>[];
        try {
          // As seções chamam save() de forma síncrona: tudo entra em `waiters`.
          results = ids.map(
            (id) =>
              entries.current.get(id)?.save(silent) ?? Promise.resolve(true),
          );
        } finally {
          collecting.current = null;
        }
        await send(waiters);
        const ok = (await Promise.all(results)).every(Boolean);
        setSaving(false);
        setBlocked(!ok);
        if (ok) setSavedAt(Date.now());
        else if (!silent) {
          const failed = ids.find((id) => entries.current.get(id)?.dirty);
          if (failed)
            document
              .getElementById(failed)
              ?.scrollIntoView({ behavior: "smooth", block: "start" });
        }
        return ok;
      };
      queue.current = queue.current.then(run, run);
      return queue.current;
    },
    [entries, send],
  );

  const discardAll = useCallback(() => {
    for (const id of dirtyIds) entries.current.get(id)?.discard();
    setBlocked(false);
  }, [dirtyIds, entries]);

  const applyImport = useCallback((review: ImportReview) => {
    patchSeq.current += 1;
    setPatch(reviewToPatch(review, patchSeq.current));
  }, []);

  useLeaveGuards(dirtyIds.length > 0, () => saveAll(false));

  // Autosave: reinicia a espera a cada edição dentro das seções.
  const timer = useRef<number | undefined>(undefined);
  const scheduleAutosave = useCallback(() => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      if (dirtyRef.current.length > 0 && !conflictRef.current)
        void saveAll(true);
    }, AUTOSAVE_DELAY_MS);
  }, [saveAll]);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  // Mudanças que não passam por digitação (importação, descartar) também.
  const pendingKey = dirtyIds.join(",");
  useEffect(() => {
    if (pendingKey !== "") scheduleAutosave();
  }, [pendingKey, scheduleAutosave]);
  // "Salvo" some depois de alguns segundos.
  useEffect(() => {
    if (savedAt === null) return;
    const id = window.setTimeout(() => setSavedAt(null), 2500);
    return () => window.clearTimeout(id);
  }, [savedAt]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void listen<number>(PROFILE_CHANGED_EVENT, (event) => {
      if (tracker.current.observe(event.payload)) onExternalChange();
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
  }, [onExternalChange]);

  const latest = profile.data ?? baseline?.document;
  // Editar continua liberado durante o salvamento; só um conflito trava.
  const locked = conflict;
  const pending = dirtyIds.length;
  const activeSection = useActiveSection(baseline !== null);
  const titles = dirtyIds
    .map((id) => NAV_ITEMS.find((item) => item.id === id)?.label)
    .filter(Boolean)
    .join(", ");

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (pending > 0 && !locked) void saveAll(false);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pending, locked, saveAll]);

  return (
    <DraftRegistryContext.Provider value={registry}>
      <div className="profile-page">
        <div className="page-title-row">
          <div>
            <p className="eyebrow">PERFIL LOCAL</p>
            <h1>Meu contexto</h1>
            <p className="page-lede">
              Base do matching e dos currículos, guardada só neste computador.
              Alterações são salvas sozinhas pouco depois de você editar.
            </p>
          </div>
          <span className="profile-updated">
            {latest ? formatUpdatedAt(latest.updatedAt) : ""}
          </span>
        </div>

        {profile.isPending && (
          <div className="query-state" role="status">
            Carregando perfil local…
          </div>
        )}
        {profile.isError && (
          <div className="query-error" role="alert">
            <AlertCircle size={16} />
            {getIpcErrorMessage(profile.error)}
          </div>
        )}
        {(conflict || externalChange) && (
          <div className="query-error profile-conflict" role="alert">
            <AlertCircle size={16} />
            <span>
              {conflict
                ? "O perfil mudou depois que esta tela foi carregada. Nada foi sobrescrito."
                : "O perfil foi alterado em outra janela."}{" "}
              {pending > 0
                ? "Suas edições pendentes continuam na tela; recarregar as descarta."
                : ""}
            </span>
            <Button
              className="secondary-button"
              type="button"
              onClick={() => {
                if (
                  pending === 0 ||
                  window.confirm(
                    "Recarregar o perfil descarta as edições não salvas desta tela. Continuar?",
                  )
                )
                  void reload();
              }}
            >
              <RefreshCw size={14} />
              Recarregar perfil
            </Button>
          </div>
        )}
        {listenerError && (
          <p className="query-error" role="status">
            Avisos de alteração externa indisponíveis.
          </p>
        )}

        {baseline && latest && (
          <div className="profile-layout">
            <nav className="profile-nav" aria-label="Seções do perfil">
              {NAV_ITEMS.map((item) => {
                const count = sectionCount(latest, item.id);
                const unsaved = dirtyIds.includes(item.id);
                return (
                  <a
                    key={item.id}
                    href={`#${item.id}`}
                    className={item.id === activeSection ? "active" : undefined}
                    aria-current={
                      item.id === activeSection ? "location" : undefined
                    }
                  >
                    <span>{item.label}</span>
                    {unsaved && (
                      <span
                        className="profile-nav-dirty"
                        title="Alterações não salvas"
                      >
                        <span className="sr-only">(não salvo)</span>
                      </span>
                    )}
                    {count !== null && (
                      <span className="profile-nav-count">{count}</span>
                    )}
                  </a>
                );
              })}
              <p className="profile-privacy-note">
                <ShieldCheck size={13} />
                <span>
                  Privacidade por item: <strong>Sem IA</strong> nunca entra no
                  contexto de IA; <strong>Privado</strong> não sai do perfil.
                </span>
              </p>
            </nav>
            <div
              className="profile-sections"
              key={baseline.loadKey}
              onInputCapture={scheduleAutosave}
              onClickCapture={scheduleAutosave}
              onKeyUpCapture={scheduleAutosave}
            >
              <SenioritySection
                document={baseline.document}
                save={save}
                locked={locked}
                patch={patch}
              />
              <ImportPanel
                document={latest}
                locked={locked}
                onApply={applyImport}
              />
              <BasicsSection
                document={baseline.document}
                save={save}
                locked={locked}
                patch={patch}
              />
              <DirectionsSection
                document={baseline.document}
                save={save}
                locked={locked}
                patch={patch}
              />
              <PreferencesSection
                document={baseline.document}
                save={save}
                locked={locked}
                patch={patch}
              />
              <ExperiencesSection
                document={baseline.document}
                save={save}
                locked={locked}
                patch={patch}
              />
              <ProjectsSection
                document={baseline.document}
                save={save}
                locked={locked}
                patch={patch}
              />
              <SkillsSection
                document={baseline.document}
                save={save}
                locked={locked}
                patch={patch}
              />
              <EducationSection
                document={baseline.document}
                save={save}
                locked={locked}
                patch={patch}
              />
              <CertificationsSection
                document={baseline.document}
                save={save}
                locked={locked}
                patch={patch}
              />
              <LanguagesSection
                document={baseline.document}
                save={save}
                locked={locked}
                patch={patch}
              />
            </div>
          </div>
        )}

        {(pending > 0 || saving || savedAt !== null) && (
          <section
            className="profile-savebar"
            aria-label="Salvamento do perfil"
            aria-live="polite"
            data-state={saving ? "saving" : pending > 0 ? "pending" : "saved"}
          >
            {saving ? (
              <LoaderCircle
                className="profile-savebar-icon spin"
                size={15}
                aria-hidden="true"
              />
            ) : pending > 0 ? (
              <span className="profile-savebar-dot" aria-hidden="true" />
            ) : (
              <Check
                className="profile-savebar-icon"
                size={15}
                aria-hidden="true"
              />
            )}
            <p>
              <strong>
                {saving
                  ? "Salvando…"
                  : pending === 0
                    ? "Tudo salvo"
                    : blocked
                      ? "Há campos a revisar antes de salvar"
                      : pending === 1
                        ? "1 seção com alterações"
                        : `${pending} seções com alterações`}
              </strong>
              {pending > 0 && !saving && <span>{titles}</span>}
            </p>
            {pending > 0 && (
              <>
                <Button
                  className="secondary-button"
                  type="button"
                  disabled={saving}
                  onClick={() => {
                    if (
                      window.confirm(
                        "Descartar todas as alterações não salvas?",
                      )
                    ) {
                      discardAll();
                    }
                  }}
                >
                  Descartar
                </Button>
                <Button
                  className="secondary-button primary"
                  type="button"
                  disabled={saving || locked}
                  onClick={() => void saveAll(false)}
                  aria-keyshortcuts="Control+S"
                >
                  <Save size={14} />
                  Salvar tudo
                  <kbd>Ctrl S</kbd>
                </Button>
              </>
            )}
          </section>
        )}
      </div>
    </DraftRegistryContext.Provider>
  );
}
