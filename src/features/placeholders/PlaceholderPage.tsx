import { useRouterState } from "@tanstack/react-router";
import { ArrowUpRight } from "lucide-react";

export function PlaceholderPage({ title }: { title: string }) {
  const pathname = useRouterState({
    select: (state) => state.location.pathname,
  });
  return (
    <div className="placeholder-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">WORKSPACE</p>
          <h1>{title}</h1>
        </div>
        <span className="phase-tag">Fundação</span>
      </div>
      <div className="empty-panel">
        <div className="empty-symbol">
          <ArrowUpRight size={20} />
        </div>
        <h2>Esta área está pronta para evoluir</h2>
        <p>
          A estrutura de navegação está ativa. Os recursos desta tela serão
          implementados nas próximas etapas do Scout.
        </p>
        <code>{pathname}</code>
      </div>
    </div>
  );
}
