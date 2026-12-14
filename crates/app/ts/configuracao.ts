// Configuração inicial (assistente em tela inteira) e a tela de Configurações.
import type { AcaoPasso, Atalhos, Config, Inicio, Passo, PassoId } from "./tipos.js";
import { icone } from "./icones.js";
import { esc } from "./texto.js";
import { htmlEscolha, type OpcaoEscolha } from "./escolha.js";

export interface Assistente {
  /** Resultado da última conferência; `null` antes da primeira. */
  passos: Passo[] | null;
  conferindo: boolean;
  /** Clicou em "Entrar" neste passo e o passo seguiu em falta: o login não terminou. */
  entrou: PassoId | null;
  /** Falha do último clique (`id` do passo) ou da conferência (`id` nulo). */
  erro: { id: PassoId | null; mensagem: string } | null;
  /** Aberto pelas Configurações: tem "Voltar". */
  deConfig: boolean;
}

/**
 * O passo cujo botão a pessoa clicou, enquanto o `executar_passo` roda; `url`: o login aberto.
 * `codigo`: o que está no campo do código do login do Claude; `envio`: o resultado do último envio.
 */
export interface Execucao {
  id: PassoId; acao: AcaoPasso; url?: string;
  codigo?: string; envio?: "enviado" | { erro: string };
}

export const novoAssistente = (deConfig: boolean): Assistente =>
  ({ passos: null, conferindo: false, entrou: null, erro: null, deConfig });

export const tudoOk = (p: Passo[] | null): boolean => !!p?.length && p.every((x) => x.estado === "ok");

const ORDEM: PassoId[] = ["claude", "skill", "wiki", "python", "libreoffice"];

const NOME: Record<PassoId, string> = {
  claude: "Claude Code",
  skill: "Skill de POP",
  wiki: "Wiki da Auster",
  python: "Python",
  libreoffice: "LibreOffice",
};

const BOTAO: Record<AcaoPasso, string> = { instalar: "Instalar", conectar: "Conectar", entrar: "Entrar" };
/** Rótulo curto do selo enquanto o passo roda; a explicação vai abaixo do detalhe. */
const RODANDO: Record<AcaoPasso, string> = { instalar: "Instalando…", conectar: "Conectando…", entrar: "Entrando…" };

const ENTRANDO = "O navegador abriu na página de login. Entre com seu usuário; o Pops confere sozinho quando você terminar.";
/** A página de login do Claude termina num código que a CLI espera: a pessoa cola no Pops. */
const ENTRANDO_CLAUDE = "O navegador abriu na página de login. Entre com sua conta; se a página mostrar um código, copie e cole abaixo.";
const LINK_RESERVA = "Se o navegador não abriu, clique aqui.";

/**
 * Campo do código que a página de login do Claude mostra; o envio vai para o `colar_codigo_login`.
 * Sai sem `value`: o texto digitado fica em `x.codigo` e o app o devolve ao campo.
 */
export function htmlCodigoLogin(x: Execucao): string {
  const erro = typeof x.envio === "object" ? x.envio.erro : "";
  const resultado = erro
    ? `<p class="erro-campo" role="alert">${esc(erro)}</p>`
    : x.envio === "enviado" ? `<p class="passo-nota" role="status">Código enviado. Aguarde o Pops conferir o login.</p>` : "";
  return `<form class="campo-bloco codigo-login" data-form="codigo-login">
    <label for="codigo-login">Código que apareceu no navegador</label>
    <div class="codigo-campo"><input id="codigo-login" name="codigo" autocomplete="off" spellcheck="false"${erro ? ` aria-invalid="true"` : ""}><button type="submit" class="btn sec">Enviar código</button></div>
    ${resultado}
  </form>`;
}

/** O login terminou e o passo continua em falta. */
const LOGIN_FALHOU = "Não deu para concluir o login. Clique em Entrar de novo.";

/** Link para abrir de novo o endereço do login (o clique vai para o `abrir_link`). */
export const htmlLinkReserva = (url: string): string =>
  `<a class="link" data-link="${esc(url)}" role="link" tabindex="0">${LINK_RESERVA}</a>`;

/** Python e LibreOffice instalam pelo winget, que pede o UAC. */
const PEDE_ADMIN: PassoId[] = ["python", "libreoffice"];

function htmlPasso(a: Assistente, x: Execucao | null, id: PassoId, n: number): string {
  const p = a.passos?.find((y) => y.id === id);
  const rodando = x?.id === id ? x.acao : null;
  // um clique por vez: o serviço não segura dois instaladores juntos
  const travado = a.conferindo || x ? ` aria-disabled="true"` : "";
  let estado = "conferindo";
  // a conferência falhou antes de devolver os passos
  let texto = a.erro && !a.conferindo ? "Clique em Conferir de novo." : "Conferindo…";
  let acao = "";
  const extra: string[] = [];
  if (p) {
    estado = p.estado;
    switch (p.estado) {
      case "ok":
        texto = p.detalhe;
        acao = `<span class="pronto">${icone("check")}Pronto</span>`;
        break;
      case "falta":
        texto = p.detalhe;
        if (rodando === "entrar") {
          extra.push(`<p class="passo-nota como">${id === "claude" ? ENTRANDO_CLAUDE : ENTRANDO}</p>`);
          if (x?.url) extra.push(`<p class="passo-nota">${htmlLinkReserva(x.url)}</p>`);
          if (id === "claude" && x) extra.push(htmlCodigoLogin(x));
        }
        acao = rodando
          ? `<span class="selo vivo">${RODANDO[rodando]}</span>`
          : `<button type="button" class="btn ${p.acao === "entrar" ? "sec" : "pri"}" data-acao="passo" data-passo="${id}"${travado}>${BOTAO[p.acao]}</button>`;
        if (p.acao === "instalar" && PEDE_ADMIN.includes(id)) {
          extra.push(`<p class="passo-nota">${icone("circle-alert")}<span>O Windows vai pedir confirmação de administrador; é só aceitar.</span></p>`);
        }
        // enquanto o login roda o passo ainda está em falta: não é a falha
        if (p.acao === "entrar" && a.entrou === id && !rodando) {
          extra.push(`<p class="passo-nota como">${LOGIN_FALHOU}</p>`);
        }
        break;
      case "bloqueado":
        texto = "Aguardando o passo anterior";
        break;
      case "erro":
        texto = p.mensagem;
        break;
    }
  }
  if (a.erro?.id === id) extra.push(`<p class="passo-falha" role="alert">${esc(a.erro.mensagem)}</p>`);
  return `<li class="passo" data-estado="${rodando ? "rodando" : estado}">
    <span class="passo-num" aria-hidden="true">${n}</span>
    <div class="passo-info">
      <p class="passo-nome">${NOME[id]}</p>
      <p class="passo-estado">${esc(texto)}</p>
      ${extra.join("")}
    </div>
    <div class="passo-acao">${acao}</div>
  </li>`;
}

function statusAssistente(a: Assistente, x: Execucao | null): string {
  if (x) return `${NOME[x.id]}: ${RODANDO[x.acao]}`;
  if (a.conferindo || (!a.passos && !a.erro)) return "Conferindo…";
  if (a.erro && !a.erro.id) return a.erro.mensagem;
  if (tudoOk(a.passos)) return "Tudo pronto. Você já pode gravar seus POPs.";
  return "";
}

/**
 * `executando` vem de fora do `Assistente`: a instalação continua mesmo se a pessoa sair e
 * abrir a tela de novo, e até ela acabar nada deixa começar outra.
 */
export function htmlAssistente(a: Assistente, executando: Execucao | null = null): string {
  const x = executando;
  const ocupado = a.conferindo || x ? ` aria-disabled="true"` : "";
  const botoes = [
    a.deConfig ? `<button type="button" class="btn sec" data-acao="config"${x ? ` aria-disabled="true"` : ""}>Voltar</button>` : "",
    `<button type="button" class="btn sec" data-acao="conferir"${ocupado}>Conferir de novo</button>`,
    tudoOk(a.passos) ? `<button type="button" class="btn pri" data-acao="comecar"${ocupado}>Começar a usar</button>` : "",
  ];
  return `<div class="ass-trilho"><p class="marca">Pops</p></div>
  <div class="ass-corpo">
    <h1 id="ass-titulo" tabindex="-1">Configuração inicial</h1>
    <p class="ass-intro">O Pops confere o que é preciso neste computador. Cada passo depende do anterior, e nada é instalado sem o seu clique.</p>
    <ol class="passos" aria-labelledby="ass-titulo">${ORDEM.map((id, i) => htmlPasso(a, x, id, i + 1)).join("")}</ol>
    <div class="ass-fim">
      <p class="ass-status${a.erro && !a.erro.id ? " falhou" : ""}" role="status">${esc(statusAssistente(a, x))}</p>
      <div class="botoes">${botoes.join("")}</div>
    </div>
  </div>`;
}

// ---------- Configurações ----------

const MODELOS: OpcaoEscolha[] = [
  { valor: "sonnet", rotulo: "Sonnet", detalhe: "Padrão" },
  { valor: "opus", rotulo: "Opus" },
  { valor: "haiku", rotulo: "Haiku" },
];

function opcoesModelo(atual: string): OpcaoEscolha[] {
  if (MODELOS.some((m) => m.valor === atual)) return MODELOS;
  // valor escrito à mão no config.json (ou vazio, padrão da conta): continua escolhível
  return [...MODELOS, { valor: atual, rotulo: atual || "Padrão da sua conta" }];
}

export const ATALHOS_PADRAO: Atalhos = { pausar: "Ctrl+Alt+P", marcar: "Ctrl+Alt+M" };

export type ChaveAtalho = keyof Atalhos;

const ROTULO_ATALHO: Record<ChaveAtalho, { nome: string; dica: string }> = {
  pausar: { nome: "Pausar", dica: "Pausa ou retoma a gravação" },
  marcar: { nome: "Marcar", dica: "Marca um passo importante" },
};

export const atalhosSalvos = (c: Config): Atalhos => ({ ...ATALHOS_PADRAO, ...c.captura?.atalhos });

/** O formulário das Configurações difere do que está salvo? (a confirmação ao sair usa isto) */
export const atalhosAlterados = (salvos: Atalhos, rascunho: Atalhos): boolean =>
  salvos.pausar !== rascunho.pausar || salvos.marcar !== rascunho.marcar;

export type RespostaSaida = "salvar" | "descartar" | "continuar";
export type Saida = "sair" | "perguntar" | "ficar" | "salvar";

/**
 * Sair das Configurações (fechar, trocar de tela): sem alteração sai direto; com alteração pergunta,
 * e a resposta decide: Continuar editando fica, Descartar sai sem salvar, Salvar salva antes de sair.
 */
export function decidirSaida(sujo: boolean, resposta: RespostaSaida | null): Saida {
  if (!sujo) return "sair";
  switch (resposta) {
    case "continuar": return "ficar";
    case "descartar": return "sair";
    case "salvar": return "salvar";
    default: return "perguntar";
  }
}

export const ERRO_ATALHOS_IGUAIS = "Os dois atalhos precisam ser diferentes.";
export const ATALHOS_GRAVANDO = "Pare a gravação antes de trocar os atalhos.";
export const DICA_CAPTURA = "Aperte Ctrl e Alt juntos com uma letra ou número. Esc cancela.";
export const AVISO_SEM_CTRL_ALT = "Use Ctrl+Alt e uma letra ou número.";
export const AVISO_ALTGR = "Esse atalho já digita um caractere no teclado brasileiro. Escolha outra letra.";

/** Teclas que com AltGr (Ctrl+Alt no ABNT2) digitam um caractere; espelha `TECLAS_DE_ALTGR` do core. */
const TECLAS_DE_ALTGR = "QWEC123456";

/**
 * Combinação do teclado como texto de atalho, ou a frase do motivo da recusa: só vale Ctrl e Alt
 * juntos mais letra ou número, fora as teclas de AltGr. Usa `code` e não `key`: com Ctrl+Alt o
 * `key` vem trocado. Espelha `Atalho::parse` do core.
 */
export function atalhoDoTeclado(e: { code: string; ctrlKey: boolean; altKey: boolean }): { atalho: string } | { aviso: string } {
  const m = /^(?:Key([A-Z])|Digit([0-9]))$/.exec(e.code);
  if (!m || !e.ctrlKey || !e.altKey) return { aviso: AVISO_SEM_CTRL_ALT };
  const tecla = m[1] ?? m[2];
  if (TECLAS_DE_ALTGR.includes(tecla)) return { aviso: AVISO_ALTGR };
  return { atalho: `Ctrl+Alt+${tecla}` };
}

export interface ContextoConfig {
  config: Config; inicio: Inicio; salvo: string;
  /** Um passo da configuração inicial ainda está instalando. */
  instalando: boolean;
  /** Atalhos escolhidos na tela, salvos ou não; sem isto vale o que está na config. */
  atalhos?: Atalhos;
  /** Atalho esperando a próxima combinação. */
  capturando?: ChaveAtalho | null;
  /** Frase sobre os atalhos (captura recusada ou falha ao salvar). */
  avisoAtalho?: string;
}

function htmlAtalhos(salvos: Atalhos, a: Atalhos, capturando: ChaveAtalho | null, aviso: string, gravando: boolean): string {
  const alterado = atalhosAlterados(salvos, a);
  const iguais = a.pausar === a.marcar;
  const frase = gravando ? ATALHOS_GRAVANDO : capturando ? DICA_CAPTURA : iguais ? ERRO_ATALHOS_IGUAIS : aviso;
  const linhas = (Object.keys(ROTULO_ATALHO) as ChaveAtalho[]).map((k) => {
    const em = capturando === k;
    const nome = ROTULO_ATALHO[k].nome.toLowerCase();
    return `<div><dt>${ROTULO_ATALHO[k].dica}</dt>
      <dd>${em ? `<kbd class="captura">Aperte…</kbd>` : `<kbd>${esc(a[k])}</kbd>`}<button type="button" class="btn lapis" data-acao="trocar-atalho" data-atalho="${k}" aria-label="${em ? `Cancelar a troca do atalho de ${nome}` : `Alterar o atalho de ${nome}`}" title="${em ? "Cancelar" : "Alterar"}"${em ? ` aria-pressed="true"` : ""}${gravando ? " disabled" : ""}>${icone(em ? "x" : "pencil")}</button></dd></div>`;
  }).join("");
  return `<dl class="atalhos">${linhas}</dl>
    <p class="dica atalho-aviso${iguais && !capturando ? " falhou" : ""}" role="status">${esc(frase)}</p>
    ${alterado ? `<div class="botoes"><button type="button" class="btn pri" data-acao="salvar-atalhos"${iguais || capturando || gravando ? " disabled" : ""}>Salvar atalhos</button><button type="button" class="btn sec" data-acao="descartar-atalhos">Descartar</button></div>` : ""}`;
}

export function htmlConfiguracoes({ config: c, inicio: i, salvo, instalando, atalhos, capturando = null, avisoAtalho = "" }: ContextoConfig): string {
  const sk = i.skill;
  const quando = sk.editada_em
    ? new Date(sk.editada_em).toLocaleString("pt-BR", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" }).replace(",", "")
    : "";
  const gravando = i.gravacao !== "parado";
  return `<h1>Configurações</h1>
  <div class="config">
    <section class="ajuste">
      <p><span id="cfg-modelo-rot">Modelo do Claude</span><span class="dica">Vale a partir da próxima geração.</span></p>
      <div>${htmlEscolha("modelo_claude", "cfg-modelo-rot", opcoesModelo(c.modelo_claude), c.modelo_claude)}
        <p class="dica salvo" role="status">${esc(salvo)}</p></div>
    </section>
    <section class="ajuste">
      <p>Configuração inicial<span class="dica">Claude Code, skill, wiki, Python e LibreOffice.</span></p>
      <div><p>${i.configurado ? "Tudo pronto neste computador." : i.configurado === false ? "Falta terminar a configuração." : "Ainda não conferida."}</p>
        <div class="botoes"><button type="button" class="btn sec" data-acao="assistente"${gravando || instalando ? " disabled" : ""}>Refazer a configuração inicial</button></div>
        ${gravando ? `<p class="dica">Pare a gravação antes.</p>` : instalando ? `<p class="dica">Aguarde a instalação terminar.</p>` : ""}</div>
    </section>
    <section class="ajuste">
      <p>Skill do POP<span class="dica">Vale a partir da próxima geração.</span></p>
      <div><p>${sk.personalizada ? `Personalizada${quando ? ` · editada ${esc(quando)}` : ""}` : "Padrão"}</p>
        ${sk.personalizada && sk.desatualizada ? `<p class="aviso">${icone("circle-alert")}<span>A skill padrão mudou numa atualização. Restaure e refaça suas alterações.</span></p>` : ""}
        <div class="botoes"><button type="button" class="btn sec" data-acao="editar-skill">Editar skill</button>${sk.personalizada ? `<button type="button" class="btn sec" data-acao="restaurar-skill">Restaurar padrão</button>` : ""}</div></div>
    </section>
    <section class="ajuste">
      <p>Atalhos<span class="dica">Valem em qualquer programa enquanto você grava.</span></p>
      <div>${htmlAtalhos(atalhosSalvos(c), atalhos ?? atalhosSalvos(c), capturando, avisoAtalho, gravando)}</div>
    </section>
    <div class="botoes"><button type="button" class="btn sec" data-acao="voltar">Voltar</button></div>
  </div>`;
}
