import type { CatalogEntry, SourceCatalog } from "@/lib/tauri";

/** Fontes marcadas ao abrir: todas do catálogo que ainda não estão ativas. */
export function defaultSelection(catalog: SourceCatalog): Set<string> {
  // Fontes globais (quase só vagas de fora) não vêm marcadas.
  return new Set(
    catalog.entries
      .filter(
        (entry) =>
          !entry.active && !entry.optIn && entry.brazilCoverage !== "global",
      )
      .map((entry) => entry.key),
  );
}

/** Aviso curto sobre a cobertura no Brasil (null quando é só Brasil). */
export function coverageNote(entry: CatalogEntry): string | null {
  if (entry.adapter === "gupy")
    return "Sem API oficial: o Scout lê a página pública da empresa na Gupy, com poucas consultas. Vem desmarcada; marque se quiser.";
  if (entry.brazilCoverage === "global")
    return 'Quase só vagas de fora do Brasil; com o filtro "Somente Brasil" sobra muito pouco.';
  if (entry.brazilCoverage === "mixed")
    return 'Brasil e exterior: com "Somente Brasil", só as do Brasil aparecem.';
  return null;
}

export function groupEntries(entries: CatalogEntry[]) {
  return {
    apis: entries.filter((entry) => entry.kind === "api"),
    companies: entries.filter((entry) => entry.kind === "company"),
  };
}

function plural(count: number, one: string, many: string) {
  return `${count} ${count === 1 ? one : many}`;
}

/** Resumo, em uma frase, do que será consultado ao confirmar. */
export function selectionSummary(
  catalog: SourceCatalog,
  selected: Set<string>,
): string {
  const chosen = catalog.entries.filter((entry) => selected.has(entry.key));
  if (chosen.length === 0) return "Nenhuma fonte escolhida.";
  const { apis, companies } = groupEntries(chosen);
  const parts: string[] = [];
  if (apis.length > 0)
    parts.push(
      plural(apis.length, "site de vagas remotas", "sites de vagas remotas"),
    );
  if (companies.length > 0)
    parts.push(
      plural(companies.length, "página de empresa", "páginas de empresas"),
    );
  return `Vou consultar ${parts.join(" e ")}, guardar só as vagas com os seus cargos e ordenar pela compatibilidade com o seu perfil.`;
}

/** Sem cargo no perfil não há o que buscar. */
export function missingProfile(catalog: SourceCatalog): boolean {
  return catalog.roles.length === 0;
}
