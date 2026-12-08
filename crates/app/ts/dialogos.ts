// Diálogos do POP: nova gravação, perguntas da IA, pedir ajuste e as confirmações.
import type { Escopo, NovaGravacao, Pergunta, Perguntas, PopTipo } from "./tipos.js";
import { esc } from "./texto.js";
import type { RespostaSaida } from "./configuracao.js";
import { abrirImagem, urlDoPrint } from "./registro.js";
import { ligarCampoPop, listaExigida, prepararCampoPop } from "./lista-pops.js";

/** `imagem: null` = o passo fica sem print. */
export interface EscolhaPrint { n: number; imagem: string | null; }
export interface Resposta { id: string; escolhas: string[]; outro: string | null; prints?: EscolhaPrint[]; }
export type CampoNova = "titulo" | "alvo" | "o_que_mudou";

const $ = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector(sel) as T;

// ---------- nova gravação ----------

/** Monta o pedido de gravação; o que não vale para o modo escolhido vai como null. */
export function novaGravacao(tipo: PopTipo, campos: { titulo: string; alvo?: string; alvo_id?: string; escopo?: string; o_que_mudou?: string }): NovaGravacao {
  const editar = tipo === "editar";
  const escopo: Escopo = editar && campos.escopo === "parte" ? "parte" : "inteiro";
  return {
    titulo: campos.titulo.trim(),
    tipo,
    alvo: editar ? (campos.alvo ?? "").trim() : null,
    alvo_id: editar ? campos.alvo_id || null : null,
    escopo,
    o_que_mudou: escopo === "parte" ? (campos.o_que_mudou ?? "").trim() : null,
  };
}

/**
 * Campos obrigatórios em branco, na ordem do diálogo (o serviço recusa os mesmos casos).
 * `escolherNaLista`: com a lista dos POPs da wiki, o POP precisa ser escolhido nela.
 */
export function faltandoNaNova(n: NovaGravacao, escolherNaLista = false): CampoNova[] {
  const falta: CampoNova[] = [];
  if (!n.titulo) falta.push("titulo");
  if (n.tipo === "editar" && (!n.alvo || (escolherNaLista && !n.alvo_id))) falta.push("alvo");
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

/**
 * `alvo`/`alvoId`: o POP já escolhido (atualizar a partir do publicado); o escopo começa em
 * "O processo inteiro".
 */
export function abrirNova(tipo: PopTipo, alvo?: string, alvoId?: string | null): void {
  const dlg = $<HTMLDialogElement>("#nova");
  if (dlg.open) return;
  dlg.dataset.tipo = tipo;
  limparFaltas(dlg.querySelector("form")!);
  if (tipo === "editar") prepararCampoPop(alvo, alvoId);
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
  const nova = novaGravacao(tipo, { titulo: s("titulo"), alvo: s("alvo"), alvo_id: s("alvo_id"), escopo: s("escopo"), o_que_mudou: s("o_que_mudou") });
  return marcarFaltando(f, faltandoNaNova(nova, listaExigida())) ? nova : null;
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

/** Texto do passo com o negrito do POP (`**Gravar**`); o resto escapado. */
const comNegrito = (s: string) => esc(s).replace(/\*\*(.+?)\*\*/g, "<b>$1</b>");
const semMarcas = (s: string) => s.replace(/\*\*/g, "");

/** Nome de cada print; o mesmo tipo repetido ganha número. */
export function nomesDosPrints(opcoes: string[]): string[] {
  const nome = (o: string) => o.startsWith("crops/u") ? "Cópia editada" : o.startsWith("crops/") ? "Recorte do clique" : "Tela inteira";
  const total = new Map<string, number>();
  for (const o of opcoes) total.set(nome(o), (total.get(nome(o)) ?? 0) + 1);
  const visto = new Map<string, number>();
  return opcoes.map((o) => {
    const b = nome(o);
    if (total.get(b)! < 2) return b;
    const k = (visto.get(b) ?? 0) + 1;
    visto.set(b, k);
    return `${b} ${k}`;
  });
}

/**
 * Pergunta de prints: cada passo com as miniaturas e um rádio por print, mais "Sem print".
 * A primeira opção vem marcada; as imagens chegam depois, pela fila de miniaturas.
 */
function htmlPrints(q: Pergunta): string {
  const passos = (q.passos ?? []).map((p) => {
    const nome = `${esc(q.id)}__p${p.n}`;
    const nomes = nomesDosPrints(p.opcoes);
    const legenda = `Passo ${p.n} · ${comNegrito(p.texto)}`;
    const opcoes = p.opcoes.map((o, i) => `<div class="op-print">
        <button type="button" class="miniatura" data-ampliar="${esc(o)}" data-legenda="${esc(legenda)}" aria-label="Ampliar ${esc(nomes[i].toLowerCase())} do passo ${p.n}" title="Ampliar"><img data-rel="${esc(o)}" alt="${esc(semMarcas(p.texto))}"></button>
        <label class="opcao"><input type="radio" name="${nome}" value="${esc(o)}"${i === 0 ? " checked" : ""}><span>${esc(nomes[i])}</span></label>
      </div>`).join("");
    return `<li><fieldset class="passo-print" data-n="${p.n}"><legend><b>Passo ${p.n}</b> · ${comNegrito(p.texto)}</legend>
      <div class="prints">${opcoes}<label class="opcao sem-print"><input type="radio" name="${nome}" value=""><span>Sem print</span></label></div>
    </fieldset></li>`;
  }).join("");
  return `<fieldset data-q="${esc(q.id)}" data-tipo="prints"><legend>${esc(q.pergunta)}</legend>
    <p class="dica">Clique na imagem para ver maior.</p>
    <ol class="passos-print">${passos}</ol>
  </fieldset>`;
}

export function htmlPerguntas(p: Perguntas): string {
  return p.perguntas.map((q) => {
    if (q.tipo === "prints") return htmlPrints(q);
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
    if (fs.dataset.tipo === "prints") {
      const prints = [...fs.querySelectorAll<HTMLElement>("fieldset[data-n]")].map((p) => {
        const n = Number(p.dataset.n);
        return { n, imagem: String(v.get(`${q}__p${n}`) ?? "") || null };
      });
      return { id: q, escolhas: [], outro: null, prints };
    }
    const outro = String(v.get(`${q}__outro`) ?? "").trim();
    return { id: q, escolhas: v.getAll(q).map(String), outro: outro || null };
  });
}

/** Toda pergunta tem uma opção marcada ou uma resposta escrita. */
export const respostasCompletas = (r: Resposta[]) => r.every((x) => x.escolhas.length > 0 || !!x.outro || !!x.prints?.length);

/** Miniaturas pedidas ao mesmo tempo (até 40 passos × 4 prints numa pergunta). */
const PEDIDOS_JUNTOS = 4;

/**
 * Miniaturas de um diálogo: pede cada `img[data-rel]` ao app, em fila, e libera as URLs quando o
 * diálogo fecha ou muda. A que não abrir vira um aviso curto.
 */
function filaDeMiniaturas() {
  let urls: string[] = [];
  let carga = 0;
  return {
    liberar(): void {
      carga++; // miniatura que ainda chegar é descartada
      urls.forEach((u) => URL.revokeObjectURL(u));
      urls = [];
    },
    carregar(id: string, raiz: HTMLElement): void {
      const minha = carga;
      const fila = [...raiz.querySelectorAll<HTMLImageElement>("img[data-rel]")];
      const seguir = async (): Promise<void> => {
        for (let img = fila.shift(); img && minha === carga; img = fila.shift()) {
          const rel = img.dataset.rel!;
          try {
            const bytes = await __TAURI__.core.invoke<ArrayBuffer>("print", { id, rel });
            if (minha !== carga) return;
            const url = urlDoPrint(bytes, rel);
            urls.push(url);
            img.src = url;
          } catch {
            if (minha === carga) img.replaceWith(Object.assign(document.createElement("span"), { className: "miniatura-msg", textContent: "Print não encontrado" }));
          }
        }
      };
      for (let i = 0; i < PEDIDOS_JUNTOS; i++) void seguir();
    },
  };
}

const miniDuvidas = filaDeMiniaturas();
const miniGaleria = filaDeMiniaturas();

export function abrirPerguntas(id: string, p: Perguntas): void {
  const dlg = $<HTMLDialogElement>("#duvidas");
  // a mesma rodada já está aberta: não apaga o que a pessoa marcou
  if (dlg.open && dlg.dataset.id === id) return;
  miniDuvidas.liberar();
  $("#lista-duvidas").innerHTML = htmlPerguntas(p);
  miniDuvidas.carregar(id, $("#lista-duvidas"));
  $("#duvidas-rodada").textContent = `Rodada ${proximaRodada(id)}`;
  $("#duvidas-aviso").textContent = "";
  dlg.dataset.id = id;
  if (!dlg.open) dlg.showModal();
  // depois do showModal: com o diálogo fechado o scrollTop não vale e a lista voltava onde a rodada anterior parou
  $("#lista-duvidas").scrollTop = 0;
}

// ---------- trocar o print de um passo ----------

/** Galeria com todos os prints da gravação; o print atual do passo vem marcado. O nome no rádio diz qual é. */
export function htmlGaleria(prints: string[], atual: string): string {
  if (!prints.length) return `<p class="dica">Esta gravação não tem prints.</p>`;
  const nomes = nomesDosPrints(prints);
  return prints.map((rel, i) => {
    const nome = rel === atual ? `${nomes[i]} · atual` : nomes[i];
    return `<label class="op-galeria"><span class="miniatura"><img data-rel="${esc(rel)}" alt=""></span>
      <span class="opcao"><input type="radio" name="print" value="${esc(rel)}"${rel === atual ? " checked" : ""}><span>${esc(nome)}</span></span></label>`;
  }).join("");
}

/**
 * Abre a galeria para trocar o print do passo (ou escolher um, com `atual` vazio). Devolve o print
 * escolhido, ou `null` se a pessoa cancelou. `prints` vem do comando `prints`.
 */
export function escolherPrint(id: string, passo: number, atual: string, prints: string[]): Promise<string | null> {
  const dlg = $<HTMLDialogElement>("#galeria");
  const f = dlg.querySelector("form")!;
  miniGaleria.liberar();
  // sem print atual, o passo ainda não tinha imagem ("Adicionar print")
  $("#galeria-titulo").textContent = `${atual ? "Trocar" : "Escolher"} o print do passo ${passo}`;
  $("#galeria-lista").innerHTML = htmlGaleria(prints, atual);
  $("#galeria-lista").scrollTop = 0;
  miniGaleria.carregar(id, $("#galeria-lista"));
  dlg.showModal();
  (f.querySelector<HTMLInputElement>('input[name="print"]:checked') ?? f.querySelector<HTMLElement>("input, button"))?.focus();
  return new Promise((ok) => {
    f.onsubmit = (e) => {
      e.preventDefault();
      const rel = String(new FormData(f).get("print") ?? "");
      dlg.close();
      ok(rel || null);
    };
    dlg.onclose = () => ok(null); // depois do submit não muda nada: a promessa já resolveu
  });
}

// ---------- pedir ajuste ----------

/** Frase do diálogo de ajuste quando há prints mudados e não aplicados (sem os caminhos). */
export function avisoPrintsNoAjuste(n: number): string {
  if (!n) return "";
  return n === 1 ? "O print que você mudou vai junto com este pedido." : `Os ${n} prints que você mudou vão junto com este pedido.`;
}

/** `prints`: quantos prints mudados vão junto com o pedido. */
export function abrirAjuste(prints: number): void {
  const dlg = $<HTMLDialogElement>("#ajuste");
  limparFaltas(dlg.querySelector("form")!);
  const aviso = $("#ajuste-prints");
  aviso.textContent = avisoPrintsNoAjuste(prints);
  aviso.hidden = !prints;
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
  dlg.querySelector<HTMLButtonElement>('button[value="nao"]')!.textContent = "Cancelar";
  dlg.querySelector<HTMLButtonElement>('button[value="meio"]')!.hidden = true;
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

/** Alterações não salvas nas Configurações: Salvar, Descartar ou Continuar editando (Esc também continua). */
export function perguntarSaida(): Promise<RespostaSaida> {
  const dlg = $<HTMLDialogElement>("#pergunta");
  $("#pergunta-texto").textContent = "Salvar alterações?";
  const sim = dlg.querySelector<HTMLButtonElement>('button[value="sim"]')!;
  const meio = dlg.querySelector<HTMLButtonElement>('button[value="meio"]')!;
  const nao = dlg.querySelector<HTMLButtonElement>('button[value="nao"]')!;
  sim.textContent = "Salvar";
  sim.className = "btn pri";
  meio.textContent = "Descartar";
  meio.hidden = false;
  nao.textContent = "Continuar editando";
  dlg.showModal();
  nao.focus();
  return new Promise((ok) => {
    dlg.onclick = (e) => {
      const v = (e.target as HTMLElement).closest("button")?.value;
      if (!v) return;
      dlg.close();
      ok(v === "sim" ? "salvar" : v === "meio" ? "descartar" : "continuar");
    };
    dlg.oncancel = () => ok("continuar");
  });
}

/** Liga os comportamentos dos diálogos por delegação; chamar uma vez. */
export function ligarDialogos(): void {
  ligarCampoPop();
  const duvidas = $<HTMLDialogElement>("#duvidas");
  duvidas.addEventListener("close", miniDuvidas.liberar);
  $<HTMLDialogElement>("#galeria").addEventListener("close", miniGaleria.liberar);
  // a miniatura amplia por cima das perguntas, no mesmo diálogo do registro
  duvidas.addEventListener("click", (ev) => {
    const b = (ev.target as HTMLElement).closest<HTMLElement>("[data-ampliar]");
    if (b) abrirImagem(duvidas.dataset.id!, b.dataset.ampliar!, b.dataset.legenda!);
  });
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
