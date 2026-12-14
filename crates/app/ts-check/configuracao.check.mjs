import test from "node:test";
import { decidirSaida, atalhoDoTeclado, atalhosAlterados, atalhosSalvos, htmlAssistente, htmlConfiguracoes, novoAssistente, tudoOk } from "../ui/configuracao.js";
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

// "Entrar": rodando, selo curto e a explicação abaixo do detalhe; se o passo seguir em falta depois,
// a frase de tentar de novo
const w = novoAssistente(false);
w.passos = passos(ok("claude"), ok("skill"), { id: "wiki", estado: "falta", detalhe: "Falta entrar", acao: "entrar" },
  { id: "python", estado: "bloqueado" }, { id: "libreoffice", estado: "bloqueado" });
const FALHOU = /Não deu para concluir o login\. Clique em Entrar de novo\./;
const ENTRANDO = /<p class="passo-estado">Falta entrar<\/p>\s*<p class="passo-nota como">O navegador abriu na página de login\. Entre com seu usuário; o Pops confere sozinho quando você terminar\.<\/p>/;
const RESERVA = /<a class="link" data-link="https:\/\/wiki\.auster\.local\/oauth\/authorize\?x=1&#38;y=2" role="link" tabindex="0">Se o navegador não abriu, clique aqui\.<\/a>/;
assert.match(htmlAssistente(w), /data-passo="wiki"[^>]*>Entrar</);
assert.doesNotMatch(htmlAssistente(w), FALHOU);
const rodandoWiki = htmlAssistente(w, { id: "wiki", acao: "entrar" });
assert.match(rodandoWiki, /<span class="selo vivo">Entrando…<\/span>/, "o selo só tem o rótulo curto");
assert.match(rodandoWiki, ENTRANDO);
assert.match(rodandoWiki, /role="status">Wiki da Auster: Entrando…</);
assert.doesNotMatch(rodandoWiki, /janelinha/);
assert.doesNotMatch(rodandoWiki, /data-link/, "sem endereço ainda, sem link de reserva");
assert.doesNotMatch(rodandoWiki, FALHOU);
// o endereço chegou: link de reserva, com o endereço escapado
assert.match(htmlAssistente(w, { id: "wiki", acao: "entrar", url: "https://wiki.auster.local/oauth/authorize?x=1&y=2" }), RESERVA);
w.entrou = "wiki";
// com o login ainda rodando, o passo segue em falta: não é a falha (a frase aparecia cedo)
assert.doesNotMatch(htmlAssistente(w, { id: "wiki", acao: "entrar" }), FALHOU);
assert.match(htmlAssistente(w), FALHOU);
assert.doesNotMatch(htmlAssistente(w), /\/mcp/);
w.passos[0] = { id: "claude", estado: "falta", detalhe: "Falta entrar na sua conta", acao: "entrar" };
w.entrou = "claude";
assert.match(htmlAssistente(w, { id: "claude", acao: "entrar" }), /<span class="selo vivo">Entrando…<\/span>/);
assert.match(htmlAssistente(w), FALHOU);
// o login do Claude termina num código: campo com rótulo
const CAMPO = /<label for="codigo-login">Código que apareceu no navegador<\/label>/;
const rodandoClaude = htmlAssistente(w, { id: "claude", acao: "entrar", codigo: "abc" });
assert.match(rodandoClaude, CAMPO);
assert.match(rodandoClaude, /se a página mostrar um código, copie e cole abaixo/);
assert.doesNotMatch(rodandoClaude, /value=/, "o texto digitado fica fora do HTML: digitar não redesenha");
assert.doesNotMatch(rodandoWiki, CAMPO, "a wiki volta sozinha pelo localhost: sem campo");
assert.doesNotMatch(htmlAssistente(w), CAMPO, "sem login rodando, sem campo");
assert.match(htmlAssistente(w, { id: "claude", acao: "entrar", envio: "enviado" }), /role="status">Código enviado\./);
const recusado = htmlAssistente(w, { id: "claude", acao: "entrar", envio: { erro: "O login já terminou." } });
assert.match(recusado, /aria-invalid="true"/);
assert.match(recusado, /role="alert">O login já terminou\./);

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

// atalhos: cada um com um lápis ao lado (sem botão "Trocar"); sem mudança não há "Salvar atalhos"
assert.match(cfg, /data-acao="trocar-atalho" data-atalho="pausar" aria-label="Alterar o atalho de pausar"/);
assert.match(cfg, /data-acao="trocar-atalho" data-atalho="marcar" aria-label="Alterar o atalho de marcar"/);
assert.doesNotMatch(cfg, />Trocar</);
assert.doesNotMatch(cfg, /salvar-atalhos/);
const config = { modelo_claude: "sonnet", python: null, captura: { atalhos: { pausar: "Ctrl+Alt+K", marcar: "Ctrl+Alt+7" } } };
assert.deepEqual(atalhosSalvos(config), { pausar: "Ctrl+Alt+K", marcar: "Ctrl+Alt+7" });
assert.deepEqual(atalhosSalvos({ modelo_claude: "x", python: null }), { pausar: "Ctrl+Alt+P", marcar: "Ctrl+Alt+M" }, "config antiga");
assert.match(htmlConfiguracoes({ config, inicio, salvo: "", instalando: false }), /<kbd>Ctrl\+Alt\+K<\/kbd>[\s\S]*<kbd>Ctrl\+Alt\+7<\/kbd>/);
// alterado: mostra Salvar e Descartar; é o que a confirmação de sair consulta
const salvos = atalhosSalvos(config);
assert.equal(atalhosAlterados(salvos, { ...salvos }), false);
const mudado = { ...salvos, marcar: "Ctrl+Alt+J" };
assert.equal(atalhosAlterados(salvos, mudado), true);
const sujo = htmlConfiguracoes({ config, inicio, salvo: "", instalando: false, atalhos: mudado });
assert.match(sujo, /<kbd>Ctrl\+Alt\+J<\/kbd>/);
assert.match(sujo, /data-acao="salvar-atalhos">Salvar atalhos/);
assert.match(sujo, /data-acao="descartar-atalhos"/);
// capturando: o lápis vira X de cancelar e a dica explica a regra
const cap = htmlConfiguracoes({ config, inicio, salvo: "", instalando: false, atalhos: salvos, capturando: "pausar" });
assert.match(cap, /Aperte…/);
assert.match(cap, /data-atalho="pausar" aria-label="Cancelar a troca do atalho de pausar"[^>]*aria-pressed="true"/);
assert.match(cap, /Ctrl e Alt juntos com uma letra ou número/);
// os dois iguais: frase de erro e Salvar travado
const iguais = htmlConfiguracoes({ config, inicio, salvo: "", instalando: false, atalhos: { pausar: "Ctrl+Alt+K", marcar: "Ctrl+Alt+K" } });
assert.match(iguais, /Os dois atalhos precisam ser diferentes\./);
assert.match(iguais, /data-acao="salvar-atalhos" disabled/);

// gravando: lápis e Salvar travados, com a frase de por quê
const grav = htmlConfiguracoes({ config, inicio: { ...inicio, gravacao: "gravando" }, salvo: "", instalando: false, atalhos: mudado });
assert.match(grav, /data-atalho="pausar"[^>]* disabled>/);
assert.match(grav, /data-acao="salvar-atalhos" disabled/);
assert.match(grav, /Pare a gravação antes de trocar os atalhos\./);

// combinação do teclado: Ctrl e Alt juntos + letra ou dígito (pelo código físico), fora o AltGr
const tecla = (code, ctrlKey, altKey) => atalhoDoTeclado({ code, ctrlKey, altKey });
const SEM = { aviso: "Use Ctrl+Alt e uma letra ou número." };
const ALTGR = { aviso: "Esse atalho já digita um caractere no teclado brasileiro. Escolha outra letra." };
assert.deepEqual(tecla("KeyK", true, true), { atalho: "Ctrl+Alt+K" });
assert.deepEqual(tecla("Digit7", true, true), { atalho: "Ctrl+Alt+7" });
assert.deepEqual(tecla("KeyP", true, true), { atalho: "Ctrl+Alt+P" });
assert.deepEqual(tecla("KeyK", false, true), SEM, "só Alt");
assert.deepEqual(tecla("KeyC", true, false), SEM, "Ctrl+C não vale");
assert.deepEqual(tecla("KeyK", false, false), SEM, "sem Ctrl nem Alt");
assert.deepEqual(tecla("F5", true, true), SEM, "nem letra nem número");
assert.deepEqual(tecla("ControlLeft", true, true), SEM, "só modificador");
assert.deepEqual(tecla("Semicolon", true, true), SEM);
for (const c of ["KeyQ", "KeyW", "KeyE", "KeyC", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6"]) {
  assert.deepEqual(tecla(c, true, true), ALTGR, c);
}

console.log("configuração ok");

// sair das Configurações: sujo pergunta; Continuar fica; Descartar sai sem salvar; Salvar salva
test("config_sujo_pergunta_ao_sair", () => {
  assert.equal(decidirSaida(false, null), "sair", "sem alteração sai direto");
  assert.equal(decidirSaida(true, null), "perguntar");
  assert.equal(decidirSaida(true, "continuar"), "ficar");
  assert.equal(decidirSaida(true, "descartar"), "sair");
  assert.equal(decidirSaida(true, "salvar"), "salvar");
});
