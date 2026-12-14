import type {
  JobPreferences,
  ProfileBasics,
  ProfileSection,
  ProfileWrite,
  Seniority,
} from "./api.ts";

export type ProfileBundle = {
  basics?: ProfileBasics;
  /** Seletor do topo; os dados pessoais em lote não mexem na senioridade. */
  seniority?: { value: Seniority | null };
  preferences?: JobPreferences;
  sections: ProfileSection[];
};

/** Junta as alterações de várias seções num único salvamento. */
export function toBundle(writes: readonly ProfileWrite[]): ProfileBundle {
  const bundle: ProfileBundle = { sections: [] };
  for (const write of writes) {
    if (write.kind === "basics") bundle.basics = write.basics;
    else if (write.kind === "seniority")
      bundle.seniority = { value: write.seniority };
    else if (write.kind === "preferences")
      bundle.preferences = write.preferences;
    else {
      // A mesma seção duas vezes: vale a última versão.
      bundle.sections = bundle.sections.filter(
        (section) => section.kind !== write.section.kind,
      );
      bundle.sections.push(write.section);
    }
  }
  return bundle;
}

/**
 * Acompanha a revisão do perfil que esta tela conhece e decide se um evento
 * "perfil alterado" veio de fora. O backend emite o evento antes de responder
 * ao salvamento, então eventos que chegam com um salvamento desta tela em
 * andamento só são julgados quando ele termina: o da própria gravação traz a
 * revisão devolvida e é ignorado.
 */
export class RevisionTracker {
  known: number | null = null;
  private inFlight = 0;
  private pending: number[] = [];

  /** Revisão carregada ou recarregada do banco. */
  load(revision: number) {
    this.known = revision;
    this.pending = [];
  }

  start() {
    this.inFlight += 1;
  }

  /** Fim de um salvamento; devolve true se houve alteração externa. */
  finish(savedRevision?: number): boolean {
    this.inFlight = Math.max(0, this.inFlight - 1);
    if (savedRevision !== undefined) this.known = savedRevision;
    if (this.inFlight > 0) return false;
    const external = this.pending.some((revision) => revision !== this.known);
    this.pending = [];
    return external;
  }

  /** Evento recebido; devolve true se é alteração externa. */
  observe(revision: number): boolean {
    if (this.inFlight > 0) {
      this.pending.push(revision);
      return false;
    }
    return this.known !== null && revision !== this.known;
  }
}
