// UI do Pops: TS puro, sem framework; o Tauri vem em window.__TAURI__.
import type { Resumo, Detalhe, Inicio, Config, ApiError, Perguntas, Evento, Candidato, Passo, PassoId, Atalhos, MudancaPrint } from "./tipos.js";
import { icone, type NomeIcone } from "./icones.js";
import { esc } from "./texto.js";
import { ligarEscolhas, sincronizarEscolhas } from "./escolha.js";
import {
  abrirNova, lerNova, abrirPerguntas, lerRespostas, respostasCompletas, marcarRespondida, abrirAjuste, lerAjuste, perguntar, perguntarSaida, ligarDialogos,
  escolherPrint, gravarATela, criarDoMaterial, preparandoMaterial,
} from "./dialogos.js";
import { abrirEditor, carregarFiguras, comMudanca, ligarEditor, semMudanca, textoAjusteComPrints, textoAjustePrints, type ModoEditor } from "./editor-print.js";
import {
  atalhoDoTeclado, atalhosAlterados, atalhosSalvos, decidirSaida, htmlAssistente, htmlCodigoLogin, htmlConfiguracoes, htmlLinkReserva, novoAssistente, tudoOk,
  DICA_CAPTURA, ERRO_ATALHOS_IGUAIS, type RespostaSaida, type ChaveAtalho, type Execucao,
} from "./configuracao.js";
import { agruparPorPop, grupoDe, htmlLista } from "./lista.js";
import { htmlPainel, htmlPrimeiroUso, htmlFalhaCarga, recadoDoFim, rotuloPop } from "./painel.js";
import { htmlRegistro, abrirPrint, ligarPrint } from "./registro.js";
import { htmlMaterial, carregarMiniaturas } from "./material.js";

const invoke = __TAURI__.core.invoke;

const CHAVE_REGISTRO = "pops.registro-recolhido";

/** O storage pode estar bloqueado: sem ele o registro começa aberto. */
function lerRegistroRecolhido(): boolean {
  try {
    return localStorage.getItem(CHAVE_REGISTRO) === "1";
  } catch {
    return false;
  }
}

function guardarRegistroRecolhido(v: boolean): void {
  try {
    localStorage.setItem(CHAVE_REGISTRO, v ? "1" : "0");
  } catch {
    // sem storage: vale só até fechar o app
  }
}

const st = {
  inicio: null as Inicio | null,
  sessoes: [] as Resumo[],
  sel: null as string | null,
  det: null as Detalhe | null,
  texto: null as string | null,
  registro: [] as Candidato[],
  tela: "sessao" as "sessao" | "config" | "assistente",
  progresso: {} as Record<string, string>,
  config: null as Config | null,
  /** Frase depois de salvar o modelo nas Configurações. */
  salvo: "",
  /** Atalhos escolhidos nas Configurações, salvos ou não. */
  atalhos: null as Atalhos | null,
  capturando: null as ChaveAtalho | null,
  avisoAtalho: "",
  ass: novoAssistente(false),
  aviso: "",
  login: false,
  /** Versão nova do Pops pronta para instalar. */
  atualizacao: null as string | null,
  atualizando: false,
  /** A lista não carregou: o painel mostra o erro com "Tentar de novo". */
  falha: "",
  /** "Tentar de novo": a última ação disparada para cada sessão. */
  ultima: {} as Record<string, () => void>,
  menu: false,
  /** O registro da gravação está recolhido numa faixa estreita. */
  registroRecolhido: lerRegistroRecolhido(),
  /** Prints mudados no rascunho de cada sessão, com o texto do POP em que foram feitos. */
  prints: {} as Record<string, { texto: string; lista: MudancaPrint[] }>,
  /** Recado da IA no fim da última ação de cada sessão, até "Entendi" ou a próxima ação. */
  recados: {} as Record<string, string>,
};

const $ = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector(sel) as T;
const mensagem = (e: unknown) => (e as ApiError)?.mensagem ?? String(e);

/** Troca cada `<span data-icone="x">` estático do index.html pelo SVG. */
document.querySelectorAll<HTMLElement>("[data-icone]").forEach((e) => {
  e.outerHTML = icone(e.dataset.icone as NomeIcone);
});

function agoraLocal(): string {
  const d = new Date();
  const off = -d.getTimezoneOffset();
  const p = (n: number) => String(Math.trunc(Math.abs(n))).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}` +
    `${off >= 0 ? "+" : "-"}${p(off / 60)}:${p(off % 60)}`;
}

// ---------- carga ----------

/** Só a carga mais recente desenha: os eventos chegam em rajada e as respostas podem vir fora de ordem. */
let cargaAtual = 0;

async function carregar(): Promise<void> {
  const n = ++cargaAtual;
  try {
    const [inicio, sessoes] = await Promise.all([invoke<Inicio>("inicio"), invoke<Resumo[]>("sessoes")]);
    // a sessão selecionada foi excluída: volta para a mais recente
    const sel = st.sel && sessoes.some((s) => s.id === st.sel) ? st.sel : sessoes[0]?.id ?? null;
    const [det, texto, registro] = sel
      ? await Promise.all([
        // excluída no meio de uma rajada de eventos: a próxima carga acerta
        invoke<Detalhe>("detalhe", { id: sel }).catch(() => null),
        invoke<string | null>("texto_pop", { id: sel }).catch(() => null),
        invoke<Candidato[]>("registro", { id: sel }).catch(() => []),
      ])
      : [null, null, []];
    if (n !== cargaAtual) return;
    if (sel !== st.sel) st.menu = false;
    Object.assign(st, { inicio, sessoes, sel, det, texto, registro, falha: "" });
    // a IA reescreveu o POP: os números dos passos podem ter mudado
    if (sel && texto !== null && st.prints[sel] && st.prints[sel].texto !== texto) delete st.prints[sel];
    if (st.tela === "sessao") {
      // uma conferência falhou: a configuração inicial toma a tela
      if (inicio.configurado === false) abrirAssistente(false);
      // ainda não conferiu (o início não espera): no primeiro uso o assistente já abre conferindo;
      // com gravações, a lista aparece e a conferência corre por trás
      else if (inicio.configurado === null) {
        if (sessoes.length) void conferirPorTras();
        else abrirAssistente(false);
      }
    }
  } catch (e) {
    if (n !== cargaAtual) return;
    st.falha = mensagem(e);
  }
  render();
}

function selecionar(id: string): Promise<void> {
  st.sel = id;
  st.tela = "sessao";
  st.menu = false;
  return carregar();
}

async function abrirDuvidas(id: string): Promise<void> {
  const p = await invoke<Perguntas | null>("perguntas", { id }).catch((e) => { st.aviso = mensagem(e); render(); return null; });
  if (p) abrirPerguntas(id, p);
}

// ---------- configuração inicial ----------

/**
 * Instalação em andamento. Fica fora do `st.ass` (que cada abertura da tela troca) para nunca
 * rodarem duas juntas: o serviço não tem trava própria.
 */
let instalando: Execucao | null = null;

/** `passos`: uma conferência que acabou de voltar, para não conferir de novo. */
function abrirAssistente(deConfig: boolean, passos: Passo[] | null = null): void {
  // o mesmo erro chega pelo evento e pela rejeição: já aberto, não reabre nem confere de novo
  if (st.tela === "assistente") return;
  st.tela = "assistente";
  st.ass = novoAssistente(deConfig);
  if (passos) st.ass.passos = passos;
  // com uma instalação rodando, o fim dela traz os passos
  else if (!instalando) void conferir();
}

let conferindoPorTras = false;

/** Conferência da abertura sem travar a lista: o assistente só abre se faltar algo. */
async function conferirPorTras(): Promise<void> {
  if (conferindoPorTras || st.tela === "assistente") return;
  conferindoPorTras = true;
  try {
    const passos = await invoke<Passo[]>("configuracao");
    if (!tudoOk(passos) && st.tela === "sessao") abrirAssistente(false, passos);
  } catch {
    if (st.tela === "sessao") abrirAssistente(false);
  }
  conferindoPorTras = false;
  await carregar();
}

/** Confere os cinco passos; devolve se está tudo ok. */
async function conferir(): Promise<boolean> {
  const a = st.ass;
  a.conferindo = true;
  a.erro = null;
  render();
  try {
    a.passos = await invoke<Passo[]>("configuracao");
  } catch (e) {
    a.erro = { id: null, mensagem: mensagem(e) };
  }
  a.conferindo = false;
  if (tudoOk(a.passos)) a.entrou = null;
  render();
  return tudoOk(a.passos);
}

/** O clique no botão do passo; o serviço instala, conecta ou abre o login e confere tudo de novo. */
async function executarPasso(id: PassoId): Promise<void> {
  const p = st.ass.passos?.find((x) => x.id === id);
  if (p?.estado !== "falta" || instalando || st.ass.conferindo) return;
  instalando = { id, acao: p.acao };
  st.ass.erro = null;
  st.ass.entrou = null;
  render();
  let passos: Passo[] | null = null;
  let erro = "";
  try {
    // o serviço já confere tudo de novo no fim: a lista que volta é a conferência atual
    passos = await invoke<Passo[]>("executar_passo", { passo: id });
  } catch (e) {
    erro = mensagem(e);
  }
  instalando = null;
  // a tela pode ter sido aberta de novo no meio: o resultado vale para a de agora
  if (passos) st.ass.passos = passos;
  else await conferir();
  if (erro) st.ass.erro = { id, mensagem: erro };
  // o login voltou sem erro: se o passo seguir em falta, a frase de tentar de novo aparece
  else if (p.acao === "entrar") st.ass.entrou = id;
  render();
  // o botão clicado sumiu (o passo ficou pronto): o foco vai para o próximo botão
  if (document.activeElement === document.body || !document.activeElement) {
    $<HTMLElement>('#assistente [data-acao="passo"], #assistente [data-acao="comecar"]')?.focus();
  }
}

// ---------- ações ----------

/**
 * O que o tipo do erro de uma ação da IA pede (chega pelo retorno e pelo evento `fim`): `login`
 * mostra "Fazer login", `ambiente` reabre a configuração inicial (fora da gravação) e `cancelada`
 * só avisa. Devolve se tratou; o resto vira aviso de quem chamou.
 */
function reagirAoErro(kind: string | null | undefined): boolean {
  switch (kind) {
    case "login":
      st.login = true;
      return true;
    case "cancelada":
      st.aviso = "Geração cancelada.";
      return true;
    case "ambiente":
      if (st.inicio) st.inicio.configurado = null;
      // gravando, a configuração espera: o painel já mostra o erro da sessão
      if (st.tela === "sessao" && st.inicio?.gravacao === "parado") abrirAssistente(false);
      return true;
  }
  return false;
}

/**
 * "Fazer login" do aviso: bloqueia até a pessoa terminar no navegador. Usa a mesma trava das
 * instalações, então o botão e os passos da configuração ficam parados enquanto isso.
 */
async function entrarNoClaude(): Promise<void> {
  if (instalando) return;
  instalando = { id: "claude", acao: "entrar" };
  render();
  try {
    await tentar(() => invoke("fazer_login"));
  } finally {
    instalando = null;
    render();
  }
}

/** Ação curta: espera o resultado e recarrega. */
async function tentar(f: () => Promise<unknown>): Promise<void> {
  try {
    await f();
  } catch (e) {
    st.login = false;
    if (!reagirAoErro((e as ApiError).kind)) st.aviso = mensagem(e);
  }
  await carregar();
}

const GASTAM_PERGUNTAS = ["responder", "pular"];
const temRascunho = (d: Detalhe): boolean => d.pop?.fase === "rascunho" || d.pop?.fase === "edicao-pronta";
const publicado = (d: Detalhe): boolean => d.pop?.fase === "publicado" || d.pop?.fase === "aplicado";

/**
 * Ação longa (processar, IA, publicar): não espera. Pode levar minutos; a tela acompanha pelos
 * eventos `sessao`, `progresso` e `fim`. Guarda a ação para o "Tentar de novo".
 */
function disparar(id: string, cmd: string, args: Record<string, unknown> = { id }): void {
  // responder e pular gastam as perguntas: repetir daria "não há perguntas pendentes"
  if (GASTAM_PERGUNTAS.includes(cmd)) delete st.ultima[id];
  else st.ultima[id] = () => disparar(id, cmd, args);
  delete st.recados[id];
  st.aviso = "";
  st.login = false;
  invoke(cmd, args).catch(async (e) => {
    await carregar();
    // falha que virou erro da sessão aberta já aparece no painel
    // recusa antes de rodar (estado_invalido, ocupado) não vira erro da sessão: precisa do aviso
    const kind = (e as ApiError).kind;
    const noPainel = st.det?.id === id && st.det.status === "error" && kind !== "estado_invalido" && kind !== "ocupado";
    if (!reagirAoErro((e as ApiError).kind) && !noPainel) st.aviso = mensagem(e);
    render();
  });
}

/** Sem a última ação (app reaberto, ou ela gastou as perguntas): processa, ou gera sobre o rascunho, ou recomeça a IA. */
function repetir(d: Detalhe): void {
  const ultima = st.ultima[d.id];
  if (ultima) return ultima();
  if (d.candidatos === null) return disparar(d.id, "processar");
  disparar(d.id, temRascunho(d) ? "gerar" : "refazer");
}

// ---------- render ----------

const desenhado = new WeakMap<HTMLElement, string>();

/** Troca o HTML só se mudou, devolvendo o foco ao mesmo controle (os eventos redesenham toda hora). */
function trocar(el: HTMLElement, html: string): void {
  if (desenhado.get(el) === html) return;
  const foco = document.activeElement as HTMLElement | null;
  // na barra de um print do POP, o mesmo botão da mesma figura
  const figura = foco?.closest<HTMLElement>("figure[data-passo]");
  const chave = foco && el.contains(foco)
    ? (figura ? `figure[data-passo="${figura.dataset.passo}"] ` : "") +
      (["data-sessao", "data-passo", "data-acao", "data-print", "id"].map((a) => foco.hasAttribute(a) ? `[${a}="${CSS.escape(foco.getAttribute(a)!)}"]` : "").find(Boolean) ?? "")
    : undefined;
  el.innerHTML = html;
  desenhado.set(el, html);
  if (chave) el.querySelector<HTMLElement>(chave)?.focus();
}

function render(): void {
  const ass = st.tela === "assistente";
  document.body.classList.toggle("com-assistente", ass);
  // com as Configurações abertas o registro some e o centro ocupa o lugar
  document.body.classList.toggle("sem-registro", st.tela === "config");
  document.body.classList.toggle("registro-recolhido", st.registroRecolhido);
  $("#registro").classList.toggle("recolhido", st.registroRecolhido);
  const el = $("#assistente");
  const abriu = ass && el.hidden;
  el.hidden = !ass;
  if (ass) {
    trocar(el, htmlAssistente(st.ass, instalando));
    devolverCodigo();
    if (abriu) $("#ass-titulo").focus();
    return;
  }
  renderTrilho();
  renderFaixa();
  devolverCodigo();
  renderPainel();
  const sessao = st.tela === "sessao" ? st.det : null;
  if (sessao?.origem === "material") {
    trocar($("#registro"), htmlMaterial(sessao, st.registroRecolhido));
    carregarMiniaturas(sessao.id, $("#registro"));
  } else {
    trocar($("#registro"), htmlRegistro(sessao, sessao ? st.registro : [], st.registroRecolhido));
  }
}

/** O campo do código sai vazio do HTML: um redesenho devolve o que a pessoa já tinha digitado. */
function devolverCodigo(): void {
  const campo = document.querySelector<HTMLInputElement>("#codigo-login");
  if (campo && !campo.value && instalando?.codigo) campo.value = instalando.codigo;
}

function renderTrilho(): void {
  const i = st.inicio;
  const gravando = i && i.gravacao !== "parado";
  const titulo = st.sessoes.find((s) => s.id === i?.gravando)?.title ?? "";
  trocar($("#acoes-gravacao"), !gravando
    ? `<button type="button" class="btn gravar" data-acao="nova">Novo POP</button>
       <button type="button" class="btn atualizar" data-acao="atualizar">Atualizar um POP publicado</button>`
    : `<p class="ao-vivo${i.gravacao === "pausado" ? " pausado" : ""}"><span>${i.gravacao === "pausado" ? "Pausado" : "Gravando"}</span>${esc(titulo)}</p>
       <div class="controles">
         <button type="button" class="btn atualizar" data-acao="pausar">${icone(i.gravacao === "pausado" ? "play" : "pause")}${i.gravacao === "pausado" ? "Retomar" : "Pausar"}</button>
         <button type="button" class="btn gravar" data-acao="parar">${icone("square")}Parar</button>
       </div>`);
  trocar($("#lista"), htmlLista(st.sessoes, st.tela === "sessao" ? st.sel : null));
}

function renderFaixa(): void {
  const avisos: string[] = [];
  if (st.inicio?.claude_erro) avisos.push(`<span>O Claude Code não está instalado neste computador. Sem ele a IA não escreve o POP.</span>`);
  if (st.login) avisos.push(`<span>Sua sessão do Claude expirou.${instalando?.url ? ` ${htmlLinkReserva(instalando.url)}` : ""}</span><button type="button" class="btn sec" data-acao="login"${instalando ? ` aria-disabled="true"` : ""}>${instalando?.acao === "entrar" ? "Abrindo o navegador…" : "Fazer login"}</button>`);
  if (st.atualizacao) avisos.push(`<span>A versão ${esc(st.atualizacao)} do Pops está disponível. O Pops fecha, instala e abre de novo.</span><button type="button" class="btn sec" data-acao="instalar-versao"${st.atualizando ? ` aria-disabled="true"` : ""}>${st.atualizando ? "Baixando…" : "Atualizar"}</button>`);
  if (st.aviso) avisos.push(`<span>${esc(st.aviso)}</span><button type="button" class="btn sec icone" data-acao="fechar-aviso" aria-label="Fechar aviso">${icone("x")}</button>`);
  // o login do Claude aberto pelo aviso também termina num código que a pessoa cola
  // com o assistente aberto o campo fica no passo: um só `id="codigo-login"` na página
  const codigo = st.tela !== "assistente" && st.login && instalando?.id === "claude" && instalando.acao === "entrar" ? htmlCodigoLogin(instalando) : "";
  trocar($("#faixa"), avisos.map((a) => `<p class="aviso">${icone("circle-alert")}${a}</p>`).join("") + codigo);
}

function renderPainel(): void {
  const p = $("#painel");
  if (st.tela === "config") {
    if (!st.config || !st.inicio) return;
    trocar(p, htmlConfiguracoes({
      config: st.config, inicio: st.inicio, salvo: st.salvo, instalando: !!instalando,
      atalhos: st.atalhos ?? undefined, capturando: st.capturando, avisoAtalho: st.avisoAtalho,
    }));
    return sincronizarEscolhas(p);
  }
  if (st.falha) return trocar(p, htmlFalhaCarga(st.falha));
  if (!st.inicio) return;
  const d = st.det;
  if (!d) return trocar(p, st.sessoes.length ? "" : htmlPrimeiroUso());
  trocar(p, htmlPainel({
    det: d, texto: st.texto, progresso: st.progresso[d.id] ?? "", inicio: st.inicio, sessoes: st.sessoes,
    podeRepetir: !!st.ultima[d.id] || !temRascunho(d) && !publicado(d), menuAberto: st.menu, mudancas: st.prints[d.id]?.lista ?? [],
    recado: st.recados[d.id] ?? null,
    outras: (() => {
      const g = grupoDe(agruparPorPop(st.sessoes), d.id);
      return g ? [g.atual, ...g.anteriores].filter((s) => s.id !== d.id) : [];
    })(),
  }));
  carregarFiguras(d.id, p);
  alinharMenu(p);
}

/** O menu ⋯ abre para a direita; se passar da borda do painel (botão no fim da linha), abre para a esquerda. */
function alinharMenu(p: HTMLElement): void {
  const m = p.querySelector<HTMLElement>(".menu");
  if (m && m.getBoundingClientRect().right > p.getBoundingClientRect().right) m.classList.add("a-esquerda");
}

// ---------- prints do rascunho ----------

function guardarPrints(id: string, lista: MudancaPrint[]): void {
  if (!lista.length) delete st.prints[id];
  else st.prints[id] = { texto: st.prints[id]?.texto ?? st.texto ?? "", lista };
}

/**
 * Botão da barra de um print do POP (ou "Adicionar print" de um passo sem imagem): troca, edita ou
 * remove e guarda a mudança até "Aplicar nos prints".
 */
async function mudarPrint(id: string, b: HTMLElement): Promise<void> {
  // a figura do passo, ou o próprio "Adicionar print"
  const alvo = b.closest<HTMLElement>("[data-passo]");
  if (!alvo) return;
  const passo = Number(alvo.dataset.passo);
  // sem original, o passo não tinha imagem: a mudança é acrescentar
  const original = alvo.dataset.original ?? "";
  const tipo = original ? "trocar" : "adicionar";
  const atual = alvo.dataset.print ?? original;
  const acao = b.dataset.acao!;
  const lista = st.prints[id]?.lista ?? [];
  let m: MudancaPrint | null = null;
  switch (acao) {
    case "print-desfazer": guardarPrints(id, semMudanca(lista, passo)); break;
    case "print-remover":
      if (original) m = { passo, tipo: "remover" };
      else guardarPrints(id, semMudanca(lista, passo));
      break;
    case "print-trocar":
    case "print-adicionar": {
      const prints = await invoke<string[]>("prints", { id }).catch((e) => { st.aviso = mensagem(e); return null; });
      const rel = prints && await escolherPrint(id, passo, atual, prints);
      if (rel) m = { passo, tipo, imagem: rel };
      break;
    }
    default: {
      const rel = await abrirEditor({ id, rel: atual, passo, modo: acao.slice("print-".length) as ModoEditor });
      if (rel) m = { passo, tipo, imagem: rel };
    }
  }
  // a lista pode ter mudado enquanto o diálogo estava aberto
  if (m) guardarPrints(id, comMudanca(st.prints[id]?.lista ?? [], m, original));
  render();
  // o foco volta para a barra do mesmo passo (Remover e Desfazer trocam os botões dela) ou para o "Adicionar print"
  const barra = `#painel figure[data-passo="${passo}"]`;
  ($<HTMLElement>(`${barra} [data-acao="${acao}"]`) ?? $<HTMLElement>(`${barra} button`)
    ?? $<HTMLElement>(`#painel [data-acao="print-adicionar"][data-passo="${passo}"]`))?.focus();
}

// ---------- eventos do DOM ----------

ligarEscolhas();
ligarPrint();
ligarDialogos();
ligarEditor();

function fecharMenu(): void {
  if (!st.menu) return;
  st.menu = false;
  renderPainel();
}

// links do POP não têm href; o clique do meio também não abre nada no WebView
document.addEventListener("auxclick", (e) => {
  if ((e.target as HTMLElement).closest("a")) e.preventDefault();
});

document.addEventListener("keydown", (e) => {
  const link = (e.target as HTMLElement).closest?.<HTMLElement>("a[data-link]");
  if (link && (e.key === "Enter" || e.key === " ")) {
    e.preventDefault();
    link.click();
    return;
  }
  if (st.menu && !document.querySelector("dialog[open]")) teclaMenu(e);
});

/**
 * A tela de Configurações difere do que está salvo? O modelo salva ao escolher; hoje só os
 * atalhos ficam pendentes até "Salvar atalhos".
 */
export function configuracoesAlteradas(): boolean {
  return !!st.config && !!st.atalhos && atalhosAlterados(atalhosSalvos(st.config), st.atalhos);
}

function iniciarRascunho(): void {
  st.atalhos = st.config ? atalhosSalvos(st.config) : null;
  st.capturando = null;
  st.avisoAtalho = "";
}

/** Grava os atalhos escolhidos; devolve se salvou (com atalhos iguais ou erro do serviço, não). */
async function salvarAtalhos(): Promise<boolean> {
  if (!st.config || !st.atalhos) return false;
  if (st.atalhos.pausar === st.atalhos.marcar) {
    st.avisoAtalho = ERRO_ATALHOS_IGUAIS;
    return false;
  }
  const cfg: Config = { ...st.config, captura: { ...st.config.captura, atalhos: st.atalhos } };
  try {
    await invoke("salvar_config", { cfg });
    st.config = cfg;
    st.avisoAtalho = "Atalhos salvos.";
    return true;
  } catch (e) {
    st.avisoAtalho = mensagem(e);
    return false;
  }
}

/**
 * Antes de sair das Configurações: com alteração não salva pergunta "Salvar alterações?".
 * Devolve se pode seguir; Continuar editando (ou um Salvar que falhou) deixa a tela como está.
 */
async function podeSairDaConfig(): Promise<boolean> {
  if (st.tela !== "config") return true;
  let resposta: RespostaSaida | null = null;
  for (;;) {
    const saida = decidirSaida(configuracoesAlteradas(), resposta);
    if (saida === "sair") return true;
    if (saida === "ficar") return false;
    if (saida === "salvar") {
      if (await salvarAtalhos()) return true;
      render();
      return false;
    }
    st.capturando = null;
    resposta = await perguntarSaida();
  }
}

/** Fecha as Configurações e volta à sessão que estava aberta. */
async function fecharConfig(): Promise<void> {
  if (!(await podeSairDaConfig())) return;
  st.tela = "sessao";
  await carregar();
  $<HTMLElement>(".ir-config")?.focus();
}

function cancelarCaptura(): void {
  if (!st.capturando) return;
  st.capturando = null;
  st.avisoAtalho = "";
  render();
}

// sair do botão (foco em outro controle, clique fora, outra janela) também cancela a captura
document.addEventListener("focusout", (e) => {
  const para = e.relatedTarget as HTMLElement | null;
  if (st.capturando && para && !para.closest('[data-acao="trocar-atalho"]')) cancelarCaptura();
});
window.addEventListener("blur", cancelarCaptura);

/** Esperando a combinação do atalho: pega a tecla antes de qualquer outro tratador da tela. */
document.addEventListener("keydown", (e) => {
  const k = st.capturando;
  if (!k || !st.atalhos) return;
  // Tab segue o foco normal e encerra a captura
  if (e.key === "Tab") return cancelarCaptura();
  if (["Control", "Alt", "Shift", "Meta", "AltGraph"].includes(e.key)) return;
  e.preventDefault();
  e.stopPropagation();
  if (e.key === "Escape") {
    st.capturando = null;
    st.avisoAtalho = "";
  } else {
    const a = atalhoDoTeclado(e);
    if ("aviso" in a) { st.avisoAtalho = a.aviso; return render(); }
    st.atalhos = { ...st.atalhos, [k]: a.atalho };
    st.capturando = null;
    st.avisoAtalho = "";
  }
  render();
  $(`[data-acao="trocar-atalho"][data-atalho="${k}"]`)?.focus();
}, true);

/** Menu ⋯: setas e Home/End andam pelos itens; Esc e Tab fecham e devolvem o foco ao botão. */
function teclaMenu(e: KeyboardEvent): void {
  if (e.key === "Escape" || e.key === "Tab") {
    fecharMenu();
    // o Tab segue do botão ⋯ para o próximo controle, como faria sem o menu
    $('[data-acao="menu"]')?.focus();
    if (e.key === "Escape") e.preventDefault();
    return;
  }
  const itens = [...document.querySelectorAll<HTMLButtonElement>('.menu [role="menuitem"]:not(:disabled)')];
  if (!itens.length) return;
  const i = itens.indexOf(document.activeElement as HTMLButtonElement);
  const proximo: Record<string, number> = {
    ArrowDown: (i + 1) % itens.length, ArrowUp: i <= 0 ? itens.length - 1 : i - 1, Home: 0, End: itens.length - 1,
  };
  if (!(e.key in proximo)) return;
  e.preventDefault();
  itens[proximo[e.key]].focus();
}

async function abrirNovaGravacao(tipo: "criar" | "editar", alvo?: string, alvoId?: string | null): Promise<void> {
  if (st.inicio?.gravacao !== "parado") {
    if (tipo === "editar") { st.aviso = "Pare a gravação antes de atualizar um POP."; render(); }
    return;
  }
  if (!(await podeSairDaConfig())) return;
  abrirNova(tipo, alvo, alvoId);
}

const ocupadoNoAssistente = (b: HTMLElement) => b.closest("#assistente") && b.getAttribute("aria-disabled") === "true";

document.addEventListener("click", async (ev) => {
  const alvo = ev.target as HTMLElement;
  if (st.menu && !alvo.closest(".mais")) fecharMenu();
  if (st.capturando && !alvo.closest('[data-acao="trocar-atalho"]')) cancelarCaptura();

  const link = alvo.closest<HTMLAnchorElement>("a[data-link]");
  if (link) {
    ev.preventDefault();
    return tentar(() => invoke("abrir_link", { url: link.dataset.link }));
  }
  const sessao = alvo.closest<HTMLElement>("[data-sessao]");
  if (sessao) {
    if (!(await podeSairDaConfig())) return;
    return selecionar(sessao.dataset.sessao!);
  }
  const linha = alvo.closest<HTMLElement>("#registro [data-print]");
  if (linha && st.det) return abrirPrint(st.det.id, st.registro[Number(linha.dataset.print)]);

  const mini = alvo.closest<HTMLElement>("#registro [data-print-material]");
  if (mini && st.det) return abrirPrint(st.det.id, mini.dataset.printMaterial!, `Print de ${esc(mini.dataset.nome ?? "")}`);

  const b = alvo.closest<HTMLElement>("[data-acao]");
  if (!b || (b as HTMLButtonElement).disabled || ocupadoNoAssistente(b)) return;
  const d = st.det;
  const id = d?.id ?? "";
  switch (b.dataset.acao) {
    case "nova": return abrirNovaGravacao("criar");
    case "atualizar": return abrirNovaGravacao("editar");
    case "atualizar-este": return d && abrirNovaGravacao("editar", rotuloPop(d), d.pop?.doc_id);
    case "abrir-material": return d && tentar(() => invoke("abrir_material", { id, nome: b.dataset.nome }));
    case "registro":
      st.registroRecolhido = !st.registroRecolhido;
      guardarRegistroRecolhido(st.registroRecolhido);
      return render();
    case "fechar-dialogo": b.closest("dialog")?.close(); return;
    case "pausar": return tentar(() => invoke("pausar"));
    // parar só volta quando a IA termina: a tela segue pelos eventos
    case "parar":
      (b as HTMLButtonElement).disabled = true; // o evento gravacao redesenha o trilho
      invoke("parar").catch((e) => {
        st.aviso = mensagem(e);
        desenhado.delete($("#acoes-gravacao")); // mesmo HTML de antes: redesenha para reabilitar o botão
        carregar();
      });
      return;
    case "cancelar": return tentar(() => invoke("cancelar"));
    case "processar": return disparar(id, "processar");
    case "gerar": return disparar(id, "gerar");
    case "repetir": return d && repetir(d);
    case "converter-edicao": return disparar(id, "converter_em_edicao");
    case "recarregar": return carregar();
    case "responder": return abrirDuvidas(id);
    case "ajuste": return abrirAjuste(st.prints[id]?.lista.length ?? 0);
    case "print-trocar":
    case "print-adicionar":
    case "print-recortar":
    case "print-tarjar":
    case "print-remover":
    case "print-desfazer": return d && mudarPrint(id, b);
    case "aplicar-prints": {
      const p = st.prints[id];
      if (!p) return;
      delete st.prints[id];
      disparar(id, "ajustar", { id, texto: textoAjustePrints(p.lista) });
      return render();
    }
    case "descartar-prints":
      if (!(await perguntar("Descartar as mudanças nos prints? O POP continua com os prints de antes.", "Descartar", true))) return;
      delete st.prints[id];
      return render();
    case "publicar": {
      const edicao = d?.status === "edit_ready" || d?.pop?.fase === "edicao-pronta";
      const n = st.prints[id]?.lista.length ?? 0;
      // sem aplicar, os prints mudados não entram na wiki
      const pendente = !n ? "" : n === 1
        ? " O print que você mudou ainda não foi aplicado e fica de fora."
        : ` Os ${n} prints que você mudou ainda não foram aplicados e ficam de fora.`;
      const ok = edicao
        ? await perguntar(`Aplicar as alterações no POP publicado? A versão anterior fica no histórico da wiki.${pendente}`, "Aplicar na wiki")
        : await perguntar(`Publicar o POP na wiki? Todos do departamento vão poder ver.${pendente}`, "Publicar");
      if (ok) disparar(id, "publicar");
      return;
    }
    case "menu":
      st.menu = !st.menu;
      renderPainel();
      if (st.menu) $<HTMLElement>('.menu [role="menuitem"]:not(:disabled)')?.focus();
      return;
    case "refazer":
      fecharMenu();
      if (await perguntar(`Isto descarta o texto do POP e a IA escreve de novo a partir d${d?.origem === "material" ? "o material" : "a gravação"}. Continuar?`, "Refazer do zero", true)) disparar(id, "refazer");
      return;
    case "excluir":
      fecharMenu();
      if (!(await perguntar(`${d?.origem === "material" ? "O material enviado será apagado" : "A gravação será apagada"} deste computador. O rascunho na wiki continua lá, visível só para você.`, "Excluir", true))) return;
      return tentar(async () => {
        await invoke("excluir", { id });
        if (st.sel === id) st.sel = null;
      });
    case "pular": {
      const sid = $<HTMLDialogElement>("#duvidas").dataset.id!;
      $<HTMLDialogElement>("#duvidas").close();
      marcarRespondida(sid);
      return disparar(sid, "pular");
    }
    case "cancelar-perguntas": {
      const sid = $<HTMLDialogElement>("#duvidas").dataset.id!;
      $<HTMLDialogElement>("#duvidas").close();
      return tentar(() => invoke("cancelar_perguntas", { id: sid }));
    }
    case "link": return tentar(() => invoke("abrir_link", { url: b.dataset.url }));
    case "login": return entrarNoClaude();
    case "editar-skill": return tentar(() => invoke("editar_skill"));
    case "restaurar-skill":
      if (!(await perguntar("Descartar a skill personalizada e voltar à padrão?", "Restaurar padrão", true))) return;
      return tentar(() => invoke("restaurar_skill"));
    case "config":
      // com a tela aberta, o mesmo botão fecha e volta à sessão
      if (st.tela === "config") return fecharConfig();
      st.config = await invoke<Config>("config").catch((e) => { st.aviso = mensagem(e); return null; });
      st.salvo = "";
      iniciarRascunho();
      // sem a config, o assistente aberto pelas Configurações volta para a lista
      st.tela = st.config ? "config" : "sessao";
      return carregar();
    case "trocar-atalho": {
      const k = b.dataset.atalho as ChaveAtalho;
      st.capturando = st.capturando === k ? null : k;
      st.avisoAtalho = "";
      return render();
    }
    case "descartar-atalhos": iniciarRascunho(); return render();
    case "salvar-atalhos":
      await salvarAtalhos();
      return render();
    case "voltar": return fecharConfig();
    case "assistente":
      if (!(await podeSairDaConfig())) return;
      return abrirAssistente(true);
    case "conferir": return void conferir();
    case "comecar":
      if (await conferir()) {
        st.tela = "sessao";
        await carregar();
        $('[data-acao="nova"]')?.focus();
      }
      return;
    case "passo": return executarPasso(b.dataset.passo as PassoId);
    case "fechar-aviso": st.aviso = ""; return render();
    case "instalar-versao":
      if (st.atualizando) return;
      st.atualizando = true;
      render();
      // deu certo: o Pops fecha para o instalador; daqui só volta com erro
      await tentar(() => invoke("atualizar"));
      st.atualizando = false;
      return render();
    case "fechar-recado":
      delete st.recados[id];
      render();
      // o botão sumiu com o recado: o foco vai para a primeira ação do POP
      return $<HTMLElement>("#painel .estado .btn:not(:disabled)")?.focus();
  }
});

// o modelo do Claude salva assim que a pessoa escolhe
document.addEventListener("change", async (ev) => {
  const c = ev.target as HTMLInputElement;
  if (c.name !== "modelo_claude" || !st.config) return;
  const cfg = { ...st.config, modelo_claude: c.value };
  try {
    await invoke("salvar_config", { cfg });
    st.config = cfg;
    st.salvo = "Salvo.";
  } catch (e) {
    st.salvo = "";
    st.aviso = mensagem(e);
    desenhado.delete($("#painel")); // mesmo HTML de antes: redesenha para o campo voltar ao valor salvo
  }
  render();
});

document.addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const f = ev.target as HTMLFormElement;
  const id = st.det?.id ?? "";
  switch (f.dataset.form) {
    case "nova": {
      // "Preparando…": nem o switch religado começa uma gravação no meio
      if (preparandoMaterial()) return;
      if (!gravarATela(f)) {
        const sid = await criarDoMaterial(f, agoraLocal());
        if (!sid) return;
        disparar(sid, "gerar");
        return selecionar(sid);
      }
      const nova = lerNova(f);
      if (!nova) return;
      $<HTMLDialogElement>("#nova").close();
      f.reset();
      return tentar(async () => {
        st.sel = await invoke<string>("gravar", { nova, quando: agoraLocal() });
        st.tela = "sessao";
        await __TAURI__.window.getCurrentWindow().hide();
      });
    }
    case "ajuste": {
      const texto = lerAjuste(f);
      if (texto === null) return;
      $<HTMLDialogElement>("#ajuste").close();
      // os prints mudados vão junto: o ajuste reescreve o POP e eles se perderiam
      const prints = st.prints[id]?.lista ?? [];
      delete st.prints[id];
      disparar(id, "ajustar", { id, texto: textoAjusteComPrints(texto, prints) });
      return render();
    }
    case "codigo-login": {
      const x = instalando;
      if (!x) return;
      // o serviço recusa vazio e caractere de controle, com a frase para a pessoa
      try {
        await invoke("colar_codigo_login", { codigo: String(new FormData(f).get("codigo") ?? "") });
        x.codigo = "";
        x.envio = "enviado";
      } catch (e) {
        x.envio = { erro: mensagem(e) };
      }
      return render();
    }
    case "duvidas": {
      const dlg = $<HTMLDialogElement>("#duvidas");
      const sid = dlg.dataset.id!;
      const respostas = lerRespostas(f);
      if (!respostasCompletas(respostas)) {
        $("#duvidas-aviso").textContent = "Responda todas as perguntas ou clique em Pular.";
        return;
      }
      dlg.close();
      marcarRespondida(sid);
      return disparar(sid, "responder", { id: sid, respostas: { respostas } });
    }
  }
});

// o que a pessoa digita no campo do código fica no estado, fora do HTML: digitar não redesenha,
// e o `render` devolve o texto ao campo quando outro evento redesenha
document.addEventListener("input", (ev) => {
  const t = ev.target as HTMLInputElement;
  if (t.id === "codigo-login" && instalando) instalando.codigo = t.value;
});

// ---------- eventos do Rust (canal "app") ----------

__TAURI__.event.listen<Evento>("app", async ({ payload: ev }) => {
  switch (ev.evento) {
    case "progresso": {
      st.progresso[ev.id] = ev.texto;
      const p = document.getElementById("progresso");
      if (ev.id === st.sel && p) {
        p.textContent = ev.texto;
        // o papel avança um furo a cada notícia da IA
        const fita = document.querySelector<HTMLElement>(".andamento .fita");
        fita?.classList.remove("avanca");
        void fita?.offsetWidth;
        fita?.classList.add("avanca");
      }
      return;
    }
    case "fim": {
      delete st.progresso[ev.id];
      const recado = recadoDoFim(ev);
      if (recado) st.recados[ev.id] = recado;
      // o Parar gera sozinho e volta Ok: o tipo do erro só chega por aqui
      reagirAoErro(ev.kind);
      return carregar();
    }
    case "perguntas":
      await carregar();
      return abrirDuvidas(ev.id);
    case "login_url":
      // o navegador já abriu; o link é a reserva se ele não aparecer
      if (instalando?.id === ev.passo && instalando.acao === "entrar") {
        instalando.url = ev.url;
        render();
      }
      return;
    case "sessao":
    case "gravacao":
      return carregar();
    case "pedir_titulo":
      await carregar();
      return abrirNovaGravacao("criar");
    case "aviso":
      st.aviso = ev.texto;
      return render();
    case "atualizacao":
      st.atualizacao = ev.versao;
      return render();
    case "confirmar_sair":
      if (await perguntar("Há uma gravação ou a IA está trabalhando. Sair mesmo assim? A gravação é encerrada sem processar.", "Sair", true)) {
        await invoke("sair");
      }
      return;
  }
});

carregar();
invoke<string | null>("atualizacao_pendente").then((v) => { st.atualizacao = v; render(); }).catch(() => {});
