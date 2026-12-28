import { useEffect, useState } from "react";
import { apiGetEmpresas } from "../../api/configuracoes.js";
import { onRealtimeMessage } from "../../lib/realtime.js";

// Empresas que prestam o serviço (Configurações > Geral), para escolher no
// topo dos relatórios. Cache + atualização ao vivo ("empresas-config").
let cache = null;
export function useEmpresas() {
  const [empresas, setEmpresas] = useState(cache ?? []);
  useEffect(() => {
    let ativo = true;
    apiGetEmpresas().then((c) => { cache = c.empresas; if (ativo) setEmpresas(c.empresas); }).catch(() => {});
    const sair = onRealtimeMessage((msg) => {
      if (msg.type === "empresas-config" && Array.isArray(msg.payload?.empresas)) { cache = msg.payload.empresas; if (ativo) setEmpresas(msg.payload.empresas); }
    });
    return () => { ativo = false; sair(); };
  }, []);
  return empresas;
}
