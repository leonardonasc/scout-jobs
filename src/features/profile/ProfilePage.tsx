import { useQuery, useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { AlertCircle, RefreshCw, ShieldCheck } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage, isIpcError } from "@/lib/tauri";
import {
  getProfile,
  PROFILE_CHANGED_EVENT,
  type ProfileDocument,
  type ProfileWrite,
  saveProfile,
} from "./api.ts";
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

  return (
    <div className="profile-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">PERFIL LOCAL</p>
          <h1>Meu contexto</h1>
          <p className="page-lede">
            Base do matching e dos currículos. Cada seção é salva separadamente,
            só neste computador.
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
            {NAV_ITEMS.map((item) => (
              <a key={item.id} href={`#${item.id}`}>
                {item.label}
              </a>
            ))}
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
    </div>
  );
}
