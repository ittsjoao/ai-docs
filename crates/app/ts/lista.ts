// Lista "Seus POPs" no trilho: código, nome e situação de cada gravação.
import type { Resumo, Status } from "./tipos.js";
import { esc, quando } from "./texto.js";

/** Situações que esperam pela pessoa ou estão acontecendo agora: tinta âmbar. */
export const AO_VIVO: Status[] = ["recording", "awaiting"];

/** Situação curta, em palavras de quem usa. */
export function situacao(s: Resumo): string {
  switch (s.status) {
    case "recording": return "Gravando agora";
    case "interrupted": return "Gravação interrompida";
    case "stopped": return "Gravação parada";
    case "processing": return "Montando o registro";
    case "ready": return "Pronta para gerar o POP";
    case "generating": return s.tipo === "editar" ? "Atualizando · gerando texto" : "Gerando o texto";
    // a contagem de perguntas não vem na lista: fica a frase sem número
    case "awaiting": return "Perguntas esperando você";
    case "draft": return "Rascunho na wiki";
    case "edit_ready": return "Alterações prontas para aplicar";
    case "published": {
      // a lista só traz a data da gravação: é a referência de quando o POP foi feito
      const dia = quando(s.started_at).split(" ")[0];
      return dia ? `Publicado · ${dia}` : "Publicado";
    }
    case "error": return "Não deu certo · abra para ver";
  }
}

/** Código do POP ou, antes de ter um, o que a gravação vai fazer. */
const codigo = (s: Resumo) => s.codigo ?? (s.tipo === "editar" ? "edição" : "novo");

export function htmlLista(sessoes: Resumo[], sel: string | null): string {
  if (!sessoes.length) return `<li class="lista-vazia">Nenhum POP ainda.</li>`;
  return sessoes.map((s) => {
    const atual = s.id === sel;
    return `<li><button type="button" class="item${atual ? " sel" : ""}" data-sessao="${esc(s.id)}"${atual ? ` aria-current="true"` : ""}>
      <span class="cod${s.codigo ? "" : " sem"}">${esc(codigo(s))}</span>
      <span class="nome">${esc(s.title)}</span>
      <span class="sit${AO_VIVO.includes(s.status) ? " vivo" : ""}">${situacao(s)}</span>
    </button></li>`;
  }).join("");
}
