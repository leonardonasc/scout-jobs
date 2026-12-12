import { Link } from "@tanstack/react-router";
import { Clock3, UserRound } from "lucide-react";

export type PlannedScreen = {
  title: string;
  phase: string;
  summary: string;
  features: string[];
};

/** Tela ainda não implementada: diz o que virá e em qual fase do roadmap. */
export function PlaceholderPage({ screen }: { screen: PlannedScreen }) {
  return (
    <div className="placeholder-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">EM BREVE</p>
          <h1>{screen.title}</h1>
          <p className="page-lede">{screen.summary}</p>
        </div>
        <span className="phase-tag">{screen.phase}</span>
      </div>
      <div className="empty-panel planned-panel">
        <div className="empty-symbol">
          <Clock3 size={20} />
        </div>
        <h2>O que esta tela vai fazer</h2>
        <ul className="planned-list">
          {screen.features.map((feature) => (
            <li key={feature}>{feature}</li>
          ))}
        </ul>
        <p>
          Enquanto isso, mantenha <Link to="/profile">Meu contexto</Link>{" "}
          atualizado: ele é a base do matching e dos currículos.
        </p>
        <Link to="/profile" className="secondary-button planned-link">
          <UserRound size={14} />
          Abrir Meu contexto
        </Link>
      </div>
    </div>
  );
}

export const PLANNED: Record<string, PlannedScreen> = {
  overview: {
    title: "Visão geral",
    phase: "Fase 4 · Matching",
    summary: "Resumo do dia com vagas novas e sua compatibilidade.",
    features: [
      "Vagas novas hoje e as de maior compatibilidade com seu perfil",
      "Candidaturas em andamento e próximos compromissos",
      "Últimas e próximas coletas de cada fonte",
    ],
  },
  applications: {
    title: "Candidaturas",
    phase: "Fase 7 · Candidaturas",
    summary: "Acompanhe cada processo do envio à resposta.",
    features: [
      "Tabela e Kanban por etapa, com alternativa por teclado",
      "Versão exata do currículo usado em cada candidatura",
      "Notas, histórico, lembretes e compromissos .ics",
    ],
  },
  resumes: {
    title: "Currículos",
    phase: "Fase 5 · Documentos",
    summary: "Currículos de uma página gerados a partir do seu perfil.",
    features: [
      "Currículo otimizado por vaga, sempre com revisão antes de usar",
      "Editor com prévia, versões e exportação em PDF/DOCX",
      "IA local opcional (Ollama), com modelo sem IA como alternativa",
    ],
  },
  calendar: {
    title: "Agenda",
    phase: "Fase 7 · Candidaturas",
    summary: "Entrevistas e prazos das suas candidaturas.",
    features: [
      "Compromissos ligados a cada candidatura",
      "Lembretes locais e exportação .ics",
    ],
  },
  radar: {
    title: "Radar de estudos",
    phase: "Fase 4 · Matching",
    summary: "O que estudar com base nas lacunas das vagas que você quer.",
    features: [
      "Competências mais pedidas que faltam no seu perfil",
      "Evolução das lacunas conforme você atualiza o perfil",
    ],
  },
  settings: {
    title: "Configurações",
    phase: "Fase 9 · Robustez",
    summary: "Preferências do app, armazenamento e backup.",
    features: [
      "Tema, coleta, privacidade e uso de IA local",
      "Cota de armazenamento e limpeza segura",
    ],
  },
  activity: {
    title: "Atividade",
    phase: "Fase 6 · Scheduler",
    summary: "Fila de tarefas em segundo plano e seu progresso.",
    features: [
      "Coletas, recálculos e gerações com progresso real",
      "Erros com ação de tentar de novo ou cancelar",
    ],
  },
};
