// UI do Pops: TS puro, sem framework; o Tauri vem em window.__TAURI__.
import type { Resumo, Detalhe, Inicio, Config, ApiError, Perguntas, Evento, NovaGravacao, PopTipo, Candidato } from "./tipos.js";
import { icone, type NomeIcone } from "./icones.js";
import { esc } from "./texto.js";
import { ligarEscolhas } from "./escolha.js";
import { htmlLista } from "./lista.js";
import { htmlPainel, htmlPrimeiroUso, htmlFalhaCarga } from "./painel.js";
import { htmlRegistro, abrirPrint, ligarPrint } from "./registro.js";

const invoke = __TAURI__.core.invoke;

const st = {
  inicio: null as Inicio | null,
  sessoes: [] as Resumo[],
  sel: null as string | null,
  det: null as Detalhe | null,
  texto: null as string | null,
  registro: [] as Candidato[],
  tela: "sessao" as "sessao" | "config",
  progresso: {} as Record<string, string>,
  config: null as Config | null,
  aviso: "",
  login: false,
  /** A lista não carregou: o painel mostra o erro com "Tentar de novo". */
  falha: "",
  /** "Tentar de novo": a última ação disparada para cada sessão. */
  ultima: {} as Record<string, () => void>,
  menu: false,
};

const $ = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector(sel) as T;
const mensagem = (e: unknown) => (e as ApiError)?.mensagem ?? String(e);

/** Troca cada `<span data-icone="x">` estático do index.html pelo SVG. */
document.querySelectorAll<HTMLElement>("[data-icone]").forEach((e) => {
  e.outerHTML = icone(e.dataset.icone as NomeIcone);
});

function agoraLocal(): string {
  const d = new Date();
  const off = -d.getTimezoneOffset();
  const p = (n: number) => String(Math.trunc(Math.abs(n))).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}` +
    `${off >= 0 ? "+" : "-"}${p(off / 60)}:${p(off % 60)}`;
}

// ---------- carga ----------

/** Só a carga mais recente desenha: os eventos chegam em rajada e as respostas podem vir fora de ordem. */
let cargaAtual = 0;

async function carregar(): Promise<void> {
  const n = ++cargaAtual;
  try {
    const [inicio, sessoes] = await Promise.all([invoke<Inicio>("inicio"), invoke<Resumo[]>("sessoes")]);
    // a sessão selecionada foi excluída: volta para a mais recente
    const sel = st.sel && sessoes.some((s) => s.id === st.sel) ? st.sel : sessoes[0]?.id ?? null;
    const [det, texto, registro] = sel
      ? await Promise.all([
        // excluída no meio de uma rajada de eventos: a próxima carga acerta
        invoke<Detalhe>("detalhe", { id: sel }).catch(() => null),
        invoke<string | null>("texto_pop", { id: sel }).catch(() => null),
        invoke<Candidato[]>("registro", { id: sel }).catch(() => []),
      ])
      : [null, null, []];
    if (n !== cargaAtual) return;
    if (sel !== st.sel) st.menu = false;
    Object.assign(st, { inicio, sessoes, sel, det, texto, registro, falha: "" });
  } catch (e) {
    if (n !== cargaAtual) return;
    st.falha = mensagem(e);
  }
  render();
}

function selecionar(id: string): Promise<void> {
  st.sel = id;
  st.tela = "sessao";
  st.menu = false;
  return carregar();
}

async function abrirDuvidas(id: string): Promise<void> {
  const p = await invoke<Perguntas | null>("perguntas", { id });
  if (!p) return;
  $("#lista-duvidas").innerHTML = p.perguntas.map((q) => `<fieldset data-q="${esc(q.id)}"><legend>${esc(q.pergunta)}</legend>
    ${q.opcoes.map((o) => `<label class="opcao"><input type="${q.multipla ? "checkbox" : "radio"}" name="${esc(q.id)}" value="${esc(o)}"> ${esc(o)}</label>`).join("")}
    <label class="outro">Outra resposta <input name="${esc(q.id)}__outro"></label></fieldset>`).join("");
  $("#duvidas-aviso").textContent = "";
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

// ---------- ações ----------

/** Ação curta: espera o resultado e recarrega. */
async function tentar(f: () => Promise<unknown>): Promise<void> {
  try {
    await f();
  } catch (e) {
    st.login = (e as ApiError).kind === "login";
    st.aviso = st.login ? "" : mensagem(e);
  }
  await carregar();
}

/**
 * Ação longa (processar, IA, publicar): não espera. Pode levar minutos; a tela acompanha pelos
 * eventos `sessao`, `progresso` e `fim`. Guarda a ação para o "Tentar de novo".
 */
function disparar(id: string, cmd: string, args: Record<string, unknown> = { id }): void {
  st.ultima[id] = () => disparar(id, cmd, args);
  st.aviso = "";
  st.login = false;
  invoke(cmd, args).catch(async (e) => {
    await carregar();
    st.login = (e as ApiError).kind === "login";
    // falha que virou erro da sessão aberta já aparece no painel
    const noPainel = st.det?.id === id && st.det.status === "error";
    if (!st.login && !noPainel) st.aviso = mensagem(e);
    render();
  });
}

function repetir(d: Detalhe): void {
  const ultima = st.ultima[d.id];
  if (ultima) return ultima();
  disparar(d.id, d.candidatos === null ? "processar" : "gerar");
}

function perguntar(texto: string): Promise<boolean> {
  const dlg = $<HTMLDialogElement>("#pergunta");
  $("#pergunta-texto").textContent = texto;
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

function abrirNova(tipo: PopTipo): void {
  if (st.inicio?.gravacao !== "parado") return;
  const dlg = $<HTMLDialogElement>("#nova");
  dlg.dataset.tipo = tipo;
  const editar = dlg.querySelector<HTMLElement>('[data-so="editar"]')!;
  editar.hidden = tipo !== "editar";
  editar.querySelector("input")!.required = tipo === "editar";
  dlg.showModal();
}

// ---------- render ----------

const desenhado = new WeakMap<HTMLElement, string>();

/** Troca o HTML só se mudou, devolvendo o foco ao mesmo controle (os eventos redesenham toda hora). */
function trocar(el: HTMLElement, html: string): void {
  if (desenhado.get(el) === html) return;
  const foco = document.activeElement as HTMLElement | null;
  const chave = foco && el.contains(foco)
    ? ["data-sessao", "data-acao", "data-print"].map((a) => foco.hasAttribute(a) ? `[${a}="${CSS.escape(foco.getAttribute(a)!)}"]` : "").find(Boolean)
    : undefined;
  el.innerHTML = html;
  desenhado.set(el, html);
  if (chave) el.querySelector<HTMLElement>(chave)?.focus();
}

function render(): void {
  renderTrilho();
  renderFaixa();
  renderPainel();
  trocar($("#registro"), htmlRegistro(st.tela === "sessao" ? st.det : null, st.tela === "sessao" ? st.registro : []));
}

function renderTrilho(): void {
  const i = st.inicio;
  const gravando = i && i.gravacao !== "parado";
  const titulo = st.sessoes.find((s) => s.id === i?.gravando)?.title ?? "";
  trocar($("#acoes-gravacao"), !gravando
    ? `<button type="button" class="btn gravar" data-acao="nova">Gravar novo POP</button>
       <button type="button" class="btn atualizar" data-acao="atualizar">Atualizar um POP publicado</button>`
    : `<p class="ao-vivo${i.gravacao === "pausado" ? " pausado" : ""}"><span>${i.gravacao === "pausado" ? "Pausado" : "Gravando"}</span>${esc(titulo)}</p>
       <div class="controles">
         <button type="button" class="btn atualizar" data-acao="pausar">${icone(i.gravacao === "pausado" ? "play" : "pause")}${i.gravacao === "pausado" ? "Retomar" : "Pausar"}</button>
         <button type="button" class="btn gravar" data-acao="parar">${icone("square")}Parar</button>
       </div>`);
  trocar($("#lista"), htmlLista(st.sessoes, st.tela === "sessao" ? st.sel : null));
}

function renderFaixa(): void {
  const avisos: string[] = [];
  if (st.inicio?.claude_erro) avisos.push(`<span>O Claude Code não está instalado neste computador. Sem ele a IA não escreve o POP.</span>`);
  if (st.login) avisos.push(`<span>O Claude Code não está logado.</span><button type="button" class="btn sec" data-acao="login">Fazer login</button>`);
  if (st.aviso) avisos.push(`<span>${esc(st.aviso)}</span><button type="button" class="btn sec icone" data-acao="fechar-aviso" aria-label="Fechar aviso">${icone("x")}</button>`);
  trocar($("#faixa"), avisos.map((a) => `<p class="aviso">${icone("circle-alert")}${a}</p>`).join(""));
}

function renderPainel(): void {
  const p = $("#painel");
  if (st.tela === "config") return trocar(p, htmlConfig());
  if (st.falha) return trocar(p, htmlFalhaCarga(st.falha));
  if (!st.inicio) return;
  const d = st.det;
  if (!d) return trocar(p, st.sessoes.length ? "" : htmlPrimeiroUso());
  trocar(p, htmlPainel({
    det: d, texto: st.texto, progresso: st.progresso[d.id] ?? "", inicio: st.inicio, sessoes: st.sessoes,
    podeRepetir: !!st.ultima[d.id] || !d.pop, menuAberto: st.menu,
  }));
}

/** Configurações provisórias (a Task 12 refaz esta tela). */
function htmlConfig(): string {
  const c = st.config;
  const i = st.inicio;
  if (!c || !i) return "";
  const sk = i.skill;
  const quando = sk.editada_em
    ? new Date(sk.editada_em).toLocaleString("pt-BR", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" }).replace(",", "")
    : "";
  return `<h1>Configurações</h1>
  <form data-form="config" class="config">
    <div class="ajuste"><label for="cfg-modelo">Modelo do Claude<span class="dica">Vazio usa o padrão da sua conta.</span></label>
      <input id="cfg-modelo" name="modelo_claude" value="${esc(c.modelo_claude)}"></div>
    <div class="ajuste"><p>Skill do POP<span class="dica">Vale a partir da próxima geração.</span></p>
      <div><p>${sk.personalizada ? `Personalizada${quando ? ` · editada ${esc(quando)}` : ""}` : "Padrão"}</p>
      ${sk.personalizada && sk.desatualizada ? `<p class="aviso">${icone("circle-alert")}<span>A skill padrão mudou numa atualização. Restaure e refaça suas alterações.</span></p>` : ""}
      <div class="botoes"><button type="button" class="btn sec" data-acao="editar-skill">Editar skill</button>${sk.personalizada ? `<button type="button" class="btn sec" data-acao="restaurar-skill">Restaurar padrão</button>` : ""}</div></div></div>
    <div class="botoes"><button type="button" class="btn sec" data-acao="voltar">Voltar</button><button class="btn pri">Salvar</button></div>
  </form>`;
}

// ---------- eventos do DOM ----------

ligarEscolhas();
ligarPrint();

function fecharMenu(): void {
  if (!st.menu) return;
  st.menu = false;
  renderPainel();
}

// links do POP não têm href; o clique do meio também não abre nada no WebView
document.addEventListener("auxclick", (e) => {
  if ((e.target as HTMLElement).closest("a")) e.preventDefault();
});

document.addEventListener("keydown", (e) => {
  const link = (e.target as HTMLElement).closest?.<HTMLElement>("a[data-link]");
  if (link && (e.key === "Enter" || e.key === " ")) {
    e.preventDefault();
    link.click();
    return;
  }
  if (e.key === "Escape" && st.menu && !document.querySelector("dialog[open]")) {
    fecharMenu();
    $('[data-acao="menu"]')?.focus();
  }
});

document.addEventListener("click", async (ev) => {
  const alvo = ev.target as HTMLElement;
  if (st.menu && !alvo.closest(".mais")) fecharMenu();

  const link = alvo.closest<HTMLAnchorElement>("a[data-link]");
  if (link) {
    ev.preventDefault();
    return tentar(() => invoke("abrir_link", { url: link.dataset.link }));
  }
  const sessao = alvo.closest<HTMLElement>("[data-sessao]");
  if (sessao) return selecionar(sessao.dataset.sessao!);
  const linha = alvo.closest<HTMLElement>("[data-print]");
  if (linha && st.det) return abrirPrint(st.det.id, st.registro[Number(linha.dataset.print)]);

  const b = alvo.closest<HTMLElement>("[data-acao]");
  if (!b || (b as HTMLButtonElement).disabled) return;
  const d = st.det;
  const id = d?.id ?? "";
  switch (b.dataset.acao) {
    case "nova": return abrirNova("criar");
    case "atualizar": return abrirNova("editar");
    case "fechar-dialogo": b.closest("dialog")?.close(); return;
    case "pausar": return tentar(() => invoke("pausar"));
    // parar só volta quando a IA termina: a tela segue pelos eventos
    case "parar":
      (b as HTMLButtonElement).disabled = true; // o evento gravacao redesenha o trilho
      invoke("parar").catch((e) => {
        st.aviso = mensagem(e);
        desenhado.delete($("#acoes-gravacao")); // mesmo HTML de antes: redesenha para reabilitar o botão
        carregar();
      });
      return;
    case "cancelar": return tentar(() => invoke("cancelar"));
    case "processar": return disparar(id, "processar");
    case "gerar": return disparar(id, "gerar");
    case "repetir": return d && repetir(d);
    case "recarregar": return carregar();
    case "responder": return abrirDuvidas(id);
    case "ajuste": {
      $<HTMLFormElement>('form[data-form="ajuste"]').reset();
      $<HTMLDialogElement>("#ajuste").showModal();
      return;
    }
    case "publicar": {
      const texto = d?.status === "edit_ready" || d?.pop?.fase === "edicao-pronta"
        ? "Aplicar as alterações no POP publicado? A versão anterior fica no histórico da wiki."
        : "Publicar o POP na wiki? Todos do departamento vão poder ver.";
      if (await perguntar(texto)) disparar(id, "publicar");
      return;
    }
    case "menu":
      st.menu = !st.menu;
      renderPainel();
      if (st.menu) $<HTMLElement>('.menu [role="menuitem"]:not(:disabled)')?.focus();
      return;
    case "refazer":
      fecharMenu();
      if (await perguntar("Isto descarta o texto do POP e a IA escreve de novo a partir da gravação. Continuar?")) disparar(id, "refazer");
      return;
    case "excluir":
      fecharMenu();
      if (!(await perguntar("A gravação será apagada deste computador. O rascunho na wiki continua lá, visível só para você."))) return;
      return tentar(async () => {
        await invoke("excluir", { id });
        if (st.sel === id) st.sel = null;
      });
    case "pular": {
      const sid = $<HTMLDialogElement>("#duvidas").dataset.id!;
      $<HTMLDialogElement>("#duvidas").close();
      return disparar(sid, "pular");
    }
    case "cancelar-perguntas": {
      const sid = $<HTMLDialogElement>("#duvidas").dataset.id!;
      $<HTMLDialogElement>("#duvidas").close();
      return tentar(() => invoke("cancelar_perguntas", { id: sid }));
    }
    case "link": return tentar(() => invoke("abrir_link", { url: b.dataset.url }));
    case "login": return tentar(() => invoke("fazer_login"));
    case "editar-skill": return tentar(() => invoke("editar_skill"));
    case "restaurar-skill":
      if (!(await perguntar("Descartar a skill personalizada e voltar à padrão?"))) return;
      return tentar(() => invoke("restaurar_skill"));
    case "config":
      st.config = await invoke<Config>("config").catch((e) => { st.aviso = mensagem(e); return null; });
      if (st.config) st.tela = "config";
      return render();
    case "voltar": st.tela = "sessao"; return render();
    case "fechar-aviso": st.aviso = ""; return render();
  }
});

document.addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const f = ev.target as HTMLFormElement;
  const v = new FormData(f);
  const s = (k: string) => String(v.get(k) ?? "").trim();
  const id = st.det?.id ?? "";
  switch (f.dataset.form) {
    case "nova": {
      const dlg = $<HTMLDialogElement>("#nova");
      const tipo = dlg.dataset.tipo as PopTipo;
      const nova: NovaGravacao = { titulo: s("titulo"), tipo, alvo: tipo === "editar" ? s("alvo") : null, escopo: "inteiro", o_que_mudou: null };
      dlg.close();
      f.reset();
      return tentar(async () => {
        st.sel = await invoke<string>("gravar", { nova, quando: agoraLocal() });
        st.tela = "sessao";
        await __TAURI__.window.getCurrentWindow().hide();
      });
    }
    case "ajuste": {
      $<HTMLDialogElement>("#ajuste").close();
      return disparar(id, "ajustar", { id, texto: s("texto") });
    }
    case "duvidas": {
      const dlg = $<HTMLDialogElement>("#duvidas");
      const sid = dlg.dataset.id!;
      const respostas = lerRespostas(f);
      if (respostas.respostas.some((r) => r.escolhas.length === 0 && !r.outro)) {
        $("#duvidas-aviso").textContent = "Responda todas as perguntas ou clique em Pular.";
        return;
      }
      dlg.close();
      return disparar(sid, "responder", { id: sid, respostas });
    }
    case "config": {
      const c = { ...st.config!, modelo_claude: s("modelo_claude") };
      return tentar(async () => {
        await invoke("salvar_config", { cfg: c });
        st.config = c;
        st.aviso = "Configurações salvas.";
      });
    }
  }
});

// ---------- eventos do Rust (canal "app") ----------

__TAURI__.event.listen<Evento>("app", async ({ payload: ev }) => {
  switch (ev.evento) {
    case "progresso": {
      st.progresso[ev.id] = ev.texto;
      const p = document.getElementById("progresso");
      if (ev.id === st.sel && p) {
        p.textContent = ev.texto;
        // o papel avança um furo a cada notícia da IA
        const fita = document.querySelector<HTMLElement>(".andamento .fita");
        fita?.classList.remove("avanca");
        void fita?.offsetWidth;
        fita?.classList.add("avanca");
      }
      return;
    }
    case "fim":
      delete st.progresso[ev.id];
      return carregar();
    case "perguntas":
      await carregar();
      return abrirDuvidas(ev.id);
    case "sessao":
    case "gravacao":
      return carregar();
    case "pedir_titulo":
      await carregar();
      return abrirNova("criar");
    case "confirmar_sair":
      if (await perguntar("Há uma gravação ou a IA está trabalhando. Sair mesmo assim? A gravação é encerrada sem processar.")) {
        await invoke("sair");
      }
      return;
  }
});

carregar();
