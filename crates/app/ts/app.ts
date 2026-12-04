// UI do Pops: TS puro, sem framework; o Tauri vem em window.__TAURI__.
// Ponte até a interface nova (Tasks 11 e 12): só liga os comandos do fluxo do POP.
import type { Status, Resumo, Detalhe, Inicio, Config, ApiError, Perguntas, Evento, NovaGravacao } from "./tipos.js";
import { icone, type NomeIcone } from "./icones.js";
import { esc } from "./texto.js";
import { ligarEscolhas, sincronizarEscolhas } from "./escolha.js";

const invoke = __TAURI__.core.invoke;

const STATUS: Record<Status, string> = {
  recording: "gravando", interrupted: "interrompida", stopped: "parada", processing: "processando…",
  ready: "pronta", generating: "a IA está trabalhando…", awaiting: "esperando respostas", draft: "rascunho na wiki",
  edit_ready: "alterações prontas", published: "publicado", error: "erro",
};
const st = {
  inicio: null as Inicio | null,
  sessoes: [] as Resumo[],
  sel: null as string | null,
  det: null as Detalhe | null,
  tela: "sessao" as "sessao" | "config",
  progresso: {} as Record<string, string>,
  config: null as Config | null,
  aviso: "",
  login: false,
  /** "Tentar de novo": a última ação disparada para cada sessão (A9). */
  ultima: {} as Record<string, () => Promise<void>>,
  menu: null as string | null,
  menuNovo: false,
};

const $ = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector(sel) as T;

/** Troca cada `<span data-icone="x">` estático do index.html pelo SVG. */
function iconesEstaticos(): void {
  document.querySelectorAll<HTMLElement>("[data-icone]").forEach((e) => {
    e.outerHTML = icone(e.dataset.icone as NomeIcone);
  });
}
iconesEstaticos();

const ICONE_STATUS: Record<Status, NomeIcone> = {
  recording: "circle-dot", interrupted: "file-video", stopped: "file-video", processing: "loader",
  ready: "file-video", generating: "loader", awaiting: "message-circle-question", draft: "file-pen-line",
  edit_ready: "file-pen-line", published: "book-check", error: "circle-alert",
};

function agoraLocal(): string {
  const d = new Date();
  const off = -d.getTimezoneOffset();
  const p = (n: number) => String(Math.trunc(Math.abs(n))).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}` +
    `${off >= 0 ? "+" : "-"}${p(off / 60)}:${p(off % 60)}`;
}

// ---------- carga ----------

async function carregar(): Promise<void> {
  st.inicio = await invoke<Inicio>("inicio");
  st.sessoes = await invoke<Resumo[]>("sessoes");
  st.det = st.sel ? await invoke<Detalhe>("detalhe", { id: st.sel }).catch(() => null) : null;
  if (st.sel && !st.det) st.sel = null; // a sessão selecionada foi excluída
  render();
}

async function abrirConfig(): Promise<void> {
  st.tela = "config";
  st.config = await invoke<Config>("config");
}

async function abrirDuvidas(id: string): Promise<void> {
  const p = await invoke<Perguntas | null>("perguntas", { id });
  if (!p) return;
  $("#lista-duvidas").innerHTML = p.perguntas.map((q) => `<fieldset data-q="${esc(q.id)}"><legend>${esc(q.pergunta)}</legend>
    ${q.opcoes.map((o) => `<label class="radio"><input type="${q.multipla ? "checkbox" : "radio"}" name="${esc(q.id)}" value="${esc(o)}"> ${esc(o)}</label>`).join("")}
    <label>Outro <input name="${esc(q.id)}__outro" placeholder="escreva outra resposta"></label></fieldset>`).join("");
  const dlg = $<HTMLDialogElement>("#duvidas");
  dlg.dataset.id = id;
  if (!dlg.open) dlg.showModal();
}

function lerRespostas(f: HTMLFormElement): { respostas: { id: string; escolhas: string[]; outro: string | null }[] } {
  const v = new FormData(f);
  return {
    respostas: [...f.querySelectorAll<HTMLElement>("fieldset[data-q]")].map((fs) => {
      const q = fs.dataset.q!;
      const outro = String(v.get(`${q}__outro`) ?? "").trim();
      return { id: q, escolhas: v.getAll(q).map(String), outro: outro || null };
    }),
  };
}

async function selecionar(id: string): Promise<void> {
  st.sel = id;
  st.tela = "sessao";
  st.det = await invoke<Detalhe>("detalhe", { id });
  render();
  if (st.det?.status === "awaiting") abrirDuvidas(id);
}

// ---------- ações ----------

async function tentar(f: () => Promise<unknown>): Promise<void> {
  try {
    await f();
  } catch (e) {
    const err = e as ApiError;
    st.login = err.kind === "login";
    st.aviso = err.mensagem ?? String(e);
  }
  await carregar();
}

/** Roda uma ação da sessão e guarda para o "Tentar de novo". */
async function executar(id: string, acao: () => Promise<unknown>): Promise<void> {
  st.ultima[id] = () => executar(id, acao);
  st.aviso = "";
  st.login = false;
  await tentar(acao);
}

/** Desabilita os botões do form enquanto a chamada está em andamento (evita envio duplo). */
async function travar(f: HTMLFormElement, fn: () => Promise<void>): Promise<void> {
  const bs = [...f.querySelectorAll("button")];
  bs.forEach((b) => (b.disabled = true));
  try {
    await fn();
  } finally {
    bs.forEach((b) => (b.disabled = false));
  }
}

/** Esvazia o form (no DOM atual) para o trocar() não restaurar o texto enviado. */
function limparForm(nome: string): void {
  document.querySelector<HTMLFormElement>(`form[data-form="${nome}"]`)?.reset();
}

function perguntar(texto: string): Promise<boolean> {
  const dlg = $<HTMLDialogElement>("#pergunta");
  dlg.querySelector("p")!.textContent = texto;
  dlg.showModal();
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

function abrirTitulo(): void {
  if (st.inicio?.gravacao !== "parado") return;
  $<HTMLDialogElement>("#titulo").showModal();
}

// ---------- render ----------

function render(): void {
  renderTopo();
  renderLista();
  renderPainel();
}

function renderTopo(): void {
  const i = st.inicio;
  if (!i) return;
  $("#acoes-gravacao").innerHTML = i.gravacao === "parado"
    ? `<button data-acao="nova" class="primario">● Gravar</button>`
    : `<button data-acao="pausar">${icone("pause")} ${i.gravacao === "pausado" ? "Retomar" : "Pausar"}</button>` +
      `<button data-acao="parar" class="primario">${icone("square")} Parar</button>`;
  const faixa: string[] = [];
  if (i.claude_erro) faixa.push(`<span>Claude Code não instalado: ${esc(i.claude_erro)}</span>`);
  if (st.login) faixa.push(`<span>O Claude Code não está logado.</span><button data-acao="login">Fazer login</button>`);
  if (st.aviso) faixa.push(`<span>${esc(st.aviso)}</span><button data-acao="fechar-aviso" class="icone" title="Fechar">${icone("x")}</button>`);
  $("#faixa").innerHTML = faixa.map((f) => `<p>${icone("circle-alert")}${f}</p>`).join("");
}

function renderLista(): void {
  $("#lista").innerHTML = st.sessoes.length === 0
    ? `<li class="vazio">Nenhuma gravação ainda. Clique em ● Gravar.</li>`
    : st.sessoes.map((s) =>
      `<li data-id="${esc(s.id)}" class="${s.id === st.sel ? "sel" : ""}">
        <span class="tile s-${s.status}">${icone(ICONE_STATUS[s.status])}</span>
        <span class="meta-item"><strong>${esc(s.codigo ? `${s.codigo} · ${s.title}` : s.title)}</strong><span class="t-${s.status}">${STATUS[s.status]}</span></span>
        <button class="icone pontos ${st.menu === s.id ? "on" : ""}" data-acao="menu" data-id="${esc(s.id)}" title="Ações">${icone("more-horizontal")}</button>
        ${st.menu === s.id ? htmlMenu(s) : ""}
      </li>`).join("");
  st.menuNovo = false;
}

const OCUPADA: Status[] = ["recording", "processing", "generating"];

function htmlMenu(s: Resumo): string {
  const ocupada = OCUPADA.includes(s.status) || st.inicio?.gerando === s.id;
  const dis = ocupada ? `disabled title="aguarde terminar"` : "";
  const id = esc(s.id);
  return `<div class="popover menu aberto ${st.menuNovo ? "novo" : ""}" data-menu>
    <button class="mi" data-acao="refazer" data-id="${id}" ${dis}>${icone("refresh-cw")} Refazer do zero</button>
    <div class="sep"></div>
    <button class="mi perigo" data-acao="excluir" data-id="${id}" ${dis}>Excluir</button>
  </div>`;
}

/** Troca o HTML do painel preservando o que o operador digitou, se for a mesma tela/sessão. */
function trocar(p: HTMLElement, html: string): void {
  const chave = `${st.tela}:${st.sel}`;
  const campos = (raiz: HTMLElement) =>
    [...raiz.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>("[name]")];
  const chaveCampo = (e: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement) =>
    `${e.closest("form")?.dataset.form}:${e.name}` + (e.type === "radio" ? `:${e.value}` : "");
  const marcavel = (e: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement) =>
    e.type === "radio" || e.type === "checkbox";
  const antes = new Map<string, string | boolean>();
  if (p.dataset.chave === chave) {
    for (const e of campos(p)) {
      antes.set(chaveCampo(e), marcavel(e) ? (e as HTMLInputElement).checked : e.value);
    }
  }
  p.innerHTML = html;
  p.dataset.chave = chave;
  for (const e of campos(p)) {
    const v = antes.get(chaveCampo(e));
    if (v === undefined) continue;
    if (marcavel(e)) (e as HTMLInputElement).checked = v as boolean;
    else e.value = v as string;
  }
}

function renderPainel(): void {
  const p = $("#painel");
  if (st.tela === "config") {
    trocar(p, `<div class="cartao config">${htmlConfig()}</div>`);
    sincronizarEscolhas(p);
    return;
  }
  const d = st.det;
  if (!d) return trocar(p, `<p class="vazio">Selecione uma gravação ou clique em ● Gravar.</p>`);
  const dur = d.duration_ms ? ` · ${Math.max(1, Math.round(d.duration_ms / 60000))} min` : "";
  const link = d.url ? `<button data-acao="link" data-url="${esc(d.url)}">${icone("external-link")} Abrir na wiki</button>` : "";
  const titulo = d.codigo ? `${d.codigo} · ${d.title}` : d.title;
  trocar(p, `<div class="cartao">
    <div class="cabecalho">
      <div class="titulo"><span class="tile grande s-${d.status}">${icone(ICONE_STATUS[d.status])}</span>
        <div><h2>${esc(titulo)}</h2><p class="meta">${STATUS[d.status]}${dur}</p></div></div>
      ${link}
    </div>
    <div class="linha-acoes">${htmlAcoes(d)}</div>
  </div>`);
}

function htmlAcoes(d: Detalhe): string {
  const prog = `<p id="progresso" class="progresso">${esc(st.progresso[d.id] ?? "")}</p>`;
  const semClaude = !!st.inicio?.claude_erro;
  const outra = !!st.inicio?.gerando && st.inicio.gerando !== d.id;
  const travado = semClaude || outra ? "disabled" : "";
  const tituloOutra = st.sessoes.find((x) => x.id === st.inicio?.gerando)?.title ?? "outra gravação";
  const dica = outra ? `<p class="dica">Aguarde a IA terminar ${esc(tituloOutra)}.</p>`
    : semClaude ? `<p class="dica">Instale o Claude Code para gerar o POP.</p>` : "";
  const gerar = `<button data-acao="gerar" class="primario" ${travado}>Gerar POP</button>`;
  switch (d.status) {
    case "recording": return `<p>Gravando… use Pausar ou Parar na barra lateral ou na bandeja. Ctrl+Alt+P pausa ou retoma, Ctrl+Alt+M marca um passo.</p>`;
    case "processing": return prog;
    case "awaiting": return `<p>A IA tem perguntas antes de escrever o POP.</p><button data-acao="responder" class="primario">Responder…</button>`;
    case "generating": return prog + `<button data-acao="cancelar">Cancelar</button>`;
    case "interrupted":
    case "stopped": return `<p>Gravação ainda não processada.</p><button data-acao="processar" class="primario">Processar</button>`;
    case "ready": return gerar + dica;
    case "draft": return `<button data-acao="publicar" class="primario" ${travado}>${icone("check")} Aprovar e publicar</button>` + formAjuste(travado) + dica;
    case "edit_ready": return `<button data-acao="publicar" class="primario" ${travado}>${icone("check")} Aplicar na wiki</button>` + formAjuste(travado) + dica;
    case "published": return dica;
    case "error": {
      const repetir = st.ultima[d.id] ? `<button data-acao="repetir" class="primario">Tentar de novo</button> ` : "";
      const fundo = d.pop ? formAjuste(travado)
        : d.candidatos !== null ? gerar
        : `<button data-acao="processar" class="primario">Processar</button>`;
      return `<pre class="erro">${esc(d.error ?? "")}</pre>${repetir}<button data-acao="pasta">Abrir pasta</button>${fundo}${dica}`;
    }
  }
}

function formAjuste(travado: string): string {
  return `<form data-form="ajuste" class="melhoria">
    <input name="texto" required placeholder="O que precisa mudar no POP?">
    <button ${travado} class="icone" title="Pedir ajuste">${icone("send-horizontal")}</button></form>`;
}

function htmlConfig(): string {
  const c = st.config;
  const i = st.inicio;
  if (!c || !i) return "";
  const voltar = `<button type="button" data-acao="voltar">Voltar</button>`;
  /** Uma linha da lista: nome e dica à esquerda, controle à direita. */
  const ajuste = (nome: string, dica: string, controle: string) =>
    `<div class="ajuste"><div class="nome">${nome}<p class="dica">${dica}</p></div><div class="ctl">${controle}</div></div>`;
  const sk = i.skill;
  const quando = sk.editada_em
    ? new Date(sk.editada_em).toLocaleString("pt-BR", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" }).replace(",", "")
    : "";
  const skill = `<span class="valor">${sk.personalizada ? `Personalizada${quando ? ` · editada ${esc(quando)}` : ""}` : "Padrão"}</span>
    ${sk.personalizada && sk.desatualizada ? `<p class="aviso">${icone("circle-alert")} A skill padrão mudou numa atualização. Restaure e refaça suas alterações.</p>` : ""}
    <div class="botoes"><button type="button" data-acao="editar-skill">Editar skill</button>${sk.personalizada ? `<button type="button" data-acao="restaurar-skill">Restaurar padrão</button>` : ""}</div>`;
  return `<div class="cabecalho"><h2>Configurações</h2>${voltar}</div>
  <form data-form="config">
    ${ajuste("Modelo do Claude", "Vazio usa o padrão da sua conta.", `<input name="modelo_claude" value="${esc(c.modelo_claude)}">`)}
    <p class="rotulo">Skill do POP</p>
    ${ajuste("Em uso", "Vale a partir da próxima geração.", skill)}
    <div class="rodape">${voltar}<button class="primario">Salvar</button></div>
  </form>`;
}

// ---------- eventos do DOM ----------

ligarEscolhas();

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && st.menu && !document.querySelector("dialog[open]")) {
    st.menu = null; renderLista();
  }
});

document.addEventListener("click", async (ev) => {
  const alvo = ev.target as HTMLElement;
  if (st.menu && !alvo.closest("[data-menu]") && !alvo.closest('[data-acao="menu"]')) {
    st.menu = null; renderLista();
  }
  const li = alvo.closest<HTMLElement>("li[data-id]");
  if (li && !alvo.closest("[data-acao]") && !alvo.closest("[data-menu]")) return selecionar(li.dataset.id!);
  const b = alvo.closest<HTMLElement>("[data-acao]");
  if (!b) return;
  ev.preventDefault();
  const id = st.det?.id ?? "";
  const alvoId = b.dataset.id ?? id;
  switch (b.dataset.acao) {
    case "nova": return abrirTitulo();
    case "cancelar-titulo": $<HTMLDialogElement>("#titulo").close(); return;
    case "pausar": return tentar(() => invoke("pausar"));
    case "parar": return tentar(() => invoke("parar"));
    case "cancelar": return tentar(() => invoke("cancelar"));
    case "processar": return executar(id, () => invoke("processar", { id }));
    case "gerar": return executar(id, () => invoke("gerar", { id }));
    case "menu":
      st.menu = st.menu === alvoId ? null : alvoId; st.menuNovo = st.menu !== null;
      return renderLista();
    case "refazer": {
      st.menu = null;
      if (!(await perguntar("Isto descarta o texto do POP e a IA escreve de novo a partir da gravação. Continuar?"))) return renderLista();
      return executar(alvoId, () => invoke("refazer", { id: alvoId }));
    }
    case "excluir": {
      st.menu = null;
      if (!(await perguntar("A gravação será apagada deste computador. O rascunho na wiki continua lá, visível só para você."))) return renderLista();
      document.querySelector(`li[data-id="${CSS.escape(alvoId)}"]`)?.classList.add("saindo");
      await new Promise((r) => setTimeout(r, 150));
      return tentar(async () => {
        await invoke("excluir", { id: alvoId });
        if (st.sel === alvoId) { st.sel = null; st.det = null; }
      });
    }
    case "publicar": {
      const texto = st.det?.status === "edit_ready"
        ? "Aplicar as alterações no POP publicado? A versão anterior fica no histórico da wiki."
        : "Publicar o POP na wiki? Todos do departamento vão poder ver.";
      if (!(await perguntar(texto))) return;
      (b as HTMLButtonElement).disabled = true;
      try { await executar(id, () => invoke("publicar", { id })); }
      finally { (b as HTMLButtonElement).disabled = false; }
      return;
    }
    case "responder": return abrirDuvidas(id);
    case "pular": {
      const sid = $<HTMLDialogElement>("#duvidas").dataset.id!;
      $<HTMLDialogElement>("#duvidas").close();
      return executar(sid, () => invoke("pular", { id: sid }));
    }
    case "cancelar-perguntas": {
      const sid = $<HTMLDialogElement>("#duvidas").dataset.id!;
      $<HTMLDialogElement>("#duvidas").close();
      return tentar(() => invoke("cancelar_perguntas", { id: sid }));
    }
    case "repetir": return st.ultima[id]?.();
    case "link": return tentar(() => invoke("abrir_link", { url: b.dataset.url }));
    case "pasta": return tentar(() => invoke("abrir_pasta", { id }));
    case "login": return tentar(() => invoke("fazer_login"));
    case "editar-skill": return tentar(() => invoke("editar_skill"));
    case "restaurar-skill":
      if (!(await perguntar("Descartar a skill personalizada e voltar à padrão?"))) return;
      return tentar(() => invoke("restaurar_skill"));
    case "config": await abrirConfig(); return render();
    case "voltar": st.tela = "sessao"; return render();
    case "fechar-aviso": st.aviso = ""; return render();
  }
});

document.addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const f = ev.target as HTMLFormElement;
  const v = new FormData(f);
  const s = (k: string) => String(v.get(k) ?? "");
  const id = st.det?.id ?? "";
  switch (f.dataset.form) {
    case "titulo": {
      $<HTMLDialogElement>("#titulo").close();
      const nova: NovaGravacao = { titulo: s("titulo"), tipo: "criar", alvo: null, escopo: "inteiro", o_que_mudou: null };
      f.reset();
      return tentar(async () => {
        st.sel = await invoke<string>("gravar", { nova, quando: agoraLocal() });
        st.tela = "sessao";
        await __TAURI__.window.getCurrentWindow().hide();
      });
    }
    case "duvidas": {
      const dlg = $<HTMLDialogElement>("#duvidas");
      const sid = dlg.dataset.id!;
      const respostas = lerRespostas(f);
      if (respostas.respostas.some((r) => r.escolhas.length === 0 && !r.outro)) {
        st.aviso = "Responda todas as perguntas ou clique em Pular.";
        return render();
      }
      dlg.close();
      return executar(sid, () => invoke("responder", { id: sid, respostas }));
    }
    case "ajuste": {
      const texto = s("texto");
      await travar(f, () => executar(id, () => invoke("ajustar", { id, texto })));
      if (!st.aviso && st.det?.id === id) limparForm("ajuste");
      return;
    }
    case "config": {
      const c = { ...st.config!, modelo_claude: s("modelo_claude").trim() };
      return tentar(async () => {
        await invoke("salvar_config", { cfg: c });
        st.config = c;
        st.aviso = "Configurações salvas.";
      });
    }
  }
});

// ---------- eventos do Rust (canal "app", A8) ----------

__TAURI__.event.listen<Evento>("app", async ({ payload: ev }) => {
  switch (ev.evento) {
    case "progresso": {
      st.progresso[ev.id] = ev.texto;
      const p = document.getElementById("progresso");
      if (ev.id === st.sel && p) p.textContent = ev.texto;
      return;
    }
    case "fim":
      delete st.progresso[ev.id];
      if (ev.erro) st.aviso = ev.erro;
      return carregar();
    case "perguntas":
      await carregar();
      return abrirDuvidas(ev.id);
    case "sessao":
    case "gravacao":
      return carregar();
    case "pedir_titulo":
      await carregar();
      return abrirTitulo();
    case "confirmar_sair":
      if (await perguntar("Há uma gravação ou a IA está trabalhando. Sair mesmo assim? A gravação é encerrada sem processar.")) {
        await invoke("sair");
      }
      return;
  }
});

carregar().catch((e: ApiError) => { st.aviso = e.mensagem ?? String(e); render(); });
