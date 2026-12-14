import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { ClipboardCheck } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  createApplication,
  existingApplication,
} from "@/features/applications/api";
import { getIpcErrorMessage } from "@/lib/tauri";

/**
 * Registro explícito de candidatura para a vaga. Abrir o link da vaga nunca
 * registra nada; se já existir, leva à candidatura existente.
 */
export function RegisterApplication({
  jobId,
  compact = false,
}: {
  jobId: string;
  /** Só o ícone (o nome fica no title/aria-label). */
  compact?: boolean;
}) {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const open = (id: string) =>
    void navigate({ to: "/applications", search: { open: id } });
  const register = useMutation({
    mutationFn: () =>
      createApplication({
        jobId,
        title: null,
        company: null,
        url: null,
        stageId: null,
      }),
    onSuccess: (id) => {
      void queryClient.invalidateQueries({ queryKey: ["applications"] });
      open(id);
    },
    onError: (error) => {
      const existing = existingApplication(error);
      if (existing) open(existing);
    },
  });
  const failed = register.isError && !existingApplication(register.error);
  return (
    <>
      <Button
        className={compact ? "job-icon-action" : "secondary-button"}
        type="button"
        disabled={register.isPending}
        onClick={() => register.mutate()}
        title={compact ? "Registrar candidatura" : undefined}
        aria-label={compact ? "Registrar candidatura" : undefined}
      >
        <ClipboardCheck size={14} aria-hidden="true" />
        {!compact && " Registrar candidatura"}
      </Button>
      {failed && (
        <span className="inline-error" role="alert">
          {getIpcErrorMessage(register.error)}
        </span>
      )}
    </>
  );
}
