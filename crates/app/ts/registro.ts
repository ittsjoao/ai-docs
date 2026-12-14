// Registro da gravação (coluna da direita): uma linha zebrada por passo, hora à direita; o clique abre o print.
import type { Candidato, Detalhe } from "./tipos.js";
import { esc, hora, duracao, quando } from "./texto.js";
import { icone } from "./icones.js";

/** O que a pessoa fez, numa linha: ação e alvo em negrito, texto digitado por extenso. */
function descricao(c: Candidato): string {
  const nome = c.el?.name.trim();
  const alvo = nome ? `<b>${esc(nome)}</b>` : "";
  const teclas = c.keys.length ? esc(c.keys.join(" + ")) : "";
  switch (c.kind) {
    case "click": return nome ? `clique · ${alvo}` : "clique na tela";
    case "double_click": return nome ? `clique duplo · ${alvo}` : "clique duplo na tela";
    case "drag": return nome ? `arrastou · ${alvo}` : "arrastou na tela";
    case "key": return `tecla · ${teclas || "sem nome"}`;
    case "switch": return `janela · <b>${esc(c.window || c.app)}</b>`;
    case "fill": {
      const texto = c.input?.text;
      const digitou = texto ? `digitou <em>${esc(texto)}</em>` : `digitou ${c.input?.chars ?? 0} caracteres`;
      return digitou + (nome ? ` · campo ${esc(nome)}` : "") + (teclas ? ` · ${teclas}` : "");
    }
  }
}

const print = (c: Candidato) => c.crop ?? c.context_shot;

/** Texto do registro quando ainda não há passos. */
function semPassos(d: Detalhe): string {
  switch (d.status) {
    case "recording": return "Gravando agora. Os cliques e o texto digitado aparecem aqui quando você parar.";
    case "processing": return "Montando o registro da gravação.";
    case "stopped":
    case "interrupted": return "Processe a gravação para ver o registro.";
    default: return d.candidatos === null ? "Esta gravação ainda não tem registro." : "Nenhum clique foi registrado nesta gravação.";
  }
}

/** Recolhido, o registro vira uma faixa estreita só com o botão que o reabre. */
export function htmlRegistro(d: Detalhe | null, itens: Candidato[], recolhido = false): string {
  if (recolhido) {
    return `<button type="button" class="btn sec icone" data-acao="registro" aria-expanded="false" aria-label="Abrir registro" title="Abrir registro">${icone("panel-right-open")}</button>
      <h2 id="reg-titulo" class="reg-vertical">Registro da gravação</h2>`;
  }
  const cab = (sub: string) => `<header class="cab"><div class="cab-topo"><h2 id="reg-titulo">Registro da gravação</h2>
    <button type="button" class="btn sec icone" data-acao="registro" aria-expanded="true" aria-label="Recolher registro" title="Recolher registro">${icone("panel-right-close")}</button></div><p>${sub}</p></header>`;
  if (!d) return cab("O registro de cada gravação aparece aqui.");
  const gravado = quando(d.started_at);
  const topo = cab(gravado ? `Gravado em ${gravado} · base do texto ao lado` : "Base do texto ao lado");
  if (!itens.length) return `${topo}<p class="reg-vazio">${semPassos(d)}</p>`;

  let janela = "";
  const linhas = itens.map((c, i) => {
    const onde = c.window || c.app;
    const mudou = c.kind !== "switch" && onde !== janela;
    janela = onde;
    const marcado = c.flags.includes("important") ? ` · <span class="marcado">passo marcado</span>` : "";
    const conteudo = `<span class="acao">${descricao(c)}${marcado}${mudou ? `<span class="onde">${esc(onde)}</span>` : ""}</span><time>${hora(c.t)}</time>`;
    return print(c)
      ? `<li><button type="button" class="linha" data-print="${i}" title="Ver o print">${conteudo}</button></li>`
      : `<li><div class="linha">${conteudo}</div></li>`;
  }).join("");

  const prints = itens.filter(print).length;
  const rodape = [`${itens.length} ${itens.length === 1 ? "evento" : "eventos"}`, `${prints} ${prints === 1 ? "print" : "prints"}`];
  if (d.duration_ms) rodape.push(duracao(d.duration_ms));
  return `${topo}<ol class="reg">${linhas}</ol><p class="rodape">${rodape.join(" · ")}</p>`;
}

let urlAberta: string | null = null;
/** Só a resposta do último print pedido entra no diálogo (cliques rápidos chegam fora de ordem). */
let pedidoAtual = 0;

/** Abre o print do passo do registro, ou o do material pelo caminho (`legendaHtml` já escapada). */
export function abrirPrint(id: string, alvo: Candidato | string, legendaHtml = ""): Promise<void> {
  if (typeof alvo === "string") return abrirImagem(id, alvo, legendaHtml);
  const rel = print(alvo);
  return rel ? abrirImagem(id, rel, descricao(alvo), hora(alvo.t)) : Promise.resolve();
}

/**
 * Abre um print da sessão num `<dialog>`; o `<img>` só nasce com a imagem já carregada.
 * `legendaHtml` já vem escapado.
 */
export async function abrirImagem(id: string, rel: string, legendaHtml: string, quando = ""): Promise<void> {
  const n = ++pedidoAtual;
  const dlg = document.getElementById("print") as HTMLDialogElement;
  const corpo = document.getElementById("print-corpo")!;
  const legenda = document.getElementById("print-legenda")!;
  legenda.innerHTML = legendaHtml;
  document.getElementById("print-hora")!.textContent = quando;
  corpo.innerHTML = `<p class="print-msg">Abrindo o print.</p>`;
  if (!dlg.open) dlg.showModal();
  try {
    const bytes = await __TAURI__.core.invoke<ArrayBuffer>("print", { id, rel });
    if (n !== pedidoAtual || !dlg.open) return;
    fecharUrl();
    urlAberta = urlDoPrint(bytes, rel);
    const img = document.createElement("img");
    // a legenda da pergunta de prints já começa com "Passo N"
    const texto = legenda.textContent ?? "";
    img.alt = /^(Passo|Print) /.test(texto) ? texto : `Print do passo: ${texto}`;
    img.src = urlAberta;
    corpo.replaceChildren(img);
  } catch {
    if (n !== pedidoAtual) return;
    corpo.innerHTML = `<p class="print-msg">Não foi possível abrir este print. Ele pode ter sido apagado da pasta da gravação.</p>`;
  }
}

/** URL de blob para os bytes de um print (devolvidos pelo comando `print`). */
export const urlDoPrint = (bytes: ArrayBuffer, rel: string) =>
  URL.createObjectURL(new Blob([bytes], { type: /\.jpe?g$/i.test(rel) ? "image/jpeg" : "image/png" }));

function fecharUrl(): void {
  if (urlAberta) URL.revokeObjectURL(urlAberta);
  urlAberta = null;
}

/** Fecha no botão, no Esc ou no clique fora da imagem e libera a memória da imagem. */
export function ligarPrint(): void {
  const dlg = document.getElementById("print") as HTMLDialogElement;
  dlg.addEventListener("click", (e) => {
    const t = e.target as HTMLElement;
    if (t === dlg || t.closest("[data-fechar]")) dlg.close();
  });
  dlg.addEventListener("close", () => {
    pedidoAtual++; // resposta que ainda chegar é descartada
    fecharUrl();
    document.getElementById("print-corpo")!.replaceChildren();
  });
}
