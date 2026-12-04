// Configuração inicial (assistente em tela inteira) e a tela de Configurações.
import type { AcaoPasso, Config, Inicio, Passo, PassoId } from "./tipos.js";
import { icone } from "./icones.js";
import { esc } from "./texto.js";
import { htmlEscolha, type OpcaoEscolha } from "./escolha.js";

export interface Assistente {
  /** Resultado da última conferência; `null` antes da primeira. */
  passos: Passo[] | null;
  conferindo: boolean;
  /** Clicou em "Entrar" neste passo: mostra o que fazer na janela que abriu. */
  entrou: PassoId | null;
  /** Falha do último clique (`id` do passo) ou da conferência (`id` nulo). */
  erro: { id: PassoId | null; mensagem: string } | null;
  /** Aberto pelas Configurações: tem "Voltar". */
  deConfig: boolean;
}

/** O passo cujo botão a pessoa clicou, enquanto o `executar_passo` roda. */
export interface Execucao { id: PassoId; acao: AcaoPasso; }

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
const RODANDO: Record<AcaoPasso, string> = { instalar: "Instalando…", conectar: "Conectando…", entrar: "Abrindo a janela…" };

const COMO_ENTRAR: Partial<Record<PassoId, string>> = {
  wiki: "Na janela que abriu, digite /mcp, escolha Wiki_Auster e autentique no navegador. Depois feche a janela e clique em Conferir de novo.",
  claude: "Na janela que abriu, faça login na sua conta. Depois feche a janela e clique em Conferir de novo.",
};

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
        acao = rodando
          ? `<span class="selo vivo">${RODANDO[rodando]}</span>`
          : `<button type="button" class="btn ${p.acao === "entrar" ? "sec" : "pri"}" data-acao="passo" data-passo="${id}"${travado}>${BOTAO[p.acao]}</button>`;
        if (p.acao === "instalar" && PEDE_ADMIN.includes(id)) {
          extra.push(`<p class="passo-nota">${icone("circle-alert")}<span>O Windows vai pedir confirmação de administrador; é só aceitar.</span></p>`);
        }
        if (p.acao === "entrar" && a.entrou === id && COMO_ENTRAR[id]) {
          extra.push(`<p class="passo-nota como">${COMO_ENTRAR[id]}</p>`);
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

export interface ContextoConfig {
  config: Config; inicio: Inicio; salvo: string;
  /** Um passo da configuração inicial ainda está instalando. */
  instalando: boolean;
}

export function htmlConfiguracoes({ config: c, inicio: i, salvo, instalando }: ContextoConfig): string {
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
      <dl class="atalhos">
        <div><dt><kbd>Ctrl+Alt+P</kbd></dt><dd>Pausa ou retoma a gravação</dd></div>
        <div><dt><kbd>Ctrl+Alt+M</kbd></dt><dd>Marca um passo importante</dd></div>
      </dl>
    </section>
    <div class="botoes"><button type="button" class="btn sec" data-acao="voltar">Voltar</button></div>
  </div>`;
}
