import type { JobSource } from "@/lib/tauri";

export type EmptyReason =
  | "search"
  | "filters"
  | "min-score"
  | "no-sources"
  | "sources-inactive"
  | "never-collected"
  | "collected-nothing";

/**
 * Por que a lista de vagas está vazia. Busca e filtros só explicam o vazio
 * quando existe alguma vaga salva; sem nenhuma, o motivo está nas fontes.
 */
export function emptyReason(input: {
  search: string;
  filtersActive: boolean;
  minScore: number;
  sources: JobSource[] | undefined;
  /** Há alguma vaga salva, sem busca nem filtros? */
  hasAnyJob: boolean;
}): EmptyReason {
  if (input.hasAnyJob) {
    if (input.search.trim()) return "search";
    if (input.filtersActive) return "filters";
    if (input.minScore > 0) return "min-score";
    return "filters";
  }
  const sources = input.sources ?? [];
  if (sources.length === 0) return "no-sources";
  const active = sources.filter(
    (source) => source.status === "active" && source.enabled,
  );
  if (active.length === 0) return "sources-inactive";
  if (active.every((source) => source.lastAttemptAt === null))
    return "never-collected";
  return "collected-nothing";
}

export const EMPTY_TEXT: Record<EmptyReason, { title: string; body: string }> =
  {
    search: {
      title: "Nenhuma vaga corresponde à busca",
      body: "Tente outras palavras ou limpe a busca.",
    },
    filters: {
      title: "Nenhuma vaga com esses filtros",
      body: "Remova algum filtro de senioridade, modalidade ou local.",
    },
    "min-score": {
      title: "Nenhuma vaga acima da compatibilidade mínima",
      body: "Reduza a compatibilidade mínima ou escolha “Mostrar todas”. O corte vale para todas as vagas, inclusive as com análise incompleta ou ainda sem nota.",
    },
    "no-sources": {
      title: "Nenhuma fonte de vagas cadastrada",
      body: "Ative as fontes que já vêm no Scout (sites de vagas gratuitos e páginas de carreira de empresas) e a busca começa pelos cargos do seu perfil. Você também pode importar uma vaga colando o texto ou o link.",
    },
    "sources-inactive": {
      title: "Nenhuma fonte ativa",
      body: "Nenhuma fonte está ativa. Ative as fontes do Scout em um passo ou valide as suas em Fontes para a coleta começar.",
    },
    "never-collected": {
      title: "A primeira coleta ainda não rodou",
      body: "Ela começa sozinha logo depois de abrir o app e repete a cada hora. Acompanhe em Atividade ou colete agora em Fontes.",
    },
    "collected-nothing": {
      title: "As coletas ainda não trouxeram vagas",
      body: "As fontes ativas não tinham vagas que passassem nos filtros de cada fonte. Veja o histórico em Atividade ou ajuste os cargos desejados em Fontes.",
    },
  };
