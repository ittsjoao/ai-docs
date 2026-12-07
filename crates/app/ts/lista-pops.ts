// "Qual POP?" do diálogo de atualizar: caixa de seleção com busca sobre a lista dos POPs da wiki.
// Sem lista (a busca falhou e não há cache), o campo vira texto livre como antes.
import type { ListaPops, PopWiki } from "./tipos.js";
import { esc, normalizar, quando } from "./texto.js";

/** Como o POP se chama na wiki: `CÓD · Nome`. */
export const rotuloPopWiki = (p: PopWiki) => `${p.codigo} · ${p.nome}`;

/** POPs cujo código, nome ou departamento têm todas as palavras da busca (sem acento e sem caixa). */
export function filtrarPops(pops: PopWiki[], busca: string): PopWiki[] {
  const palavras = normalizar(busca).split(/\s+/).filter(Boolean);
  if (!palavras.length) return pops;
  return pops.filter((p) => {
    const texto = normalizar(`${p.codigo} ${p.nome} ${p.departamento}`);
    return palavras.every((w) => texto.includes(w));
  });
}

/** Opções da lista; `ativo` é a opção sob as setas, `escolhido` o id já escolhido. */
export function htmlOpcoesPops(pops: PopWiki[], ativo: number, escolhido: string | null): string {
  if (!pops.length) return `<li class="pop-vazio" role="option" aria-disabled="true" aria-selected="false">Nenhum POP encontrado</li>`;
  return pops.map((p, i) => `<li id="nova-pop-${i}" role="option" data-i="${i}" aria-selected="${p.id === escolhido}"${i === ativo ? ' class="ativo"' : ""}>
      <span class="pop-op-nome"><span class="cod">${esc(p.codigo)}</span> · ${esc(p.nome)}</span>
      <span class="pop-op-dep">${esc(p.departamento)}</span></li>`).join("");
}

/** Texto embaixo do campo: de quando é a lista, ou o que está acontecendo. */
export function textoDaLista(l: { carregando: boolean; falhou: boolean; temLista: boolean; atualizado: string | null }): string {
  if (l.carregando) return l.temLista ? "Atualizando a lista…" : "Carregando os POPs da wiki…";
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
  visiveis: [] as PopWiki[],
  ativo: -1,
  aberta: false,
};
let carga = 0;
/** Texto que o campo mostra para o POP escolhido; escrever outra coisa desfaz a escolha. */
let rotuloEscolhido = "";

const campo = () => $<HTMLInputElement>("#nova-alvo");
const idEscolhido = () => $<HTMLInputElement>("#nova-alvo-id");

/** Texto livre só quando não há lista nenhuma e a busca falhou. */
export const listaExigida = () => est.temLista || !est.falhou;

function abrirLista(aberta: boolean): void {
  est.aberta = aberta && est.temLista;
  const c = campo();
  $("#nova-pops").hidden = !est.aberta;
  if (listaExigida()) c.setAttribute("aria-expanded", String(est.aberta));
  if (!est.aberta) c.removeAttribute("aria-activedescendant");
}

function desenharOpcoes(): void {
  est.visiveis = filtrarPops(est.pops, campo().value);
  est.ativo = Math.min(est.ativo, est.visiveis.length - 1);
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
  abrirLista(false);
  desenharOpcoes();
  // o campo deixa de estar em branco: a marca de erro sai
  campo().dispatchEvent(new Event("input", { bubbles: true }));
}

/** Prepara o campo ao abrir o diálogo; `alvo`/`alvoId` vêm do "Atualizar este POP". */
export function prepararCampoPop(alvo?: string, alvoId?: string | null): void {
  rotuloEscolhido = campo().value = alvo ?? "";
  idEscolhido().value = alvoId ?? "";
  est.ativo = -1;
  abrirLista(false);
  desenharModo();
  void carregarPops(false);
}

function mover(passo: number): void {
  if (!est.aberta) abrirLista(true);
  const n = est.visiveis.length;
  if (!n) return;
  est.ativo = est.ativo < 0 ? (passo > 0 ? 0 : n - 1) : (est.ativo + passo + n) % n;
  desenharOpcoes();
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
      const p = est.visiveis[est.ativo] ?? (est.visiveis.length === 1 ? est.visiveis[0] : undefined);
      if (p) escolher(p);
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
    const li = (ev.target as HTMLElement).closest<HTMLElement>("li[data-i]");
    if (li) escolher(est.visiveis[Number(li.dataset.i)]);
  });
  $("#nova-lista-atualizar").addEventListener("click", () => void carregarPops(true));
}
