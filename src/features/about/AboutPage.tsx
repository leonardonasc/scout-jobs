import { useMutation, useQuery } from "@tanstack/react-query";
import { FolderOpen, Info } from "lucide-react";
import { useDeferredValue, useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { getHealth, getIpcErrorMessage, openDataFolder } from "@/lib/tauri";

type LicenseEntry = { name: string; version: string; license: string };
type Licenses = { rust: LicenseEntry[]; web: LicenseEntry[] };

/** A lista é carregada só ao abrir esta página (fica fora do pacote principal). */
const loadLicenses = () =>
  import("./licenses.json").then((module) => module.default as Licenses);

export function AboutPage() {
  const searchId = useId();
  const health = useQuery({
    queryKey: ["system", "health"],
    queryFn: getHealth,
    retry: 0,
  });
  const licenses = useQuery({
    queryKey: ["third-party-licenses"],
    queryFn: loadLicenses,
    staleTime: Number.POSITIVE_INFINITY,
  });
  const folder = useMutation({
    networkMode: "always",
    mutationFn: openDataFolder,
  });
  const [search, setSearch] = useState("");
  const term = useDeferredValue(search.trim().toLowerCase());
  const all = licenses.data
    ? [
        ...licenses.data.rust.map((entry) => ({ ...entry, kind: "Rust" })),
        ...licenses.data.web.map((entry) => ({ ...entry, kind: "Web" })),
      ]
    : [];
  const shown = term
    ? all.filter(
        (entry) =>
          entry.name.toLowerCase().includes(term) ||
          entry.license.toLowerCase().includes(term),
      )
    : all;

  return (
    <div className="about-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">SISTEMA</p>
          <h1>Sobre o Scout</h1>
          <p className="page-lede">
            Aplicativo local para encontrar vagas e preparar candidaturas. Sem
            conta, sem assinatura e sem telemetria: seus dados ficam neste
            computador.
          </p>
        </div>
      </div>

      <section
        className="diagnostic-card settings-card"
        aria-labelledby="about-version"
      >
        <div className="card-heading">
          <div className="heading-icon">
            <Info size={15} />
          </div>
          <div>
            <h2 id="about-version">Versão {health.data?.appVersion ?? "…"}</h2>
            <p>
              Atualizações são instaladas manualmente por enquanto: baixe o
              instalador novo e execute. Seus dados são preservados.
            </p>
          </div>
        </div>
        <div className="settings-actions about-body">
          <Button
            className="secondary-button"
            type="button"
            onClick={() => folder.mutate()}
          >
            <FolderOpen size={14} /> Abrir pasta de dados
          </Button>
        </div>
        {folder.error && (
          <p className="query-error inline-error about-body" role="alert">
            {getIpcErrorMessage(folder.error)}
          </p>
        )}
      </section>

      <section
        className="diagnostic-card settings-card"
        aria-labelledby="about-licenses"
      >
        <div className="card-heading">
          <div>
            <h2 id="about-licenses">Licenças de terceiros</h2>
            <p>
              O Scout é feito com software livre. Estas são as bibliotecas
              incluídas no aplicativo e suas licenças.
            </p>
          </div>
        </div>
        <div className="about-body">
          <label className="profile-field" htmlFor={searchId}>
            Buscar biblioteca ou licença
            <input
              id={searchId}
              type="search"
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              autoComplete="off"
              spellCheck={false}
            />
          </label>
          {licenses.isPending ? (
            <p className="resume-hint">Carregando…</p>
          ) : licenses.isError ? (
            <p className="query-error inline-error" role="alert">
              Não foi possível carregar a lista de licenças.
            </p>
          ) : (
            <>
              <p className="resume-hint" role="status">
                {shown.length} de {all.length} bibliotecas
              </p>
              <div className="about-licenses-scroll">
                <table className="settings-compare about-licenses">
                  <caption className="sr-only">
                    Bibliotecas de terceiros e licenças
                  </caption>
                  <thead>
                    <tr>
                      <th scope="col">Biblioteca</th>
                      <th scope="col">Versão</th>
                      <th scope="col">Licença</th>
                      <th scope="col">Tipo</th>
                    </tr>
                  </thead>
                  <tbody>
                    {shown.map((entry) => (
                      <tr key={`${entry.kind}-${entry.name}-${entry.version}`}>
                        <th scope="row">{entry.name}</th>
                        <td>{entry.version}</td>
                        <td>{entry.license}</td>
                        <td>{entry.kind}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </>
          )}
        </div>
      </section>
    </div>
  );
}
