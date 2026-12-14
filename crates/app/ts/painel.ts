// Centro da tela: placa, título com código, selo de estado, ações e o texto do POP (ou o andamento da IA).
import type { Detalhe, Inicio, MudancaPrint, PopFase, PopResult, Resumo, Status } from "./tipos.js";
import { icone } from "./icones.js";
import { esc, quando } from "./texto.js";
import { markdownPop, camposPop, figuraPadrao, type Figura } from "./markdown.js";
import { AO_VIVO } from "./lista.js";

export interface ContextoPainel {
  det: Detalhe;
  /** `pop.md` da sessão; `null` enquanto a IA não escreveu. */
  texto: string | null;
  progresso: string;
  inicio: Inicio | null;
  sessoes: Resumo[];
  /** Há o que rodar no "Tentar de novo". */
  podeRepetir: boolean;
  menuAberto: boolean;
  /** Prints mudados no rascunho e ainda não aplicados. */
  mudancas: MudancaPrint[];
  /** `mensagem` da última ação da IA, até a pessoa clicar em "Entendi" ou disparar outra ação. */
  recado: string | null;
  /** As outras gravações do mesmo POP (criação e atualizações), da mais recente à mais antiga. */
  outras?: Resumo[];
}

/** Outras gravações do mesmo POP: a lista mostra o POP uma vez só, e daqui se abre cada uma. */
function htmlOutras(d: Detalhe, outras: Resumo[]): string {
  if (!outras.length) return "";
  const item = (s: Resumo) => `<li><button type="button" class="link-sessao" data-sessao="${esc(s.id)}">${esc(quando(s.started_at))} · ${s.tipo === "editar" ? "atualização" : "criação"} · ${selo(s)}</button></li>`;
  // com material no meio, "gravações" não descreve todas
  const titulo = [d, ...outras].some(doMaterial) ? "Outras sessões deste POP" : "Outras gravações deste POP";
  return `<section class="outras"><h2>${titulo}</h2><ul>${outras.map(item).join("")}</ul></section>`;
}

const SELO: Record<Status, string> = {
  recording: "Gravando",
  interrupted: "Gravação interrompida",
  stopped: "Gravação parada",
  processing: "Montando o registro",
  ready: "Gravação pronta",
  generating: "A IA está escrevendo",
  awaiting: "Perguntas esperando você",
  draft: "Rascunho · só você vê",
  edit_ready: "Alterações prontas · ainda não aplicadas",
  published: "Publicado na wiki",
  error: "Não deu certo",
};

/** Frases que mudam quando o POP vem de arquivo ou texto (sem gravação). */
const doMaterial = (s: Resumo) => s.origem === "material";
const SELO_MATERIAL: Partial<Record<Status, string>> = {
  processing: "Preparando o material", ready: "Material pronto",
  // o app fechou no meio do preparo: não há gravação para processar
  interrupted: "Material incompleto",
};
const selo = (s: Resumo) => (doMaterial(s) && SELO_MATERIAL[s.status]) || SELO[s.status];

/** Material que não terminou de ser preparado: só dá para excluir e enviar de novo. */
const materialIncompleto = (d: Detalhe) => doMaterial(d) && d.status === "interrupted";

/** Gravando, montando ou com a IA trabalhando: sem refazer nem excluir. */
const OCUPADA: Status[] = ["recording", "processing", "generating"];

/** Com erro, as ações voltam a ser as da última fase boa do POP. */
const FASE_STATUS: Partial<Record<PopFase, Status>> = {
  rascunho: "draft", "edicao-pronta": "edit_ready", publicado: "published", aplicado: "published",
};

/** Como o POP se chama na wiki: `CÓD · Título`, ou só o título sem código. */
export function rotuloPop(d: Detalhe): string {
  const nome = d.pop?.titulo || d.nome_pop || d.title;
  return d.codigo ? `${d.codigo} · ${nome}` : nome;
}

const btn = (acao: string, rotulo: string, classe: "pri" | "sec", extra = "") =>
  `<button type="button" class="btn ${classe}" data-acao="${acao}"${extra}>${rotulo}</button>`;

/** Status cujas ações valem: com erro, o da última fase boa do POP. */
const statusBase = (d: Detalhe) => d.status === "error" ? (d.pop ? FASE_STATUS[d.pop.fase] : undefined) : d.status;

function htmlAcoes(c: ContextoPainel, travado: boolean): string {
  const d = c.det;
  if (materialIncompleto(d)) return btn("excluir", "Excluir", "sec");
  const base = statusBase(d);
  const ia = travado ? " disabled" : "";
  const wiki = d.url ? btn("link", `Abrir na wiki ${icone("external-link")}`, "sec", ` data-url="${esc(d.url)}"`) : "";
  const acoes: string[] = [];
  switch (base) {
    case "draft": acoes.push(btn("ajuste", "Pedir ajuste", "sec", ia), wiki, btn("publicar", "Aprovar e publicar", "pri", ia)); break;
    // a página publicada continua como está até aplicar: abrir mostra o POP atual para comparar
    case "edit_ready": acoes.push(btn("ajuste", "Pedir ajuste", "sec", ia), wiki, btn("publicar", "Aplicar na wiki", "pri", ia)); break;
    case "published": acoes.push(wiki, btn("atualizar-este", "Atualizar este POP", "pri")); break;
    case "awaiting": acoes.push(btn("responder", "Responder às perguntas", "pri", ia)); break;
    case "ready": acoes.push(btn("gerar", "Gerar POP", "pri", ia)); break;
    case "stopped":
    case "interrupted": acoes.push(btn("processar", "Processar a gravação", "pri")); break;
    // o Cancelar para a IA, não o processamento da gravação
    case "generating": acoes.push(btn("cancelar", "Cancelar", "sec")); break;
  }
  if (!OCUPADA.includes(d.status)) acoes.push(htmlMenu(c, travado));
  return acoes.join("");
}

function htmlMenu(c: ContextoPainel, travado: boolean): string {
  const refazer = c.det.status === "published" || travado ? " disabled" : "";
  return `<div class="mais">
    <button type="button" class="btn sec icone" data-acao="menu" aria-haspopup="menu" aria-expanded="${c.menuAberto}" aria-label="Mais ações">${icone("more-horizontal")}</button>
    ${c.menuAberto ? `<div class="menu" role="menu">
      <button type="button" role="menuitem" data-acao="refazer"${refazer}>Refazer do zero</button>
      <button type="button" role="menuitem" class="perigo" data-acao="excluir">Excluir</button>
    </div>` : ""}
  </div>`;
}

/** Por que as ações da IA estão travadas, quando estão. */
function motivoTrava(c: ContextoPainel): string {
  const i = c.inicio;
  if (i?.claude_erro) return "Instale o Claude Code para a IA escrever o POP.";
  if (i?.gerando && i.gerando !== c.det.id) {
    const outra = c.sessoes.find((s) => s.id === i.gerando)?.title ?? "outra gravação";
    return `Aguarde a IA terminar ${esc(outra)}.`;
  }
  return "";
}

function htmlAndamento(c: ContextoPainel): string {
  const material = doMaterial(c.det);
  const padrao = c.det.status === "processing"
    ? material ? "Preparando o material." : "Montando o registro da gravação."
    : material ? "A IA está lendo o material." : "A IA está lendo a gravação.";
  return `<div class="andamento" role="status">
    <div class="fita" aria-hidden="true"></div>
    <p id="progresso">${esc(c.progresso || padrao)}</p>
    <p class="dica">O Pops avisa quando terminar.</p>
  </div>`;
}

/** Corpo quando ainda não há texto do POP. */
function htmlSemTexto(c: ContextoPainel): string {
  const d = c.det;
  const nota = (titulo: string, texto: string) => `<div class="nota"><p class="nota-titulo">${titulo}</p><p>${texto}</p></div>`;
  switch (d.status) {
    case "recording": return nota("Faça o processo como faz no dia a dia.",
      "Ctrl+Alt+P pausa ou retoma. Ctrl+Alt+M marca um passo importante. Quando terminar, clique em Parar no trilho ao lado.");
    case "processing":
    case "generating": return "";
    case "awaiting": return nota("A IA tem perguntas antes de escrever o POP.", "Responda para ela continuar. O que você não souber, ela decide quando você clica em Pular.");
    case "stopped":
    case "interrupted": return materialIncompleto(d)
      ? nota("O material não terminou de ser preparado.", "Exclua e envie de novo.")
      : nota("Esta gravação ainda não foi processada.", "Processe para montar o registro e depois gere o POP.");
    case "ready": return doMaterial(d)
      ? nota("Material pronto.", "Clique em Gerar POP.")
      : nota("A gravação está pronta.", "Gere o POP para a IA escrever o texto a partir do registro ao lado.");
    case "error": return "";
    default: return nota("O texto deste POP não está neste computador.", d.url ? "Abra na wiki para ler a versão de lá." : "");
  }
}

const botaoPrint = (acao: string, rotulo: string) => `<button type="button" class="btn sec" data-acao="print-${acao}">${rotulo}</button>`;

/** Prints só mudam no rascunho e na edição pronta (com erro, vale a última fase boa). */
export const printsEditaveis = (d: Detalhe) => statusBase(d) === "draft" || statusBase(d) === "edit_ready";

/**
 * Figura do rascunho com a barra Trocar, Recortar, Tarjar e Remover; com uma mudança pendente,
 * mostra o print novo (ou que ele sai) e Desfazer. Só a primeira figura de cada passo ganha a barra
 * (o ajuste fala em "a imagem do passo N"). Um gancho novo por desenho do POP.
 */
export function figuraEditavel(mudancas: MudancaPrint[]): Figura {
  const comBarra = new Set<number>();
  return (rel, passo, legenda) => {
    if (passo === undefined || comBarra.has(passo)) return figuraPadrao(rel, undefined, legenda);
    comBarra.add(passo);
    const m = mudancas.find((x) => x.passo === passo);
    const desfazer = m ? botaoPrint("desfazer", "Desfazer") : "";
    const grupo = (botoes: string) => `<div class="print-barra" role="group" aria-label="Print do passo ${passo}">${botoes}</div>`;
    if (m?.tipo === "remover") {
      return `<figure class="print-pop removido" data-passo="${passo}" data-original="${esc(rel)}">
        <p class="print-msg">O print deste passo vai sair do POP.</p>${grupo(desfazer)}</figure>`;
    }
    const marca = m ? `<span class="print-mudou">Mudado</span>` : "";
    const botoes = botaoPrint("trocar", "Trocar") + botaoPrint("recortar", "Recortar") + botaoPrint("tarjar", "Tarjar") + botaoPrint("remover", "Remover");
    return `<figure class="print-pop${m ? " mudou" : ""}" data-print="${esc(m?.imagem ?? rel)}" data-passo="${passo}" data-original="${esc(rel)}">`
      + `<span class="print-carregando">${legenda}</span>${grupo(marca + botoes + desfazer)}</figure>`;
  };
}

/**
 * Passo da DESCRIÇÃO sem imagem: o botão "Adicionar print" ou, com um print já escolhido, a figura
 * pendente (sem `data-original`: Remover volta o passo a ficar sem print, por isso não há Desfazer).
 */
export function semPrintEditavel(mudancas: MudancaPrint[]): (passo: number) => string {
  return (passo) => {
    const m = mudancas.find((x) => x.passo === passo);
    if (m?.tipo !== "adicionar") {
      return `<button type="button" class="btn sec print-add" data-acao="print-adicionar" data-passo="${passo}" aria-label="Adicionar print ao passo ${passo}">Adicionar print</button>`;
    }
    const botoes = botaoPrint("recortar", "Recortar") + botaoPrint("tarjar", "Tarjar") + botaoPrint("remover", "Remover");
    return `<figure class="print-pop mudou" data-print="${esc(m.imagem)}" data-passo="${passo}" data-original="">`
      + `<span class="print-carregando">Print do passo ${passo}</span>`
      + `<div class="print-barra" role="group" aria-label="Print do passo ${passo}"><span class="print-mudou">Novo</span>${botoes}</div></figure>`;
  };
}

/** Ações cujo fim traz um `result.json` da IA (aplicar chega como `publicar`; responder continua as outras). */
const ACOES_DA_IA = ["gerar", "ajustar", "publicar", "responder"];

/** O recado que o fim de uma ação mostra: a `mensagem` da IA quando a ação deu certo; senão `null`. */
export function recadoDoFim(fim: { acao: string; pop: PopResult | null; erro: string | null }): string | null {
  const msg = fim.pop?.mensagem?.trim();
  return ACOES_DA_IA.includes(fim.acao) && !fim.erro && msg ? msg : null;
}

const htmlRecado = (msg: string) => `<div class="recado" role="status"><p><strong>Recado da IA:</strong> ${esc(msg)}</p>`
  + `${btn("fechar-recado", "Entendi", "sec")}</div>`;

/** Aviso fixo no topo do POP enquanto há prints mudados. */
export function htmlMudancas(n: number, travado: boolean): string {
  const ia = travado ? " disabled" : "";
  return `<div class="mudancas">
    <p>Você mudou ${n} ${n === 1 ? "print" : "prints"}.</p>
    ${btn("aplicar-prints", "Aplicar nos prints", "pri", ia)}${btn("descartar-prints", "Descartar", "sec")}
  </div>`;
}

export function htmlPainel(c: ContextoPainel): string {
  const d = c.det;
  const campos = c.texto ? camposPop(c.texto) : {};
  const placa = [d.pop?.departamento, campos["Periodicidade"], campos["Cargo responsável"]].filter(Boolean) as string[];
  const nome = d.pop?.titulo || d.title;
  const titulo = d.codigo ? `<span class="cod">${esc(d.codigo)}</span><span class="ponto" aria-hidden="true">·</span>${esc(nome)}` : esc(nome);
  const motivo = motivoTrava(c);
  const vivo = AO_VIVO.includes(d.status) ? " vivo" : d.status === "error" ? " erro" : "";

  const erro = d.status === "error" ? `<div class="falha" role="alert">
      <p><strong>Não deu certo.</strong> ${esc(d.error || "A última ação parou no meio.")}</p>
      ${d.pagina_existente
        // a pessoa escolheu atualizar a página que já existe: a mesma gravação serve para isso
        ? btn("converter-edicao", `Atualizar “${esc(d.pagina_existente)}” ${doMaterial(d) ? "com este material" : "com esta gravação"}`, "pri")
        : c.podeRepetir ? btn("repetir", "Tentar de novo", "pri") : ""}
    </div>` : "";
  const andamento = d.status === "processing" || d.status === "generating" ? htmlAndamento(c) : "";
  const editavel = c.texto !== null && printsEditaveis(d);
  const mudancas = editavel && c.mudancas.length ? htmlMudancas(c.mudancas.length, !!motivo) : "";
  const recado = c.recado ? htmlRecado(c.recado) : "";
  const corpo = c.texto
    ? `${mudancas}<article class="pop">${editavel
      ? markdownPop(c.texto, figuraEditavel(c.mudancas), semPrintEditavel(c.mudancas))
      : markdownPop(c.texto)}</article>`
    : htmlSemTexto(c);

  return `${placa.length ? `<p class="placa">${placa.map((p) => `<span>${esc(p)}</span>`).join("")}</p>` : ""}
    <h1>${titulo}</h1>
    <div class="estado">
      <span class="selo${vivo}">${selo(d)}</span>
      ${htmlAcoes(c, !!motivo)}
    </div>
    ${motivo ? `<p class="dica trava">${motivo}</p>` : ""}
    ${erro}${andamento}${recado}${corpo}${htmlOutras(d, c.outras ?? [])}`;
}

/** Nenhuma gravação ainda. */
export const htmlPrimeiroUso = () =>
  `<p class="primeiro">Crie seu primeiro POP: clique em <strong>Novo POP</strong> e faça o processo como faz no dia a dia, ou envie o PDF, Word ou texto que você já tem.</p>`;

/** A lista ou a sessão não carregou. */
export const htmlFalhaCarga = (msg: string) => `<div class="falha" role="alert">
  <p><strong>Não foi possível carregar seus POPs.</strong> ${esc(msg)}</p>
  ${btn("recarregar", "Tentar de novo", "pri")}
</div>`;
