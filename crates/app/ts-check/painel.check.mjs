import { figuraEditavel, htmlMudancas, printsEditaveis, htmlPainel, rotuloPop } from "../ui/painel.js";
import assert from "node:assert/strict";

// barra de edição: só na primeira figura do passo; figura sem passo fica sem barra
const f = figuraEditavel([]);
const primeira = f("crops/c1.png", 3, "Tela");
assert.match(primeira, /^<figure class="print-pop" data-print="crops\/c1\.png" data-passo="3" data-original="crops\/c1\.png"><span class="print-carregando">Tela<\/span>/);
for (const acao of ["trocar", "recortar", "tarjar", "remover"]) assert.match(primeira, new RegExp(`data-acao="print-${acao}"`));
assert.doesNotMatch(primeira, /print-desfazer|Mudado/);
const segunda = f("shots/001.png", 3, "Outra");
assert.doesNotMatch(segunda, /data-passo|print-barra/, "segunda figura do mesmo passo não divide o data-passo");
assert.doesNotMatch(f("crops/c2.png", undefined, "Solta"), /data-passo|print-barra/);

// mudança pendente: o print novo com a marca "Mudado" e Desfazer; removido sai com Desfazer
const g = figuraEditavel([{ passo: 3, tipo: "trocar", imagem: "crops/u001.png" }, { passo: 5, tipo: "remover" }]);
const trocado = g("crops/c1.png", 3, "Tela");
assert.match(trocado, /class="print-pop mudou" data-print="crops\/u001\.png" data-passo="3" data-original="crops\/c1\.png"/);
assert.match(trocado, /<span class="print-mudou">Mudado<\/span>/);
assert.match(trocado, /data-acao="print-desfazer"/);
const removido = g("crops/c5.png", 5, "Tela");
assert.match(removido, /class="print-pop removido" data-passo="5" data-original="crops\/c5\.png"/);
assert.doesNotMatch(removido, /data-print=|print-carregando|print-trocar/);
assert.match(removido, /O print deste passo vai sair do POP\./);
assert.match(removido, /data-acao="print-desfazer"/);

// aviso das mudanças: contagem simples, sem caminhos; Aplicar travado quando a IA está ocupada
assert.match(htmlMudancas(1, false), /Você mudou 1 print\./);
assert.match(htmlMudancas(3, false), /Você mudou 3 prints\./);
assert.doesNotMatch(htmlMudancas(3, false), /disabled/);
assert.match(htmlMudancas(3, true), /data-acao="aplicar-prints" disabled/);

// prints só mudam no rascunho e na edição pronta (com erro, vale a última fase boa)
const det = (status, fase) => ({ id: "s", title: "T", started_at: "", duration_ms: null, status, url: null, codigo: null, tipo: "criar", error: null,
  candidatos: 1, pop: fase ? { fase } : null, alvo: null, escopo: null, o_que_mudou: null, pasta: "" });
assert.ok(printsEditaveis(det("draft")));
assert.ok(printsEditaveis(det("edit_ready")));
assert.ok(printsEditaveis(det("error", "rascunho")));
assert.ok(printsEditaveis(det("error", "edicao-pronta")));
for (const s of ["published", "generating", "awaiting", "ready", "processing"]) assert.ok(!printsEditaveis(det(s)), s);
assert.ok(!printsEditaveis(det("error", "publicado")));
assert.ok(!printsEditaveis(det("error")));

// no painel: barra e aviso só quando editável
const md = "1. Passo.\n    ![Tela](crops/c1.png)";
const ctx = (status, mudancas = []) => ({ det: det(status), texto: md, progresso: "", inicio: null, sessoes: [], podeRepetir: false, menuAberto: false, mudancas });
const m = [{ passo: 1, tipo: "remover" }];
assert.match(htmlPainel(ctx("draft", m)), /class="mudancas"/);
assert.match(htmlPainel(ctx("draft")), /print-barra/);
const publicado = htmlPainel(ctx("published", m));
assert.doesNotMatch(publicado, /print-barra|class="mudancas"/);
assert.match(publicado, /<figure class="print-pop" data-print="crops\/c1\.png" data-passo="1">/);

// "Atualizar este POP" só em publicado (e em erro cuja última fase boa foi publicar)
const comPop = (status, fase) => ({ ...det(status, fase), codigo: "TI-004", pop: { fase, titulo: "Criar usuário" } });
const botao = (d) => htmlPainel({ det: d, texto: null, progresso: "", inicio: null, sessoes: [], podeRepetir: false, menuAberto: false, mudancas: [] });
assert.match(botao(comPop("published", "publicado")), /data-acao="atualizar-este">Atualizar este POP</);
assert.match(botao(comPop("error", "publicado")), /data-acao="atualizar-este"/);
for (const s of ["draft", "edit_ready", "awaiting", "ready", "generating", "stopped"]) assert.doesNotMatch(botao(comPop(s, "rascunho")), /atualizar-este/, s);
assert.equal(rotuloPop(comPop("published", "publicado")), "TI-004 · Criar usuário");
assert.equal(rotuloPop(det("published")), "T", "sem código, só o título");

console.log("painel ok");
