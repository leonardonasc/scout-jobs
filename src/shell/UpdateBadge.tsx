import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { listen } from "@tauri-apps/api/event";
import { Download } from "lucide-react";
import { useEffect } from "react";
import { getUpdateSettings } from "@/lib/tauri";

/** Aviso discreto no topo quando a verificação encontrou versão nova. */
export function UpdateBadge() {
  const queryClient = useQueryClient();
  const settings = useQuery({
    queryKey: ["update-settings"],
    queryFn: getUpdateSettings,
    retry: 0,
    staleTime: 60_000,
  });
  useEffect(() => {
    let stop: (() => void) | undefined;
    listen("updates:available", () => {
      void queryClient.invalidateQueries({ queryKey: ["update-settings"] });
    })
      .then((unlisten) => {
        stop = unlisten;
      })
      .catch(() => undefined);
    return () => stop?.();
  }, [queryClient]);
  const available = settings.data?.available;
  if (!available) return null;
  return (
    <Link to="/settings" className="update-badge">
      <Download size={13} aria-hidden="true" /> Versão {available.version}{" "}
      disponível
    </Link>
  );
}
