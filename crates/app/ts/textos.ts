// Frases que mudam com a origem da sessão: uma gravação da tela ou o material enviado (arquivo ou texto).
import type { Origem, Status } from "./tipos.js";

export interface Textos {
  /** Selo do estado no painel e em "Outras … deste POP"; o de "interrupted" e "processing" vale também na lista. */
  selo: Record<Status, string>;
  /** Andamento padrão enquanto prepara e enquanto a IA lê. */
  andamento: { processing: string; generating: string };
  /** Nota sem texto do POP: pronta para gerar e ainda sem os passos (título, texto). */
  pronta: [string, string];
  semPassos: [string, string];
  /** Pergunta do "Refazer do zero" e do "Excluir". */
  refazer: string;
  excluir: string;
  /** Fim do botão que usa a sessão na página que já existe: `Atualizar “X” …`. */
  atualizarCom: string;
  /** Título da lista das outras sessões do mesmo POP. */
  outras: string;
}

const GRAVACAO: Textos = {
  selo: {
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
  },
  andamento: { processing: "Montando o registro da gravação.", generating: "A IA está lendo a gravação." },
  pronta: ["A gravação está pronta.", "Gere o POP para a IA escrever o texto a partir do registro ao lado."],
  semPassos: ["Esta gravação ainda não foi processada.", "Processe para montar o registro e depois gere o POP."],
  refazer: "Isto descarta o texto do POP e a IA escreve de novo a partir da gravação. Continuar?",
  excluir: "A gravação será apagada deste computador. O rascunho na wiki continua lá, visível só para você.",
  atualizarCom: "com esta gravação",
  outras: "Outras gravações deste POP",
};

const MATERIAL: Textos = {
  selo: {
    ...GRAVACAO.selo,
    processing: "Preparando o material",
    ready: "Material pronto",
    // o app fechou no meio do preparo: não há gravação para processar
    interrupted: "Material incompleto",
  },
  andamento: { processing: "Preparando o material.", generating: "A IA está lendo o material." },
  pronta: ["Material pronto.", "Clique em Gerar POP."],
  semPassos: ["O material não terminou de ser preparado.", "Exclua e envie de novo."],
  refazer: "Isto descarta o texto do POP e a IA escreve de novo a partir do material. Continuar?",
  excluir: "O material enviado será apagado deste computador. O rascunho na wiki continua lá, visível só para você.",
  atualizarCom: "com este material",
  outras: "Outras sessões deste POP",
};

/** Sem origem (sessão antiga) é gravação. */
export const textosDe = (origem: Origem | undefined): Textos => origem === "material" ? MATERIAL : GRAVACAO;
