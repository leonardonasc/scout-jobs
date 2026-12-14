import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { listen } from "@tauri-apps/api/event";
import { AlertCircle, RefreshCw, WifiOff } from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  collectAllNow,
  getIpcErrorMessage,
  getSchedulerStatus,
  type SchedulerStatus,
} from "@/lib/tauri";
import { refreshView } from "./refreshModel";

/** "Atualizar vagas": coleta agora todas as fontes ativas (mesmas pausas e limites). */
export function RefreshJobsButton() {
  const queryClient = useQueryClient();
  const [requestedAt, setRequestedAt] = useState<number | null>(null);
  const status = useQuery({
    queryKey: ["scheduler-status"],
    queryFn: getSchedulerStatus,
    retry: 0,
  });
  useEffect(() => {
    let stop: (() => void) | undefined;
    let disposed = false;
    void listen<SchedulerStatus>("scheduler:updated", (event) => {
      queryClient.setQueryData(["scheduler-status"], event.payload);
    })
      .then((unlisten) => {
        if (disposed) unlisten();
        else stop = unlisten;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      stop?.();
    };
  }, [queryClient]);
  const collect = useMutation({
    mutationFn: collectAllNow,
    onMutate: () => setRequestedAt(Date.now()),
    onError: () => setRequestedAt(null),
  });
  const view = refreshView(status.data, requestedAt);
  useEffect(() => {
    if (
      view.kind === "done" ||
      view.kind === "offline" ||
      view.kind === "quota"
    ) {
      void queryClient.invalidateQueries({ queryKey: ["jobs"] });
    }
  }, [view.kind, queryClient]);

  if (view.kind === "no-sources") {
    return (
      <Link className="secondary-button primary" to="/sources/find">
        <RefreshCw size={14} /> Atualizar vagas
      </Link>
    );
  }
  const running = view.kind === "running" || collect.isPending;
  return (
    <div className="refresh-jobs">
      <Button
        className="secondary-button primary"
        type="button"
        disabled={running || view.kind === "loading"}
        aria-busy={running}
        onClick={() => collect.mutate()}
      >
        <RefreshCw size={14} className={running ? "spin" : undefined} />
        {view.kind === "running" ? view.label : "Atualizar vagas"}
      </Button>
      <span className="refresh-jobs-status" role="status">
        {view.kind === "done" && view.label}
        {view.kind === "quota" && (
          <>
            <AlertCircle size={13} /> {view.label}
          </>
        )}
        {view.kind === "offline" && (
          <>
            <WifiOff size={13} /> {view.label}
          </>
        )}
        {(collect.isError || status.isError) && (
          <>
            <AlertCircle size={13} />{" "}
            {getIpcErrorMessage(collect.error ?? status.error)}
          </>
        )}
      </span>
    </div>
  );
}
