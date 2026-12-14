import type { CatalogEntry, SourceCatalog } from "@/lib/tauri";

/** Fontes marcadas ao abrir: todas do catálogo que ainda não estão ativas. */
export function defaultSelection(catalog: SourceCatalog): Set<string> {
  return new Set(
    catalog.entries.filter((entry) => !entry.active).map((entry) => entry.key),
  );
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

const SENIORITY_LABEL: Record<string, string> = {
  internship: "Estágio",
  trainee: "Trainee",
  junior: "Júnior",
  mid: "Pleno",
  senior: "Sênior",
  lead: "Especialista ou liderança",
};

/** Frase sobre o filtro de senioridade da busca. */
export function senioritySummary(catalog: SourceCatalog): string {
  const names = catalog.seniorities.map(
    (value) => SENIORITY_LABEL[value] ?? value,
  );
  if (names.length === 0)
    return "Senioridade não informada: vagas de qualquer nível entram, e a compatibilidade não pontua senioridade.";
  const own = catalog.seniority ? SENIORITY_LABEL[catalog.seniority] : null;
  const list =
    names.length === 1
      ? names[0]
      : `${names.slice(0, -1).join(", ")} e ${names[names.length - 1]}`;
  return own
    ? `Sua senioridade: ${own}. Entram vagas ${list}, além das que não dizem o nível.`
    : `Entram vagas ${list}, além das que não dizem o nível.`;
}

/** Sem cargo no perfil não há o que buscar. */
export function missingProfile(catalog: SourceCatalog): boolean {
  return catalog.roles.length === 0;
}
