export type FirstRunStep = {
  key: "profile" | "sources" | "jobs";
  title: string;
  detail: string;
  done: boolean;
  to: "/profile" | "/sources/find" | "/jobs";
  action: string;
};

export type FirstRunInput = {
  fullName: string | null | undefined;
  experiences: number;
  skills: number;
  activeSources: number;
  jobs: number;
};

/** Primeiros passos, na ordem em que fazem sentido para quem acabou de instalar. */
export function firstRunSteps(input: FirstRunInput): FirstRunStep[] {
  const profileDone =
    Boolean(input.fullName?.trim()) && input.experiences + input.skills > 0;
  return [
    {
      key: "profile",
      title: "Conte quem você é",
      detail:
        "Nome, experiências e competências. Dá para importar do seu currículo em PDF ou DOCX.",
      done: profileDone,
      to: "/profile",
      action: "Abrir meu contexto",
    },
    {
      key: "sources",
      title: "Escolha onde procurar",
      detail:
        "Ative fontes públicas de vagas. O Scout coleta ao abrir e a cada hora.",
      done: input.activeSources > 0,
      to: "/sources/find",
      action: "Encontrar fontes",
    },
    {
      key: "jobs",
      title: "Veja as vagas que combinam",
      detail: "A lista mostra a compatibilidade de cada vaga com o seu perfil.",
      done: input.jobs > 0,
      to: "/jobs",
      action: "Ver vagas",
    },
  ];
}

export function isFirstRun(steps: FirstRunStep[]): boolean {
  return steps.some((step) => !step.done);
}

/** Próximos compromissos: futuros, não cancelados, mais próximos primeiro. */
export function upcoming<
  T extends { startsAt: number; cancelledAt: number | null },
>(events: T[], now: number, limit = 3): T[] {
  return events
    .filter((event) => event.cancelledAt === null && event.startsAt >= now)
    .sort((a, b) => a.startsAt - b.startsAt)
    .slice(0, limit);
}
