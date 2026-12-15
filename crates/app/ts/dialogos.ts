// Diálogos do POP: novo POP (gravação ou material), perguntas da IA, pedir ajuste e as confirmações.
import type { ApiError, Escopo, NovaGravacao, NovoMaterial, Pergunta, Perguntas, PopTipo } from "./tipos.js";
import { esc } from "./texto.js";
import type { RespostaSaida } from "./configuracao.js";
import { abrirImagem, urlDoPrint } from "./registro.js";
import { ligarCampoPop, listaExigida, prepararCampoPop } from "./lista-pops.js";

/** `imagem: null` = o passo fica sem print. */
export interface EscolhaPrint { n: number; imagem: string | null; }
export interface Resposta { id: string; escolhas: string[]; outro: string | null; prints?: EscolhaPrint[]; }
export type CampoNova = "titulo" | "alvo" | "o_que_mudou";
/** Arquivo escolhido no diálogo: sem `envio` nem `erro`, ainda está subindo. */
export interface Envio { chave: string; nome: string; envio?: string; erro?: string; }
export type CampoMaterial = "titulo" | "alvo" | "texto" | "material";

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

/** O switch "Gravar a tela" está ligado: o diálogo grava; desligado, o POP sai do material. */
export const gravarATela = (f: HTMLFormElement) => (f.elements.namedItem("gravar") as HTMLInputElement).checked;

/**
 * Mostra o que vale para o tipo do diálogo e para o switch, e troca o texto do botão.
 * Na edição o "O que muda?" vem antes do arquivo; na criação o texto é a alternativa ao arquivo.
 */
function mostrarModo(dlg: HTMLElement): void {
  const editar = dlg.dataset.tipo === "editar";
  const gravar = gravarATela(dlg.querySelector("form")!);
  const so = (nome: string, ver: boolean) => { dlg.querySelector<HTMLElement>(`[data-so="${nome}"]`)!.hidden = !ver; };
  so("editar", editar);
  so("gravar-editar", editar && gravar);
  so("parte", dlg.querySelector<HTMLInputElement>('input[name="escopo"][value="parte"]')!.checked);
  so("material", !gravar);
  $("#nova-gravar-dica").textContent = gravar ? "O Pops grava seus cliques e prints até você parar." : "O POP sai do arquivo ou do texto.";
  $("#nova-material-rot").textContent = editar ? "Arquivo de referência (opcional)" : "Material que você já tem";
  $("#nova-material-dica").textContent = editar ? "PDF, Word ou texto." : "PDF, Word ou texto. Precisa de pelo menos um arquivo ou um texto.";
  $("#nova-texto-rot").textContent = editar ? "O que muda?" : "Ou escreva o procedimento aqui";
  const arquivos = $("#nova-bloco-arquivos");
  if (editar) arquivos.before($("#nova-bloco-texto"));
  else arquivos.after($("#nova-bloco-texto"));
  if (!preparando) $("#nova-enviar").textContent = gravar ? "Começar a gravar" : editar ? "Gerar atualização" : "Gerar POP";
}

/**
 * `alvo`/`alvoId`: o POP já escolhido (atualizar a partir do publicado); o escopo começa em
 * "O processo inteiro". O switch começa ligado (gravar), como pela bandeja.
 */
export function abrirNova(tipo: PopTipo, alvo?: string, alvoId?: string | null): void {
  const dlg = $<HTMLDialogElement>("#nova");
  if (dlg.open) return;
  dlg.dataset.tipo = tipo;
  limparFaltas(dlg.querySelector("form")!);
  if (tipo === "editar") prepararCampoPop(alvo, alvoId);
  $("#nova-cab").textContent = tipo === "editar" ? "Atualizar um POP publicado" : "Novo POP";
  $("#nova-aviso").textContent = "";
  $("#nova-material-aviso").textContent = "";
  mostrarModo(dlg);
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

// ---------- novo POP a partir de material ----------

/** Monta o pedido do material; texto em branco vai como null e criar não leva alvo. */
export function novoMaterial(tipo: PopTipo, campos: { titulo: string; alvo?: string; alvo_id?: string; texto?: string }): NovoMaterial {
  const editar = tipo === "editar";
  return {
    titulo: campos.titulo.trim(),
    tipo,
    alvo: editar ? (campos.alvo ?? "").trim() : null,
    alvo_id: editar ? campos.alvo_id || null : null,
    texto: (campos.texto ?? "").trim() || null,
  };
}

/**
 * Campos em branco, na ordem do diálogo (o serviço recusa os mesmos casos). Criar precisa de um
 * arquivo ou de um texto: envio com erro não conta, o que ainda está subindo conta.
 */
export function faltandoNoMaterial(n: NovoMaterial, envios: Envio[], escolherNaLista = false): CampoMaterial[] {
  const falta: CampoMaterial[] = [];
  if (!n.titulo) falta.push("titulo");
  if (n.tipo === "editar") {
    if (!n.alvo || (escolherNaLista && !n.alvo_id)) falta.push("alvo");
    if (!n.texto) falta.push("texto");
  } else if (!n.texto && !envios.some((e) => !e.erro)) {
    falta.push("material");
  }
  return falta;
}

const MAX_ARQUIVOS = 10;
const MAX_BYTES = 50 * 1024 * 1024;

/** Recusa antes de subir, com as frases do serviço (que continua decidindo): a pessoa ouve uma voz só. */
export function recusaDoArquivo(nome: string, bytes: number): string | null {
  const ponto = nome.lastIndexOf(".");
  const ext = ponto < 0 ? "" : nome.slice(ponto + 1).toLowerCase();
  if (ext === "doc") return "Este Word é do formato antigo. Salve como .docx ou PDF e envie de novo.";
  if (!["pdf", "docx", "txt", "md"].includes(ext)) return "Envie PDF, Word (.docx) ou texto (.txt, .md).";
  if (bytes > MAX_BYTES) return "Este arquivo passa de 50 MB.";
  return null;
}

/** Um item por envio, sem espaço entre eles: a lista vazia some pelo CSS. */
export function htmlEnvios(envios: Envio[]): string {
  return envios.map((e) => {
    const estado = e.erro
      ? `<span class="envio-erro" role="alert">${esc(e.erro)}</span>`
      : e.envio ? "" : `<span class="envio-estado">Enviando…</span>`;
    return `<li data-chave="${esc(e.chave)}"><span class="envio-nome">${esc(e.nome)}</span>${estado}` +
      `<button type="button" class="btn sec mini" data-remover="${esc(e.chave)}" aria-label="Remover ${esc(e.nome)}">Remover</button></li>`;
  }).join("");
}

const mat = {
  envios: [] as Envio[],
  /** Muda quando o diálogo fecha: o envio que voltar depois disso é descartado. */
  rodada: 0,
  /** Um arquivo sobe por vez (até 10 de 50 MB). Nunca rejeita: `subir` trata os erros. */
  fila: Promise.resolve(),
  chave: 0,
};
/** "Preparando…": esperando os envios ou o `material_criar`. */
let preparando = false;
export const preparandoMaterial = () => preparando;

/** O que sobrar no disco o próximo início do app apaga: a falha aqui não interessa à pessoa. */
function descartar(envios: string[]): void {
  if (envios.length) __TAURI__.core.invoke("material_descartar", { envios }).catch(() => {});
}

const idsDosEnvios = (envios: Envio[]) => envios.flatMap((e) => e.envio ? [e.envio] : []);

/** A frase "Envie um arquivo ou escreva o procedimento." sai quando a pessoa resolve. */
function limparFaltaDoMaterial(): void {
  $("#nova-material").setAttribute("aria-invalid", "false");
  $("#nova-material-erro").textContent = "";
}

function redesenharEnvio(e: Envio): void {
  const lista = $("#nova-envios");
  const li = lista.querySelector(`li[data-chave="${e.chave}"]`);
  if (!li) return;
  const tinhaFoco = li.contains(document.activeElement);
  li.outerHTML = htmlEnvios([e]);
  if (tinhaFoco) lista.querySelector<HTMLElement>(`[data-remover="${e.chave}"]`)?.focus();
}

async function subir(arquivo: File, e: Envio, rodada: number): Promise<void> {
  const valendo = () => rodada === mat.rodada && mat.envios.includes(e);
  if (!valendo()) return; // removido, ou o diálogo fechou, antes da vez dele
  try {
    const bytes = new Uint8Array(await arquivo.arrayBuffer());
    const envio = await __TAURI__.core.invoke<string>("material_enviar", bytes, { headers: { "x-nome": encodeURIComponent(arquivo.name) } });
    if (!valendo()) return descartar([envio]);
    e.envio = envio;
  } catch (err) {
    if (!valendo()) return;
    e.erro = (err as ApiError)?.mensagem ?? "Não consegui ler este arquivo. Tente de novo.";
  }
  redesenharEnvio(e);
}

/** Arquivos escolhidos ou soltos: o que o serviço recusaria aparece já com o erro, o resto sobe. */
function enviarArquivos(arquivos: File[]): void {
  // "Preparando…": a lista já foi entregue à criação (o bloco também fica `inert`)
  if (preparando) return;
  const aviso = $("#nova-material-aviso");
  aviso.textContent = "";
  if (!arquivos.length) return;
  const novos = arquivos.map((arquivo) => ({
    arquivo,
    envio: { chave: String(++mat.chave), nome: arquivo.name, erro: recusaDoArquivo(arquivo.name, arquivo.size) ?? undefined } as Envio,
  }));
  const contam = [...mat.envios, ...novos.map((n) => n.envio)].filter((e) => !e.erro).length;
  if (contam > MAX_ARQUIVOS) {
    aviso.textContent = "Envie no máximo 10 arquivos.";
    return;
  }
  mat.envios.push(...novos.map((n) => n.envio));
  $("#nova-envios").insertAdjacentHTML("beforeend", htmlEnvios(novos.map((n) => n.envio)));
  if (novos.some((n) => !n.envio.erro)) limparFaltaDoMaterial();
  const rodada = mat.rodada;
  for (const n of novos) {
    if (!n.envio.erro) mat.fila = mat.fila.then(() => subir(n.arquivo, n.envio, rodada));
  }
}

/** "Remover": o arquivo sai da lista e do disco; o foco vai para o vizinho, ou para a área. */
function removerEnvio(chave: string): void {
  if (preparando) return;
  const i = mat.envios.findIndex((e) => e.chave === chave);
  if (i < 0) return;
  const [e] = mat.envios.splice(i, 1);
  if (e.envio) descartar([e.envio]);
  const li = $("#nova-envios").querySelector(`li[data-chave="${chave}"]`);
  const vizinho = (li?.nextElementSibling ?? li?.previousElementSibling)?.querySelector<HTMLElement>("[data-remover]");
  li?.remove();
  $("#nova-material-aviso").textContent = "";
  (vizinho ?? $("#nova-material")).focus();
}

/** Lê o diálogo no modo material; `null` se falta algo (os campos ficam marcados). */
function lerMaterial(f: HTMLFormElement): NovoMaterial | null {
  const v = new FormData(f);
  const s = (k: string) => String(v.get(k) ?? "");
  const tipo = ($("#nova").dataset.tipo ?? "criar") as PopTipo;
  const nova = novoMaterial(tipo, { titulo: s("titulo"), alvo: s("alvo"), alvo_id: s("alvo_id"), texto: s("texto") });
  return marcarFaltando(f, faltandoNoMaterial(nova, mat.envios, listaExigida())) ? nova : null;
}

function marcarPreparando(sim: boolean): void {
  preparando = sim;
  // arquivos, Remover e texto param enquanto prepara: o que mudasse aqui ficaria fora da sessão
  $('#nova [data-so="material"]').inert = sim;
  const b = $("#nova-enviar");
  if (sim) {
    b.setAttribute("aria-disabled", "true");
    b.textContent = "Preparando…";
  } else {
    b.removeAttribute("aria-disabled");
    mostrarModo($("#nova"));
  }
}

/**
 * "Gerar POP" / "Gerar atualização": espera os envios que ainda sobem, cria a sessão com eles e
 * fecha o diálogo. Devolve o id da sessão; `null` se falta algo, se o diálogo fechou enquanto os
 * envios subiam ou se o serviço recusou (a frase fica no diálogo). Fechado depois de pedir a
 * criação, a sessão já existe: o id volta do mesmo jeito.
 */
export async function criarDoMaterial(f: HTMLFormElement, quando: string): Promise<string | null> {
  if (preparando || !lerMaterial(f)) return null;
  const dlg = $<HTMLDialogElement>("#nova");
  const rodada = mat.rodada;
  $("#nova-aviso").textContent = "";
  marcarPreparando(true);
  try {
    await mat.fila;
    if (rodada !== mat.rodada) return null;
    // um envio pode ter falhado na espera e deixado a criação sem material
    const nova = lerMaterial(f);
    if (!nova) return null;
    // daqui em diante os envios são da sessão: fechar o diálogo não os descarta
    const enviados = mat.envios;
    mat.envios = [];
    try {
      const id = await __TAURI__.core.invoke<string>("material_criar", { nova, quando, envios: idsDosEnvios(enviados) });
      if (rodada === mat.rodada) dlg.close();
      return id;
    } catch (e) {
      if (rodada !== mat.rodada) {
        descartar(idsDosEnvios(enviados));
        return null;
      }
      // junta, sem sobrescrever: nada que tenha entrado no meio se perde
      mat.envios = [...enviados, ...mat.envios];
      $("#nova-aviso").textContent = (e as ApiError)?.mensagem ?? String(e);
      return null;
    }
  } finally {
    marcarPreparando(false);
  }
}

/** Área de soltar, lista dos envios e o descarte ao fechar o diálogo. */
function ligarMaterial(): void {
  const zona = $("#nova-soltar");
  const campo = $<HTMLInputElement>("#nova-material");
  campo.addEventListener("change", () => {
    enviarArquivos([...(campo.files ?? [])]);
    campo.value = ""; // escolher o mesmo arquivo de novo dispara outra vez
  });
  zona.addEventListener("dragover", (ev) => {
    ev.preventDefault();
    if (ev.dataTransfer) ev.dataTransfer.dropEffect = "copy";
    zona.classList.add("sobre");
  });
  zona.addEventListener("dragleave", (ev) => {
    if (!zona.contains(ev.relatedTarget as Node | null)) zona.classList.remove("sobre");
  });
  zona.addEventListener("drop", (ev) => {
    ev.preventDefault();
    zona.classList.remove("sobre");
    enviarArquivos([...(ev.dataTransfer?.files ?? [])]);
  });
  // fora da área, soltar um arquivo não faz nada (o WebView abriria o arquivo no lugar do app)
  for (const tipo of ["dragover", "drop"] as const) {
    document.addEventListener(tipo, (ev) => {
      if (zona.contains(ev.target as Node)) return;
      ev.preventDefault();
      if (ev.dataTransfer) ev.dataTransfer.dropEffect = "none";
    });
  }
  $("#nova-envios").addEventListener("click", (ev) => {
    const b = (ev.target as HTMLElement).closest<HTMLElement>("[data-remover]");
    if (b) removerEnvio(b.dataset.remover!);
  });
  // escrever o procedimento também resolve a falta de material
  $<HTMLTextAreaElement>("#nova-texto").addEventListener("input", (ev) => {
    if ((ev.target as HTMLTextAreaElement).value.trim()) limparFaltaDoMaterial();
  });
  $<HTMLDialogElement>("#nova").addEventListener("close", () => {
    mat.rodada++;
    descartar(idsDosEnvios(mat.envios));
    mat.envios = [];
    $("#nova-envios").innerHTML = "";
  });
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
  ligarMaterial();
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
    if (alvo.name === "escopo" || alvo.name === "gravar") mostrarModo(alvo.closest("dialog")!);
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
