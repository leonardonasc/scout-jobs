import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { AlertCircle, CheckCircle2, Search } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  activateCatalogSources,
  type CatalogEntry,
  getIpcErrorMessage,
  getSourceCatalog,
} from "@/lib/tauri";
import {
  defaultSelection,
  groupEntries,
  missingProfile,
  selectionSummary,
  senioritySummary,
} from "./findModel";

function hours(seconds: number) {
  const value = Math.round(seconds / 3600);
  return value === 1 ? "a cada hora" : `a cada ${value} horas`;
}

function SourceOption({
  entry,
  checked,
  onToggle,
}: {
  entry: CatalogEntry;
  checked: boolean;
  onToggle: (key: string, value: boolean) => void;
}) {
  const id = useId();
  return (
    <li>
      <label className="settings-toggle" htmlFor={id}>
        <input
          id={id}
          className="settings-toggle-input"
          type="checkbox"
          checked={checked}
          onChange={(event) => onToggle(entry.key, event.target.checked)}
        />
        <span>
          <strong>{entry.name}</strong>
          {entry.active && <span className="find-active"> · já ativa</span>}
          <small className="settings-toggle-note">
            {entry.description} Consulta {hours(entry.intervalSeconds)}.
          </small>
          {entry.terms && (
            <small className="settings-toggle-note">
              Termos de uso: {entry.terms}
            </small>
          )}
        </span>
      </label>
    </li>
  );
}

/**
 * Primeiro uso: com o currículo importado (ou o perfil preenchido), ativa as
 * fontes do catálogo em um passo e já começa a buscar vagas pelos cargos.
 */
export function FindJobsPage() {
  const queryClient = useQueryClient();
  const catalog = useQuery({
    queryKey: ["source-catalog"],
    queryFn: getSourceCatalog,
  });
  const [selected, setSelected] = useState<Set<string> | null>(null);
  useEffect(() => {
    if (catalog.data && selected === null)
      setSelected(defaultSelection(catalog.data));
  }, [catalog.data, selected]);
  const activate = useMutation({
    mutationFn: (keys: string[]) => activateCatalogSources(keys),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["sources"] });
      void queryClient.invalidateQueries({ queryKey: ["source-catalog"] });
      void queryClient.invalidateQueries({ queryKey: ["scheduler-status"] });
    },
  });

  const data = catalog.data;
  const chosen = selected ?? new Set<string>();
  const toggle = (key: string, value: boolean) => {
    const next = new Set(chosen);
    if (value) next.add(key);
    else next.delete(key);
    setSelected(next);
  };
  const groups = data ? groupEntries(data.entries) : null;
  const noProfile = data ? missingProfile(data) : false;

  return (
    <div className="activity-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">VAGAS</p>
          <h1>Encontrar vagas para o seu perfil</h1>
          <p className="page-lede">
            O Scout já vem com sites de vagas gratuitos e páginas de carreira de
            empresas. Confirme abaixo e a busca começa agora, repetindo sozinha
            a cada hora.
          </p>
        </div>
      </div>

      {catalog.isPending && (
        <div className="query-state" role="status">
          Lendo seu perfil e as fontes disponíveis…
        </div>
      )}
      {catalog.isError && (
        <div className="query-error" role="alert">
          <AlertCircle size={16} /> {getIpcErrorMessage(catalog.error)}
        </div>
      )}

      {data && (
        <section className="activity-card" aria-label="O que vou procurar">
          <h2 className="activity-title">O que vou procurar</h2>
          {noProfile ? (
            <div className="find-missing">
              <p>
                Ainda não sei quais cargos procurar. Importe seu currículo no
                Perfil (ou informe um cargo desejado) e volte aqui.
              </p>
              <Link className="secondary-button primary" to="/profile">
                Importar currículo
              </Link>
            </div>
          ) : (
            <>
              <p className="activity-meta">
                Cargos do seu perfil (só vagas com esses cargos no título ficam
                guardadas):
              </p>
              <ul className="skill-chips" aria-label="Cargos">
                {data.roles.map((role) => (
                  <li key={role} className="skill-chip find-chip">
                    {role}
                  </li>
                ))}
              </ul>
              {data.searchTerms.length > 0 && (
                <p className="activity-meta">
                  Nos sites com busca, os termos enviados são:{" "}
                  {data.searchTerms.map((term) => `“${term}”`).join(", ")}. Nada
                  mais sobre você sai do computador.
                </p>
              )}
              <p className="activity-meta">
                {senioritySummary(data)}{" "}
                <Link to="/profile">Alterar em Meu contexto</Link>
              </p>
              {data.skills.length > 0 && (
                <p className="activity-meta">
                  Habilidades usadas para ordenar por compatibilidade:{" "}
                  {data.skills.join(", ")}.
                </p>
              )}
            </>
          )}
        </section>
      )}

      {data && groups && (
        <section className="activity-card" aria-label="Onde procurar">
          <h2 className="activity-title">Onde procurar</h2>
          <fieldset className="find-group">
            <legend>
              Sites de vagas remotas (APIs públicas, sem cadastro)
            </legend>
            <ul className="find-list">
              {groups.apis.map((entry) => (
                <SourceOption
                  key={entry.key}
                  entry={entry}
                  checked={chosen.has(entry.key)}
                  onToggle={toggle}
                />
              ))}
            </ul>
          </fieldset>
          <fieldset className="find-group">
            <legend>Páginas de carreira de empresas</legend>
            <ul className="find-list">
              {groups.companies.map((entry) => (
                <SourceOption
                  key={entry.key}
                  entry={entry}
                  checked={chosen.has(entry.key)}
                  onToggle={toggle}
                />
              ))}
            </ul>
          </fieldset>
          <p className="activity-meta">
            Lista conferida em {data.checkedAt.split("-").reverse().join("/")}.
            Cada vaga mostra de onde veio e abre no site original. Você pode
            desativar qualquer fonte depois em Fontes.
          </p>
        </section>
      )}

      {data && (
        <section className="activity-card" aria-label="Confirmar">
          <p role="status">{selectionSummary(data, chosen)}</p>
          <div className="activity-actions">
            <Button
              className="secondary-button primary"
              type="button"
              disabled={
                noProfile ||
                chosen.size === 0 ||
                activate.isPending ||
                activate.isSuccess
              }
              onClick={() => activate.mutate([...chosen])}
            >
              <Search size={14} />{" "}
              {activate.isPending ? "Ativando…" : "Ativar e buscar"}
            </Button>
          </div>
          {activate.isSuccess && (
            <div className="find-done" role="status">
              <p className="profile-saved">
                <CheckCircle2 size={13} />
                {activate.data.activated === 1
                  ? "1 fonte ativa."
                  : `${activate.data.activated} fontes ativas.`}{" "}
                A primeira busca já começou; as vagas aparecem em Vagas nos
                próximos minutos, uma fonte por vez.
              </p>
              <div className="activity-actions">
                <Link className="secondary-button primary" to="/jobs">
                  Ver vagas
                </Link>
                <Link className="secondary-button" to="/activity">
                  Acompanhar em Atividade
                </Link>
              </div>
            </div>
          )}
          {activate.isError && (
            <p className="inline-error" role="alert">
              <AlertCircle size={14} /> {getIpcErrorMessage(activate.error)}
            </p>
          )}
        </section>
      )}
    </div>
  );
}
