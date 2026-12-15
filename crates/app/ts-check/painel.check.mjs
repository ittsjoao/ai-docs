import { figuraEditavel, htmlMudancas, printsEditaveis, htmlPainel, rotuloPop, recadoDoFim, acaoDoRepetir } from "../ui/painel.js";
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

// "Adicionar print": só em passo sem figura e só nos estados em que os prints mudam
const mdDesc = "## DESCRIÇÃO\n\n1. Abrir.\n2. Clicar.\n    ![Tela](crops/c1.png)\n3. Fim do processo.";
const ctxDesc = (status, mudancas = []) => ({ ...ctx(status, mudancas), texto: mdDesc });
const rascunho = htmlPainel(ctxDesc("draft"));
assert.deepEqual([...rascunho.matchAll(/data-acao="print-adicionar" data-passo="(\d+)"/g)].map((m) => m[1]), ["1"]);
assert.match(rascunho, /<button type="button" class="btn sec print-add" data-acao="print-adicionar" data-passo="1" aria-label="Adicionar print ao passo 1">Adicionar print<\/button>/);
for (const s of ["published", "generating", "awaiting"]) assert.doesNotMatch(htmlPainel(ctxDesc(s)), /print-adicionar/, s);
assert.match(htmlPainel(ctxDesc("edit_ready")), /print-adicionar/);
// escolhido o print: figura pendente com Recortar, Tarjar e Remover (que já desfaz), sem caminho em texto
const acrescentado = htmlPainel(ctxDesc("draft", [{ passo: 1, tipo: "adicionar", imagem: "crops/u004.png" }]));
assert.doesNotMatch(acrescentado, /print-adicionar/);
const figAdd = acrescentado.match(/<figure class="print-pop mudou" data-print="crops\/u004\.png" data-passo="1" data-original="">.*?<\/figure>/s);
assert.ok(figAdd, acrescentado);
for (const acao of ["recortar", "tarjar", "remover"]) assert.match(figAdd[0], new RegExp(`data-acao="print-${acao}"`), acao);
assert.doesNotMatch(figAdd[0], /print-trocar|print-desfazer/);
assert.match(figAdd[0], /<span class="print-mudou">Novo<\/span>/);
assert.doesNotMatch(acrescentado.replace(/data-print="[^"]*"/g, ""), /crops\/u004/, "o caminho nunca aparece na tela");

// recado da IA: texto simples escapado no topo do POP, com "Entendi"
const comRecado = htmlPainel({ ...ctxDesc("draft"), recado: "Não consegui cobrir <o endereço>." });
assert.match(comRecado, /<div class="recado" role="status"><p><strong>Recado da IA:<\/strong> Não consegui cobrir &#60;o endereço&#62;\.<\/p><button type="button" class="btn sec" data-acao="fechar-recado">Entendi<\/button><\/div>/);
assert.ok(comRecado.indexOf('class="recado"') < comRecado.indexOf('<article class="pop">'), "acima do texto do POP");
assert.doesNotMatch(htmlPainel(ctxDesc("draft")), /class="recado"/);
// só o fim de uma ação da IA sem erro e com mensagem vira recado
const fim = (acao, mensagem, erro = null) => ({ acao, pop: mensagem === undefined ? null : { fase: "rascunho", mensagem }, erro });
for (const acao of ["gerar", "ajustar", "publicar", "responder"]) assert.equal(recadoDoFim(fim(acao, "Feito.")), "Feito.", acao);
assert.equal(recadoDoFim(fim("processar", "x")), null);
assert.equal(recadoDoFim(fim("ajustar", "x", "falhou")), null);
assert.equal(recadoDoFim(fim("ajustar", null)), null);
assert.equal(recadoDoFim(fim("ajustar", "   ")), null);
assert.equal(recadoDoFim(fim("gerar")), null);

// sessão de material: nenhuma frase fala em gravação
const doMat = (status, extra = {}) => { const c = { ...ctx(status), texto: null }; return htmlPainel({ ...c, det: { ...c.det, origem: "material", ...extra } }); };
const pronto = doMat("ready");
assert.match(pronto, /Material pronto\.<\/p><p>Clique em Gerar POP\./);
assert.match(pronto, /<span class="selo">Material pronto<\/span>/);
assert.match(doMat("generating"), /A IA está lendo o material\./);
assert.match(doMat("processing"), /Preparando o material\./);
assert.match(doMat("error", { pagina_existente: "NFS-e" }), /Atualizar “NFS-e” com este material/);
for (const s of ["ready", "generating", "processing"]) assert.doesNotMatch(doMat(s), /gravação|Gravação/, s);
assert.match(htmlPainel({ ...ctx("ready"), texto: null }), /A gravação está pronta\./, "gravação segue igual");

// material que não terminou de ser preparado (app fechado no meio): só Excluir, nada de processar
const incompleto = doMat("interrupted");
assert.match(incompleto, /<span class="selo">Material incompleto<\/span>/);
assert.match(incompleto, /O material não terminou de ser preparado\.<\/p><p>Exclua e envie de novo\./);
assert.match(incompleto, /data-acao="excluir">Excluir</);
assert.doesNotMatch(incompleto, /data-acao="processar"|data-acao="menu"|data-acao="refazer"|gravação|Gravação/);
const interrompida = htmlPainel({ ...ctx("interrupted"), texto: null });
assert.match(interrompida, /data-acao="processar"/, "gravação interrompida segue igual");
assert.match(interrompida, /Gravação interrompida/);

// outras sessões do mesmo POP: a de material usa os rótulos do material
{
  const outra = (status, origem) => ({ ...det(status), id: "o1", origem });
  const comOutras = (origem, outras) => htmlPainel({ ...ctx("draft"), det: { ...det("draft"), origem }, outras });
  const deMaterial = comOutras("material", [outra("ready", "material"), outra("interrupted", "material")]);
  assert.match(deMaterial, /<h2>Outras sessões deste POP<\/h2>/);
  assert.match(deMaterial, /criação · Material pronto</);
  assert.match(deMaterial, /criação · Material incompleto</);
  assert.doesNotMatch(deMaterial, /gravação|Gravação/);
  const deGravacao = comOutras("gravacao", [outra("ready", "gravacao")]);
  assert.match(deGravacao, /<h2>Outras gravações deste POP<\/h2>/);
  assert.match(deGravacao, /criação · Gravação pronta</);
  // o título segue a sessão aberta; cada item segue a origem dele
  assert.match(comOutras("gravacao", [outra("ready", "material")]), /<h2>Outras gravações deste POP<\/h2>[\s\S]*criação · Material pronto</);
  assert.match(comOutras("material", [outra("ready", "gravacao")]), /<h2>Outras sessões deste POP<\/h2>[\s\S]*criação · Gravação pronta</);
}

// "Tentar de novo" sem a última ação: só a gravação sem passos é processada; o material nunca
{
  const d = (extra) => ({ ...det("error"), candidatos: null, precisa_processar: false, ...extra });
  assert.equal(acaoDoRepetir(d({ precisa_processar: true })), "processar");
  assert.equal(acaoDoRepetir(d({ origem: "material" })), "refazer", "material sem candidatos não processa");
  assert.equal(acaoDoRepetir(d({ origem: "material", pop: { fase: "rascunho" } })), "gerar");
  assert.equal(acaoDoRepetir(d({ pop: { fase: "edicao-pronta" } })), "gerar");
  assert.equal(acaoDoRepetir(d({ pop: { fase: "publicado" } })), "refazer");
}

// sessão de material: refazer e excluir falam do material; a gravação segue igual
{
  const { textosDe } = await import("../ui/textos.js");
  assert.match(textosDe("material").refazer, /a partir do material\. Continuar\?$/);
  assert.match(textosDe("material").excluir, /^O material enviado será apagado deste computador\./);
  assert.match(textosDe("gravacao").refazer, /a partir da gravação\. Continuar\?$/);
  assert.match(textosDe(undefined).excluir, /^A gravação será apagada deste computador\./);
  for (const t of [textosDe("material"), textosDe("gravacao")]) {
    assert.doesNotMatch(JSON.stringify(t), /—/, "sem travessão");
  }
}

console.log("painel ok");

// criação que escolheu atualizar a página existente: o erro oferece usar a gravação nela, no lugar do "Tentar de novo"
const escolheuExistente = { ...det("error"), error: "Você escolheu atualizar a página que já existe.", pagina_existente: "Criar vouchers" };
const errado = htmlPainel({ det: escolheuExistente, texto: null, progresso: "", inicio: null, sessoes: [], podeRepetir: true, menuAberto: false, mudancas: [] });
assert.match(errado, /data-acao="converter-edicao">Atualizar “Criar vouchers” com esta gravação</);
assert.doesNotMatch(errado, /data-acao="repetir"/);
assert.match(htmlPainel({ det: { ...escolheuExistente, pagina_existente: null }, texto: null, progresso: "", inicio: null, sessoes: [], podeRepetir: true, menuAberto: false, mudancas: [] }), /data-acao="repetir"/);

// lista por POP: criação e atualizações da mesma página viram uma linha só, com o código e o nome do POP
{
  const { agruparPorPop, htmlLista } = await import("../ui/lista.js");
  const r = (id, started_at, extra) => ({ id, title: id, started_at, duration_ms: null, status: "published", url: null, codigo: null, tipo: "criar", error: null, doc_id: null, nome_pop: null, ...extra });
  const sessoes = [
    r("edicao", "2026-12-08T11:58:00-03:00", { tipo: "editar", status: "error", doc_id: "d3", codigo: "TI-03", nome_pop: "Criar vouchers" }),
    r("outro", "2026-12-08T11:00:00-03:00", { status: "ready" }),
    r("criacao", "2026-12-08T10:46:00-03:00", { doc_id: "d3", codigo: "TI-03", nome_pop: "Criar vouchers" }),
  ];
  const g = agruparPorPop(sessoes);
  assert.deepEqual(g.map((x) => [x.atual.id, x.anteriores.map((a) => a.id)]), [["edicao", ["criacao"]], ["outro", []]]);
  const html = htmlLista(sessoes, "criacao");
  assert.equal((html.match(/<li>/g) || []).length, 2);
  assert.match(html, /class="item sel" data-sessao="edicao"[\s\S]*TI-03[\s\S]*Criar vouchers/);
  // material interrompido no preparo não aparece como gravação
  const { situacao } = await import("../ui/lista.js");
  assert.equal(situacao(r("m", "", { status: "interrupted", origem: "material" })), "Material incompleto");
  assert.equal(situacao(r("m", "", { status: "processing", origem: "material" })), "Preparando o material");
  assert.equal(situacao(r("g", "", { status: "interrupted", origem: "gravacao" })), "Gravação interrompida");
}

// edição pronta (e os ajustes dela) também abre a página na wiki
{
  const pronto = { ...comPop("edit_ready", "edicao-pronta"), url: "https://wiki/doc/ti-03" };
  assert.match(botao(pronto), /data-acao="link"[^>]*data-url="https:\/\/wiki\/doc\/ti-03"/);
  assert.match(botao({ ...pronto, status: "error" }), /data-acao="link"/);
}
