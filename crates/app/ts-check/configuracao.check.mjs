import { htmlAssistente, htmlConfiguracoes, novoAssistente, tudoOk } from "../ui/configuracao.js";
import assert from "node:assert/strict";

const ok = (id) => ({ id, estado: "ok", detalhe: "Pronto" });
const passos = (...p) => p;

// antes da primeira conferência: cinco linhas conferindo, sem botão de passo nem "Começar a usar"
const vazio = htmlAssistente(novoAssistente(false));
const nomes = [...vazio.matchAll(/class="passo-nome">([^<]+)</g)].map((m) => m[1]);
assert.deepEqual(nomes, ["Claude Code", "Skill de POP", "Wiki da Auster", "Python", "LibreOffice"]);
assert.equal((vazio.match(/Conferindo…/g) ?? []).length, 6, "cinco linhas e o status");
assert.doesNotMatch(vazio, /data-acao="passo"/);
assert.doesNotMatch(vazio, /Começar a usar/);
assert.doesNotMatch(vazio, /Voltar/, "primeiro uso não tem saída");

// falta Python: botão Instalar com o aviso de administrador; o seguinte aguarda
const a = novoAssistente(true);
a.passos = passos(ok("claude"), ok("skill"), ok("wiki"),
  { id: "python", estado: "falta", detalhe: "Não instalado", acao: "instalar" },
  { id: "libreoffice", estado: "bloqueado" });
let h = htmlAssistente(a);
assert.match(h, /data-passo="python"[^>]*>Instalar</);
assert.match(h, /O Windows vai pedir confirmação de administrador; é só aceitar\./);
assert.match(h, /Aguardando o passo anterior/);
assert.doesNotMatch(h, /Começar a usar/);
assert.match(h, /data-acao="config">Voltar/, "aberto pelas Configurações tem Voltar");

// instalando: o passo mostra o andamento e todos os botões ficam travados, inclusive o Voltar
const instalando = { id: "python", acao: "instalar" };
h = htmlAssistente(a, instalando);
assert.match(h, /data-estado="rodando"/);
assert.match(h, /Instalando…/);
assert.doesNotMatch(h, /data-passo="python"/);
assert.match(h, /data-acao="conferir" aria-disabled="true"/);
assert.match(h, /data-acao="config" aria-disabled="true">Voltar/);

// a tela aberta de novo no meio da instalação (estado novo) continua travada
const reaberta = htmlAssistente(novoAssistente(true), instalando);
assert.match(reaberta, /Python: Instalando…/);
assert.match(reaberta, /data-acao="config" aria-disabled="true">Voltar/);
assert.match(reaberta, /data-acao="conferir" aria-disabled="true"/);

// conferência que falhou antes de devolver os passos: cada linha diz o próximo passo
const falhou = novoAssistente(false);
falhou.erro = { id: null, mensagem: "Não deu para conferir." };
assert.equal((htmlAssistente(falhou).match(/Clique em Conferir de novo\./g) ?? []).length, 5);

// erro do clique aparece no passo
a.erro = { id: "python", mensagem: "Não consegui instalar." };
assert.match(htmlAssistente(a), /role="alert">Não consegui instalar\./);
a.erro = null;

// "Entrar": depois do clique, os passos da janela que abriu
const w = novoAssistente(false);
w.passos = passos(ok("claude"), ok("skill"), { id: "wiki", estado: "falta", detalhe: "Falta entrar", acao: "entrar" },
  { id: "python", estado: "bloqueado" }, { id: "libreoffice", estado: "bloqueado" });
assert.match(htmlAssistente(w), /data-passo="wiki"[^>]*>Entrar</);
assert.doesNotMatch(htmlAssistente(w), /Na janela que abriu/);
w.entrou = "wiki";
assert.match(htmlAssistente(w), /Na janela que abriu, digite \/mcp, escolha Wiki_Auster e autentique no navegador\. Depois feche a janela e clique em Conferir de novo\./);
w.passos[0] = { id: "claude", estado: "falta", detalhe: "Falta entrar na sua conta", acao: "entrar" };
w.entrou = "claude";
assert.match(htmlAssistente(w), /Na janela que abriu, faça login na sua conta\. Depois feche a janela e clique em Conferir de novo\./);

// tudo ok: "Começar a usar"
const t = novoAssistente(false);
t.passos = ["claude", "skill", "wiki", "python", "libreoffice"].map(ok);
assert.ok(tudoOk(t.passos));
assert.ok(!tudoOk(null) && !tudoOk([]));
assert.match(htmlAssistente(t), /data-acao="comecar">Começar a usar/);

// Configurações: modelo (sonnet padrão), configuração inicial, skill, atalhos
const inicio = { configurado: true, gravacao: "parado", skill: { personalizada: false, editada_em: null, desatualizada: false } };
const cfg = htmlConfiguracoes({ config: { modelo_claude: "sonnet", python: null }, inicio, salvo: "", instalando: false });
assert.match(cfg, /name="modelo_claude" value="sonnet"/);
assert.match(cfg, /data-valor="sonnet">[\s\S]*?Padrão/);
assert.match(cfg, /data-acao="assistente">Refazer a configuração inicial/);
assert.match(cfg, /data-acao="editar-skill"/);
assert.match(cfg, /<kbd>Ctrl\+Alt\+P<\/kbd>/);
assert.match(cfg, /<kbd>Ctrl\+Alt\+M<\/kbd>/);
// modelo fora da lista continua escolhível
assert.match(htmlConfiguracoes({ config: { modelo_claude: "claude-x", python: null }, inicio, salvo: "", instalando: false }), /data-valor="claude-x"/);
// instalando: não dá para refazer a configuração inicial (abriria uma segunda instalação)
assert.match(htmlConfiguracoes({ config: { modelo_claude: "sonnet", python: null }, inicio, salvo: "", instalando: true }),
  /data-acao="assistente" disabled[\s\S]*Aguarde a instalação terminar\./);
// o nome do campo de modelo é só o rótulo, sem a dica
assert.match(cfg, /<span id="cfg-modelo-rot">Modelo do Claude<\/span>/);
// gravando: não dá para refazer a configuração inicial
assert.match(htmlConfiguracoes({ config: { modelo_claude: "sonnet", python: null }, inicio: { ...inicio, gravacao: "gravando" }, salvo: "", instalando: false }),
  /data-acao="assistente" disabled/);

// o início não espera a conferência: sem resultado ainda, a tela não afirma nada
const comConfigurado = (configurado) => htmlConfiguracoes({ config: { modelo_claude: "sonnet", python: null }, inicio: { ...inicio, configurado }, salvo: "", instalando: false });
assert.match(comConfigurado(true), /Tudo pronto neste computador\./);
assert.match(comConfigurado(false), /Falta terminar a configuração\./);
assert.match(comConfigurado(null), /Ainda não conferida\./);

console.log("configuração ok");
