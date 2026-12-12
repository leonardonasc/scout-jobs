import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useBlocker } from "@tanstack/react-router";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AlertCircle, RefreshCw, Save, ShieldCheck } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage, isIpcError } from "@/lib/tauri";
import {
  getProfile,
  PROFILE_CHANGED_EVENT,
  type ProfileDocument,
  type ProfileWrite,
  saveProfile,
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
import {
  BasicsSection,
  CertificationsSection,
  DirectionsSection,
  EducationSection,
  ExperiencesSection,
  LanguagesSection,
  PreferencesSection,
  ProjectsSection,
  SkillsSection,
} from "./sections.tsx";

const PROFILE_QUERY_KEY = ["profile"] as const;

const NAV_ITEMS = [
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
  "Há alterações não salvas no perfil. Sair agora descarta essas alterações.";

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

function useLeaveGuards(dirty: boolean) {
  const dirtyRef = useRef(dirty);
  dirtyRef.current = dirty;
  useBlocker({
    shouldBlockFn: () => dirtyRef.current && !window.confirm(LEAVE_MESSAGE),
    enableBeforeUnload: () => dirtyRef.current,
  });
  useEffect(() => {
    if (!dirty) return;
    let unlisten: (() => void) | undefined;
    let disposed = false;
    try {
      void getCurrentWindow()
        .onCloseRequested((event) => {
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

  // Revisão sobre a qual os rascunhos desta tela foram montados. Só avança
  // com saves desta tela; qualquer alteração externa gera conflito no backend.
  const knownRevision = useRef<number | null>(null);
  const [baseline, setBaseline] = useState<{
    document: ProfileDocument;
    loadKey: number;
  } | null>(null);
  const [saving, setSaving] = useState(false);
  const [conflict, setConflict] = useState(false);
  const [externalChange, setExternalChange] = useState(false);
  const [listenerError, setListenerError] = useState(false);
  // Patch de importação aceito na revisão; cada seção aplica uma vez por seq.
  const [patch, setPatch] = useState<ImportPatch | null>(null);
  const patchSeq = useRef(0);

  const { registry, entries, dirtyIds } = useDraftRegistry();
  const [savingAll, setSavingAll] = useState(false);
  useLeaveGuards(dirtyIds.length > 0);

  const saveAll = useCallback(async () => {
    setSavingAll(true);
    try {
      for (const id of dirtyIds) {
        const entry = entries.current.get(id);
        if (!entry?.dirty) continue;
        const ok = await entry.save();
        if (!ok) {
          document
            .getElementById(id)
            ?.scrollIntoView({ behavior: "smooth", block: "start" });
          return;
        }
      }
    } finally {
      setSavingAll(false);
    }
  }, [dirtyIds, entries]);

  const discardAll = useCallback(() => {
    for (const id of dirtyIds) entries.current.get(id)?.discard();
  }, [dirtyIds, entries]);

  const applyImport = useCallback((review: ImportReview) => {
    patchSeq.current += 1;
    setPatch(reviewToPatch(review, patchSeq.current));
  }, []);

  useEffect(() => {
    if (profile.data && baseline === null) {
      knownRevision.current = profile.data.revision;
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
    knownRevision.current = document.revision;
    setConflict(false);
    setExternalChange(false);
    // Recarregar remonta as seções: o patch já aplicado não deve voltar.
    setPatch(null);
    setBaseline((current) => ({
      document,
      loadKey: (current?.loadKey ?? 0) + 1,
    }));
  }, [queryClient]);

  const save = useCallback(
    async (write: ProfileWrite) => {
      if (knownRevision.current === null) {
        throw new Error("O perfil ainda não foi carregado.");
      }
      setSaving(true);
      try {
        const document = await saveProfile(knownRevision.current, write);
        knownRevision.current = document.revision;
        queryClient.setQueryData(PROFILE_QUERY_KEY, document);
        return document;
      } catch (error) {
        if (isIpcError(error) && error.code === "revision_conflict") {
          setConflict(true);
        }
        throw error;
      } finally {
        setSaving(false);
      }
    },
    [queryClient],
  );

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void listen<number>(PROFILE_CHANGED_EVENT, (event) => {
      if (event.payload !== knownRevision.current) setExternalChange(true);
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
  }, []);

  const latest = profile.data ?? baseline?.document;
  const locked = saving || conflict;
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
        if (pending > 0 && !savingAll && !locked) void saveAll();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pending, savingAll, locked, saveAll]);

  return (
    <DraftRegistryContext.Provider value={registry}>
      <div className="profile-page">
        <div className="page-title-row">
          <div>
            <p className="eyebrow">PERFIL LOCAL</p>
            <h1>Meu contexto</h1>
            <p className="page-lede">
              Base do matching e dos currículos, guardada só neste computador.
              Alterações ficam como rascunho até você salvar.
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
              Recarregar descarta as edições não salvas desta tela.
            </span>
            <Button
              className="secondary-button"
              type="button"
              onClick={() => void reload()}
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
            <div className="profile-sections" key={baseline.loadKey}>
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
                latest={latest}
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

        {pending > 0 && (
          <section
            className="profile-savebar"
            aria-label="Alterações não salvas"
            aria-live="polite"
          >
            <span className="profile-savebar-dot" aria-hidden="true" />
            <p>
              <strong>
                {pending === 1
                  ? "1 seção com alterações não salvas"
                  : `${pending} seções com alterações não salvas`}
              </strong>
              <span>{titles}</span>
            </p>
            <Button
              className="secondary-button"
              type="button"
              disabled={savingAll}
              onClick={() => {
                if (
                  window.confirm("Descartar todas as alterações não salvas?")
                ) {
                  discardAll();
                }
              }}
            >
              Descartar tudo
            </Button>
            <Button
              className="secondary-button primary"
              type="button"
              disabled={savingAll || locked}
              onClick={() => void saveAll()}
              aria-keyshortcuts="Control+S"
            >
              <Save size={14} />
              {savingAll ? "Salvando…" : "Salvar tudo"}
              <kbd>Ctrl S</kbd>
            </Button>
          </section>
        )}
      </div>
    </DraftRegistryContext.Provider>
  );
}
