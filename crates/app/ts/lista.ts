// Lista "Seus POPs" no trilho: código, nome e situação de cada gravação.
import type { Resumo, Status } from "./tipos.js";
import { esc, quando } from "./texto.js";

/** Situações que esperam pela pessoa ou estão acontecendo agora: tinta âmbar. */
export const AO_VIVO: Status[] = ["recording", "awaiting"];

/** Situação curta, em palavras de quem usa. */
export function situacao(s: Resumo): string {
  switch (s.status) {
    case "recording": return "Gravando agora";
    case "interrupted": return s.origem === "material" ? "Material incompleto" : "Gravação interrompida";
    case "stopped": return "Gravação parada";
    case "processing": return s.origem === "material" ? "Preparando o material" : "Montando o registro";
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

/** As gravações de um POP: a mais recente representa o POP na lista. */
export interface GrupoPop { atual: Resumo; anteriores: Resumo[]; }

/**
 * Junta as gravações da mesma página da wiki (criação e atualizações). `sessoes` vem da mais
 * recente para a mais antiga; gravação sem página ainda fica sozinha.
 */
export function agruparPorPop(sessoes: Resumo[]): GrupoPop[] {
  const grupos = new Map<string, GrupoPop>();
  for (const s of sessoes) {
    const g = grupos.get(s.doc_id ?? `sessao:${s.id}`);
    if (g) g.anteriores.push(s);
    else grupos.set(s.doc_id ?? `sessao:${s.id}`, { atual: s, anteriores: [] });
  }
  return [...grupos.values()];
}

/** Grupo da sessão (ela pode ser uma gravação anterior do POP). */
export const grupoDe = (grupos: GrupoPop[], id: string | null) =>
  grupos.find((g) => g.atual.id === id || g.anteriores.some((s) => s.id === id));

/** Nome e código do POP: da gravação que já os tem, senão da mais recente. */
export const nomeDoGrupo = (g: GrupoPop) => {
  const todas = [g.atual, ...g.anteriores];
  return {
    codigo: todas.find((s) => s.codigo)?.codigo ?? null,
    nome: todas.find((s) => s.nome_pop)?.nome_pop ?? g.atual.title,
  };
};

export function htmlLista(sessoes: Resumo[], sel: string | null): string {
  if (!sessoes.length) return `<li class="lista-vazia">Nenhum POP ainda.</li>`;
  return agruparPorPop(sessoes).map((g) => {
    const s = g.atual;
    const atual = s.id === sel || g.anteriores.some((a) => a.id === sel);
    const { codigo: cod, nome } = nomeDoGrupo(g);
    return `<li><button type="button" class="item${atual ? " sel" : ""}" data-sessao="${esc(s.id)}"${atual ? ` aria-current="true"` : ""}>
      <span class="cod${cod ? "" : " sem"}">${esc(cod ?? codigo(s))}</span>
      <span class="nome">${esc(nome)}</span>
      <span class="sit${AO_VIVO.includes(s.status) ? " vivo" : ""}">${situacao(s)}</span>
    </button></li>`;
  }).join("");
}
