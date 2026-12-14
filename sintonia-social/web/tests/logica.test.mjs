// Testes da lógica do painel (node:test, Node.js 24, sem dependências).
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  STATUS_LIVE,
  acoes,
  escapar,
  formatarDataHora,
  localParaIso,
  montarCorpo,
  statusDestino,
  statusLive,
  validarLive,
} from "../logica.js";

const base = { title: "Jornal do Meio-Dia", description: "Hoje", youtube: true, facebook: true };

test("todo estado da live tem rótulo e badge do Sintonia", () => {
  for (const s of ["scheduled", "ready", "starting", "live", "ended", "error"]) {
    assert.ok(STATUS_LIVE[s], s);
    assert.match(STATUS_LIVE[s].classe, /^badge-/);
  }
  assert.equal(statusLive("live").classe, "badge-live");
  assert.equal(statusLive("desconhecido").classe, "badge-gray");
  assert.equal(statusDestino("manual").rotulo, "Liberar no app");
});

test("formulário válido não tem erros", () => {
  assert.deepEqual(validarLive(base), []);
});

test("título obrigatório, até 100 caracteres e sem < >", () => {
  assert.equal(validarLive({ ...base, title: "  " }).length, 1);
  assert.equal(validarLive({ ...base, title: "x".repeat(101) }).length, 1);
  assert.equal(validarLive({ ...base, title: "á".repeat(100) }).length, 0);
  assert.equal(validarLive({ ...base, title: "Com <b>" }).length, 1);
});

test("liberação automática exige horário e pelo menos um destino", () => {
  assert.equal(validarLive({ ...base, autoPublish: true }).length, 1);
  assert.equal(validarLive({ ...base, autoPublish: true, scheduledAt: "2026-12-14T12:00" }).length, 0);
  assert.equal(validarLive({ ...base, youtube: false, facebook: false }).length, 1);
});

test("Instagram exige conta profissional confirmada e rtmps://", () => {
  const ig = { ...base, instagram: true, igUrl: "rtmps://h:443/rtmp/", igKey: "123456789" };
  const semConta = validarLive(ig);
  assert.equal(semConta.length, 1);
  assert.match(semConta[0], /PROFISSIONAL/);
  assert.deepEqual(validarLive({ ...ig, contaInstagramOk: true }), []);
  assert.equal(validarLive({ ...ig, contaInstagramOk: true, igUrl: "rtmp://h/rtmp/" }).length, 1);
  assert.equal(validarLive({ ...ig, contaInstagramOk: true, igKey: "a b" }).length, 1);
});

test("corpo enviado à API", () => {
  const c = montarCorpo({
    ...base,
    title: "  Título  ",
    facebook: false,
    scheduledAt: "2026-12-14T12:00",
    autoPublish: true,
    instagram: true,
    igUrl: " rtmps://h/rtmp/ ",
    igKey: " k ",
  });
  assert.equal(c.title, "Título");
  assert.deepEqual(c.platforms, ["youtube"]);
  assert.equal(c.auto_publish, true);
  assert.match(c.scheduled_at, /^2026-12-14T\d\d:00:00\.000Z$/);
  assert.deepEqual(c.instagram, { rtmp_url: "rtmps://h/rtmp/", stream_key: "k" });
  assert.equal(montarCorpo(base).scheduled_at, undefined);
});

test("datas", () => {
  assert.equal(localParaIso(""), null);
  assert.equal(localParaIso("lixo"), null);
  assert.equal(formatarDataHora(null), "—");
  assert.equal(formatarDataHora("2026-12-14T15:30:00Z", "America/Sao_Paulo"), "14/12/2026, 12:30");
});

test("ações por estado", () => {
  assert.deepEqual(acoes("ready"), { liberar: true, encerrar: true, refazer: true });
  assert.deepEqual(acoes("live"), { liberar: false, encerrar: true, refazer: false });
  assert.deepEqual(acoes("ended"), { liberar: false, encerrar: false, refazer: false });
});

test("escapa HTML", () => {
  assert.equal(escapar(`<a href="x">'&'</a>`), "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;");
});
