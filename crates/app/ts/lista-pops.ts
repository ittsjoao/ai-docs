// "Qual POP?" do diálogo de atualizar: caixa de seleção com busca sobre a lista dos POPs da wiki.
// Sem lista (a busca falhou e não há cache) ou com "Não está na lista", o campo vira texto livre.
import type { ListaPops, PopWiki } from "./tipos.js";
import { esc, normalizar, quando } from "./texto.js";

/** Como o POP se chama na wiki: `CÓD · Nome`. */
export const rotuloPopWiki = (p: PopWiki) => `${p.codigo} · ${p.nome}`;

/**
 * POPs cujo código, nome ou departamento têm todas as palavras da busca (sem acento e sem caixa).
 * O `·` do rótulo não conta como palavra: buscar pelo rótulo inteiro acha o POP.
 */
export function filtrarPops(pops: PopWiki[], busca: string): PopWiki[] {
  const palavras = normalizar(busca).replace(/·/g, " ").split(/\s+/).filter(Boolean);
  if (!palavras.length) return pops;
  return pops.filter((p) => {
    const texto = normalizar(`${p.codigo} ${p.nome} ${p.departamento}`);
    return palavras.every((w) => texto.includes(w));
  });
}

/** O POP da lista que o texto nomeia sem dúvida (rótulo inteiro ou código único), para dar o id. */
export function popPeloTexto(pops: PopWiki[], texto: string): PopWiki | null {
  const t = texto.trim();
  if (!t) return null;
  const achados = pops.filter((p) => rotuloPopWiki(p) === t || p.codigo === t.toUpperCase());
  return achados.length === 1 ? achados[0] : null;
}

/**
 * Opções da lista; `ativo` é a opção sob as setas, `escolhido` o id já escolhido. A última opção
 * (índice `pops.length`) é "Não está na lista", que passa o campo para texto livre.
 */
export function htmlOpcoesPops(pops: PopWiki[], ativo: number, escolhido: string | null): string {
  const itens = pops.map((p, i) => `<li id="nova-pop-${i}" role="option" data-i="${i}" aria-selected="${p.id === escolhido}"${i === ativo ? ' class="ativo"' : ""}>
      <span class="pop-op-nome"><span class="cod">${esc(p.codigo)}</span> · ${esc(p.nome)}</span>
      <span class="pop-op-dep">${esc(p.departamento)}</span></li>`);
  if (!pops.length) itens.push(`<li class="pop-vazio" role="option" aria-disabled="true" aria-selected="false">Nenhum POP encontrado</li>`);
  const n = pops.length;
  itens.push(`<li id="nova-pop-${n}" role="option" data-livre aria-selected="false" class="pop-livre${n === ativo ? " ativo" : ""}">Não está na lista: escrever o nome ou o código</li>`);
  return itens.join("");
}

/** Texto embaixo do campo: de quando é a lista, ou o que está acontecendo. */
export function textoDaLista(l: { carregando: boolean; falhou: boolean; temLista: boolean; atualizado: string | null; livre?: boolean }): string {
  if (l.carregando) return l.temLista ? "Atualizando a lista…" : "Carregando os POPs da wiki…";
  if (l.livre) return "Escreva o nome ou o código do POP como está na wiki.";
  if (!l.temLista && l.falhou) return "Não consegui buscar os POPs da wiki agora. Escreva o nome ou o código do POP.";
  const de = l.atualizado ? quando(l.atualizado) : "";
  if (l.falhou) return `Não consegui atualizar a lista agora.${de ? ` Lista de ${de}.` : ""}`;
  return de ? `Lista de ${de}` : "";
}

const $ = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector(sel) as T;

/** Lista guardada entre uma abertura e outra do diálogo (o cache do app vem na hora). */
const est = {
  pops: [] as PopWiki[],
  temLista: false,
  atualizado: null as string | null,
  carregando: false,
  falhou: false,
  /** A pessoa escolheu "Não está na lista": texto livre até reabrir o diálogo ou atualizar a lista. */
  livre: false,
  visiveis: [] as PopWiki[],
  ativo: -1,
  aberta: false,
};
let carga = 0;
/** Texto que o campo mostra para o POP escolhido; escrever outra coisa desfaz a escolha. */
let rotuloEscolhido = "";

const campo = () => $<HTMLInputElement>("#nova-alvo");
const idEscolhido = () => $<HTMLInputElement>("#nova-alvo-id");

/** Escolha obrigatória na lista, salvo "Não está na lista" ou sem lista nenhuma depois de falhar. */
export const listaExigida = () => !est.livre && (est.temLista || !est.falhou);

function abrirLista(aberta: boolean): void {
  est.aberta = aberta && est.temLista && listaExigida();
  const c = campo();
  $("#nova-pops").hidden = !est.aberta;
  if (listaExigida()) c.setAttribute("aria-expanded", String(est.aberta));
  if (!est.aberta) c.removeAttribute("aria-activedescendant");
}

function desenharOpcoes(): void {
  // com o POP escolhido no campo, a lista inteira aparece, com ele marcado e sob as setas
  const comEscolhido = !!idEscolhido().value && campo().value === rotuloEscolhido;
  est.visiveis = filtrarPops(est.pops, comEscolhido ? "" : campo().value);
  if (comEscolhido && est.ativo < 0) est.ativo = est.visiveis.findIndex((p) => p.id === idEscolhido().value);
  est.ativo = Math.min(est.ativo, est.visiveis.length);
  const lista = $("#nova-pops");
  lista.innerHTML = htmlOpcoesPops(est.visiveis, est.ativo, idEscolhido().value || null);
  const ativo = est.ativo >= 0 ? `nova-pop-${est.ativo}` : "";
  if (ativo && est.aberta) {
    campo().setAttribute("aria-activedescendant", ativo);
    document.getElementById(ativo)?.scrollIntoView({ block: "nearest" });
  } else campo().removeAttribute("aria-activedescendant");
}

/** Liga o campo ao modo atual: caixa de seleção com a lista ou texto livre. */
function desenharModo(): void {
  const c = campo();
  const livre = !listaExigida();
  if (livre) {
    ["role", "aria-autocomplete", "aria-controls", "aria-expanded", "aria-activedescendant"].forEach((a) => c.removeAttribute(a));
  } else {
    c.setAttribute("role", "combobox");
    c.setAttribute("aria-autocomplete", "list");
    c.setAttribute("aria-controls", "nova-pops");
    c.setAttribute("aria-expanded", String(est.aberta));
  }
  $("#nova-alvo-rot").textContent = livre ? "Qual POP? (nome ou código)" : "Qual POP?";
  c.placeholder = livre ? "" : "Busque pelo código, nome ou departamento";
  c.dataset.falta = livre ? "Escreva o nome ou o código do POP." : "Escolha o POP na lista.";
  $("#nova-lista-estado").textContent = textoDaLista(est);
  if (livre) abrirLista(false);
  desenharOpcoes();
}

/** Texto que já nomeia um POP da lista (sessão antiga sem id, código digitado) ganha o id. */
function completarEscolha(): void {
  if (idEscolhido().value || !listaExigida()) return;
  const p = popPeloTexto(est.pops, campo().value);
  if (!p) return;
  rotuloEscolhido = campo().value = rotuloPopWiki(p);
  idEscolhido().value = p.id;
}

/**
 * Pede a lista ao app; `forcar` busca na wiki mesmo com cache. O botão não desabilita (o foco
 * ficaria perdido): o app faz uma busca por vez e quem pede de novo recebe a mesma.
 */
export async function carregarPops(forcar: boolean): Promise<void> {
  const minha = ++carga;
  est.carregando = true;
  desenharModo();
  try {
    const l = await __TAURI__.core.invoke<ListaPops>("pops_wiki", { forcar });
    if (minha !== carga) return;
    Object.assign(est, { pops: l.pops, temLista: true, atualizado: l.atualizado_em, falhou: false });
    // pediu a lista de novo: volta a escolher nela
    if (forcar) est.livre = false;
    completarEscolha();
  } catch {
    if (minha !== carga) return;
    est.falhou = true;
  }
  est.carregando = false;
  desenharModo();
}

function escolher(p: PopWiki): void {
  rotuloEscolhido = campo().value = rotuloPopWiki(p);
  idEscolhido().value = p.id;
  est.ativo = -1; // o índice era da lista filtrada; a lista inteira marca o escolhido
  abrirLista(false);
  desenharOpcoes();
  // o campo deixa de estar em branco: a marca de erro sai
  campo().dispatchEvent(new Event("input", { bubbles: true }));
}

/** "Não está na lista": texto livre, sem id; o texto já escrito fica (salvo o rótulo escolhido). */
function escreverLivre(): void {
  if (idEscolhido().value) campo().value = "";
  idEscolhido().value = "";
  rotuloEscolhido = "";
  abrirLista(false);
  est.livre = true;
  desenharModo();
  campo().focus();
}

/** Prepara o campo ao abrir o diálogo; `alvo`/`alvoId` vêm do "Atualizar este POP". */
export function prepararCampoPop(alvo?: string, alvoId?: string | null): void {
  rotuloEscolhido = campo().value = alvo ?? "";
  idEscolhido().value = alvoId ?? "";
  est.ativo = -1;
  est.livre = false;
  abrirLista(false);
  completarEscolha();
  desenharModo();
  void carregarPops(false);
}

function mover(passo: number): void {
  if (!est.aberta) abrirLista(true);
  // as opções de POP e, por último, "Não está na lista"
  const n = est.visiveis.length + 1;
  est.ativo = est.ativo < 0 ? (passo > 0 ? 0 : n - 1) : (est.ativo + passo + n) % n;
  desenharOpcoes();
}

/** Escolhe a opção `i` da lista desenhada (`visiveis.length` = "Não está na lista"). */
function escolherOpcao(i: number): void {
  if (i === est.visiveis.length) escreverLivre();
  else if (est.visiveis[i]) escolher(est.visiveis[i]);
}

/** Liga o campo uma vez: digitar filtra, setas andam, Enter escolhe, Esc fecha a lista. */
export function ligarCampoPop(): void {
  const c = campo();
  c.addEventListener("input", (ev) => {
    if (!ev.isTrusted) return;
    // escreveu por cima do POP escolhido: a escolha deixa de valer
    if (c.value !== rotuloEscolhido) idEscolhido().value = "";
    est.ativo = -1;
    abrirLista(true);
    desenharOpcoes();
  });
  c.addEventListener("click", () => { if (!est.aberta) { abrirLista(true); desenharOpcoes(); } });
  c.addEventListener("keydown", (ev) => {
    if (!listaExigida()) return;
    if (ev.key === "ArrowDown") { ev.preventDefault(); mover(1); }
    else if (ev.key === "ArrowUp") { ev.preventDefault(); mover(-1); }
    else if (ev.key === "Enter" && est.aberta) {
      // com a lista aberta o Enter escolhe, não envia o formulário
      ev.preventDefault();
      if (est.ativo >= 0) escolherOpcao(est.ativo);
      else if (est.visiveis.length === 1) escolher(est.visiveis[0]);
    } else if (ev.key === "Escape" && est.aberta) {
      // fecha só a lista; o diálogo continua aberto
      ev.preventDefault();
      ev.stopPropagation();
      abrirLista(false);
    }
  });
  c.addEventListener("blur", () => abrirLista(false));
  const lista = $("#nova-pops");
  // o clique não tira o foco do campo
  lista.addEventListener("mousedown", (ev) => ev.preventDefault());
  lista.addEventListener("click", (ev) => {
    const li = (ev.target as HTMLElement).closest<HTMLElement>("li[data-i], li[data-livre]");
    if (li) escolherOpcao(li.dataset.i === undefined ? est.visiveis.length : Number(li.dataset.i));
  });
  $("#nova-lista-atualizar").addEventListener("click", () => void carregarPops(true));
}
