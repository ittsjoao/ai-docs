// Tipos compartilhados da UI e o global do Tauri.
export interface TauriGlobal {
  /** Com `Uint8Array` o corpo vai cru (sem JSON) e o resto segue nos `headers`. */
  core: { invoke<T>(cmd: string, args?: Record<string, unknown> | Uint8Array, opcoes?: { headers: Record<string, string> }): Promise<T> };
  event: { listen<T>(nome: string, cb: (e: { payload: T }) => void): Promise<() => void> };
  window: { getCurrentWindow(): { hide(): Promise<void> } };
}
declare global {
  const __TAURI__: TauriGlobal;
}

export type Status = "recording" | "interrupted" | "stopped" | "processing" | "ready" | "generating" | "awaiting" | "draft" | "edit_ready" | "published" | "error";
export type Gravacao = "gravando" | "pausado" | "parado";
export interface SkillStatus { personalizada: boolean; editada_em: number | null; desatualizada: boolean; }

export type PopTipo = "criar" | "editar";
export type Escopo = "inteiro" | "parte";
export type PopFase = "rascunho" | "publicado" | "edicao-pronta" | "aplicado" | "erro-ambiente" | "erro";
export interface PopResult { fase: PopFase; doc_id: string | null; url: string | null; codigo: string | null; titulo: string | null; departamento: string | null; pdf: string | null; mensagem: string | null; }
export interface NovaGravacao { titulo: string; tipo: PopTipo; alvo: string | null; alvo_id: string | null; escopo: Escopo; o_que_mudou: string | null; }
/** De onde o POP sai: uma gravação da tela ou o material que a pessoa enviou. */
export type Origem = "gravacao" | "material";
export type TipoMaterial = "pdf" | "docx" | "texto";
/** Arquivo do material como ficou na sessão; os caminhos são relativos à pasta dela. */
export interface ArquivoMaterial {
  nome: string; tipo: TipoMaterial; bytes: number; paginas: number | null;
  partes: string[]; texto: string | null; prints: string[]; falha: string | null;
}
export interface MaterialInfo { arquivos: ArquivoMaterial[]; texto: string | null; }
/** Pedido do `material_criar`; na edição `texto` é o "O que muda?". */
export interface NovoMaterial { titulo: string; tipo: PopTipo; alvo: string | null; alvo_id: string | null; texto: string | null; }
/** POP publicado na wiki (título `CÓD · Nome`), para escolher qual atualizar. */
export interface PopWiki { id: string; codigo: string; nome: string; departamento: string; url: string | null; }
/** `atualizado_em`: hora da busca em UTC (RFC 3339). */
export interface ListaPops { pops: PopWiki[]; atualizado_em: string | null; }
export interface Resumo { id: string; title: string; started_at: string; duration_ms: number | null; status: Status; url: string | null; codigo: string | null; tipo: PopTipo; error: string | null; doc_id: string | null; nome_pop: string | null; origem: Origem; }
/** Um passo montado da gravação (`candidates.json`); `t` em ms desde o início. */
export type TipoCandidato = "click" | "double_click" | "fill" | "drag" | "key" | "switch";
export type Marca = "important" | "no_change" | "possible_error" | "noise" | "after_auto_pause";
export interface Elemento { name: string; role: string; is_password?: boolean; }
export interface Candidato {
  id: string; t: number; kind: TipoCandidato; app: string; window: string; url: string | null;
  el: Elemento | null; input: { chars: number; password: boolean; text: string } | null;
  keys: string[]; flags: Marca[]; crop: string | null; context_shot: string | null;
}
export interface Detalhe extends Resumo { candidatos: number | null; pop: PopResult | null; alvo: string | null; escopo: Escopo | null; o_que_mudou: string | null; pasta: string; pagina_existente: string | null; material: MaterialInfo | null;
  /** Gravação ainda sem os passos montados: o "Tentar de novo" processa antes de gerar. */
  precisa_processar: boolean; }
export interface Inicio {
  claude_versao: string | null; claude_erro: string | null;
  /** `null`: ainda não conferiu (o início não espera a conferência). */
  configurado: boolean | null;
  gravacao: Gravacao; gravando: string | null; gerando: string | null;
  skill: SkillStatus;
}
export type PassoId = "claude" | "skill" | "wiki" | "python" | "libreoffice";
export type AcaoPasso = "instalar" | "conectar" | "entrar";
export type Passo = { id: PassoId } & (
  | { estado: "ok"; detalhe: string }
  | { estado: "falta"; detalhe: string; acao: AcaoPasso }
  | { estado: "bloqueado" }
  | { estado: "erro"; mensagem: string });
/** Texto como `Ctrl+Alt+P`: Ctrl e/ou Alt mais uma letra ou número. */
export interface Atalhos { pausar: string; marcar: string; }
export interface Config { modelo_claude: string; python: string | null; captura?: { atalhos?: Atalhos; [k: string]: unknown }; [k: string]: unknown; }
export interface ApiError { kind: string; mensagem: string; }
/** Passo do POP com os prints da gravação que podem ilustrá-lo (`crops/…` ou `shots/…`). */
export interface PassoPrint { n: number; texto: string; opcoes: string[]; }
/** Sem `tipo`: pergunta de opções. `tipo: "prints"`: um print por passo, em `passos`. */
export interface Pergunta { id: string; pergunta: string; opcoes: string[]; multipla: boolean; tipo?: "prints"; passos?: PassoPrint[]; }
export interface Perguntas { perguntas: Pergunta[]; }
export type AgentOutcome = ({ tipo: "pronto" } & PopResult) | ({ tipo: "perguntas" } & Perguntas);
export type Evento =
  | { evento: "sessao"; id: string }
  | { evento: "progresso"; id: string; texto: string }
  | { evento: "gravacao"; estado: Gravacao; id: string }
  | { evento: "fim"; id: string; titulo: string; acao: string; pop: PopResult | null; erro: string | null; kind: string | null }
  | { evento: "perguntas"; id: string; titulo: string }
  | { evento: "login_url"; passo: PassoId; url: string }
  | { evento: "pedir_titulo" }
  | { evento: "aviso"; texto: string }
  | { evento: "atualizacao"; versao: string }
  | { evento: "confirmar_sair" };
/** Área de um print em pixels da imagem original. */
export interface RetPrint { x: number; y: number; w: number; h: number; }
/** Pedido do `editar_print`: a cópia nova sai recortada ou com tarjas pretas. */
export type EdicaoPrint = ({ tipo: "recortar" } & RetPrint) | { tipo: "tarjar"; retangulos: RetPrint[] };
/** Mudança no print de um passo do rascunho, guardada até "Aplicar nos prints"; `adicionar` é o print de um passo que não tinha. */
export type MudancaPrint = { passo: number; tipo: "trocar" | "adicionar"; imagem: string } | { passo: number; tipo: "remover" };
