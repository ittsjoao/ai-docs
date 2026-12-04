// Diálogos do POP: nova gravação, perguntas da IA, pedir ajuste e as confirmações.
import type { Escopo, NovaGravacao, Perguntas, PopTipo } from "./tipos.js";
import { esc } from "./texto.js";

export interface Resposta { id: string; escolhas: string[]; outro: string | null; }
export type CampoNova = "titulo" | "alvo" | "o_que_mudou";

const $ = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector(sel) as T;

// ---------- nova gravação ----------

/** Monta o pedido de gravação; o que não vale para o modo escolhido vai como null. */
export function novaGravacao(tipo: PopTipo, campos: { titulo: string; alvo?: string; escopo?: string; o_que_mudou?: string }): NovaGravacao {
  const editar = tipo === "editar";
  const escopo: Escopo = editar && campos.escopo === "parte" ? "parte" : "inteiro";
  return {
    titulo: campos.titulo.trim(),
    tipo,
    alvo: editar ? (campos.alvo ?? "").trim() : null,
    escopo,
    o_que_mudou: escopo === "parte" ? (campos.o_que_mudou ?? "").trim() : null,
  };
}

/** Campos obrigatórios em branco, na ordem do diálogo (o serviço recusa os mesmos casos). */
export function faltandoNaNova(n: NovaGravacao): CampoNova[] {
  const falta: CampoNova[] = [];
  if (!n.titulo) falta.push("titulo");
  if (n.tipo === "editar" && !n.alvo) falta.push("alvo");
  if (n.escopo === "parte" && !n.o_que_mudou) falta.push("o_que_mudou");
  return falta;
}

/**
 * Marca os campos em branco com a frase do `data-falta` e põe o foco no primeiro.
 * Devolve se o formulário pode seguir.
 */
export function marcarFaltando(f: HTMLFormElement, nomes: string[]): boolean {
  f.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>("[data-falta]").forEach((c) => {
    const falta = nomes.includes(c.name);
    c.setAttribute("aria-invalid", String(falta));
    const msg = document.getElementById(`${c.id}-erro`);
    if (msg) msg.textContent = falta ? c.dataset.falta! : "";
  });
  const primeiro = nomes.map((n) => f.querySelector<HTMLElement>(`[name="${n}"]`)).find(Boolean);
  primeiro?.focus();
  return !primeiro;
}

function limparFaltas(f: HTMLFormElement): void {
  f.reset();
  marcarFaltando(f, []);
}

function mostrarEscopo(dlg: HTMLElement): void {
  const parte = dlg.querySelector<HTMLInputElement>('input[name="escopo"][value="parte"]')!.checked;
  dlg.querySelector<HTMLElement>('[data-so="parte"]')!.hidden = !parte;
}

export function abrirNova(tipo: PopTipo): void {
  const dlg = $<HTMLDialogElement>("#nova");
  if (dlg.open) return;
  dlg.dataset.tipo = tipo;
  limparFaltas(dlg.querySelector("form")!);
  $("#nova-cab").textContent = tipo === "editar" ? "Atualizar um POP publicado" : "Gravar novo POP";
  dlg.querySelector<HTMLElement>('[data-so="editar"]')!.hidden = tipo !== "editar";
  mostrarEscopo(dlg);
  dlg.showModal();
  $("#nova-titulo").focus();
}

/** Lê o diálogo de nova gravação; `null` se falta algo (os campos ficam marcados). */
export function lerNova(f: HTMLFormElement): NovaGravacao | null {
  const v = new FormData(f);
  const s = (k: string) => String(v.get(k) ?? "");
  const tipo = ($("#nova").dataset.tipo ?? "criar") as PopTipo;
  const nova = novaGravacao(tipo, { titulo: s("titulo"), alvo: s("alvo"), escopo: s("escopo"), o_que_mudou: s("o_que_mudou") });
  return marcarFaltando(f, faltandoNaNova(nova)) ? nova : null;
}

// ---------- perguntas da IA ----------

const rodadas = new Map<string, number>();
const respondidas = new Set<string>();

/** Depois de Responder ou Pular, a próxima vez que as perguntas abrirem é uma rodada nova. */
export function marcarRespondida(id: string): void {
  respondidas.add(id);
}

/** Rodada das perguntas desta sessão: começa em 1; reabrir sem responder não conta. */
export function proximaRodada(id: string): number {
  const atual = rodadas.get(id);
  const n = atual === undefined ? 1 : respondidas.has(id) ? atual + 1 : atual;
  respondidas.delete(id);
  rodadas.set(id, n);
  return n;
}

export function htmlPerguntas(p: Perguntas): string {
  return p.perguntas.map((q) => {
    const tipo = q.multipla ? "checkbox" : "radio";
    const opcoes = q.opcoes.map((o) =>
      `<label class="opcao"><input type="${tipo}" name="${esc(q.id)}" value="${esc(o)}"><span>${esc(o)}</span></label>`).join("");
    return `<fieldset data-q="${esc(q.id)}"><legend>${esc(q.pergunta)}</legend>
      ${q.multipla ? `<p class="dica">Pode marcar mais de uma.</p>` : ""}
      ${opcoes}
      <label class="outro"><span>Outra resposta</span><input name="${esc(q.id)}__outro"></label>
    </fieldset>`;
  }).join("");
}

export function lerRespostas(f: HTMLFormElement): Resposta[] {
  const v = new FormData(f);
  return [...f.querySelectorAll<HTMLElement>("fieldset[data-q]")].map((fs) => {
    const q = fs.dataset.q!;
    const outro = String(v.get(`${q}__outro`) ?? "").trim();
    return { id: q, escolhas: v.getAll(q).map(String), outro: outro || null };
  });
}

/** Toda pergunta tem uma opção marcada ou uma resposta escrita. */
export const respostasCompletas = (r: Resposta[]) => r.every((x) => x.escolhas.length > 0 || !!x.outro);

export function abrirPerguntas(id: string, p: Perguntas): void {
  const dlg = $<HTMLDialogElement>("#duvidas");
  // a mesma rodada já está aberta: não apaga o que a pessoa marcou
  if (dlg.open && dlg.dataset.id === id) return;
  $("#lista-duvidas").innerHTML = htmlPerguntas(p);
  $("#duvidas-rodada").textContent = `Rodada ${proximaRodada(id)}`;
  $("#duvidas-aviso").textContent = "";
  $("#lista-duvidas").scrollTop = 0;
  dlg.dataset.id = id;
  if (!dlg.open) dlg.showModal();
}

// ---------- pedir ajuste ----------

export function abrirAjuste(): void {
  const dlg = $<HTMLDialogElement>("#ajuste");
  limparFaltas(dlg.querySelector("form")!);
  dlg.showModal();
}

/** Texto do pedido de ajuste; `null` se ficou em branco (o campo fica marcado). */
export function lerAjuste(f: HTMLFormElement): string | null {
  const texto = String(new FormData(f).get("texto") ?? "").trim();
  return marcarFaltando(f, texto ? [] : ["texto"]) ? texto : null;
}

// ---------- confirmação ----------

/**
 * Pergunta antes de uma ação. O botão diz a ação (`acao`); o foco começa em Cancelar.
 * `perigo` pinta o botão de vermelho (excluir, descartar).
 */
export function perguntar(texto: string, acao: string, perigo = false): Promise<boolean> {
  const dlg = $<HTMLDialogElement>("#pergunta");
  $("#pergunta-texto").textContent = texto;
  const sim = dlg.querySelector<HTMLButtonElement>('button[value="sim"]')!;
  sim.textContent = acao;
  sim.className = `btn ${perigo ? "perigo" : "pri"}`;
  dlg.showModal();
  dlg.querySelector<HTMLButtonElement>('button[value="nao"]')!.focus();
  return new Promise((ok) => {
    dlg.onclick = (e) => {
      const v = (e.target as HTMLElement).closest("button")?.value;
      if (!v) return;
      dlg.close();
      ok(v === "sim");
    };
    dlg.oncancel = () => ok(false);
  });
}

/** Liga os comportamentos dos diálogos por delegação; chamar uma vez. */
export function ligarDialogos(): void {
  document.addEventListener("change", (ev) => {
    const alvo = ev.target as HTMLInputElement;
    if (alvo.name === "escopo") mostrarEscopo(alvo.closest("dialog")!);
  });
  // a marca de campo em branco sai assim que a pessoa escreve
  document.addEventListener("input", (ev) => {
    const c = ev.target as HTMLInputElement;
    if (c.getAttribute("aria-invalid") !== "true" || !c.value.trim()) return;
    c.setAttribute("aria-invalid", "false");
    const msg = document.getElementById(`${c.id}-erro`);
    if (msg) msg.textContent = "";
  });
}
