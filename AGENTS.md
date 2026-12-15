# ai-docs

## O que e

Pops: app Windows (Tauri v2 + Rust) que grava um procedimento (cliques, texto digitado e prints, sem audio) e gera ou atualiza, com a skill `/criar-pop` em modo app via `claude -p`, um POP no padrao da Auster na wiki (Outline). Antes se chamava screenManual.

## Como rodar

- UI: `crates/app/ts` compila com `npm run build` (tsc) para `crates/app/ui/*.js`, que e gitignored; `npm test` roda os `ts-check/*.check.mjs`
- testes: `cargo test --workspace` e `cargo clippy --workspace --all-targets -- -D warnings`
- instalador: `scripts/build-instalador.ps1` -> `target/release/bundle/nsis/Pops_<versao>_x64-setup.exe` (rodar fora do sandbox)
- versao: `version` em `crates/app/tauri.conf.json` e `crates/app/Cargo.toml`
- CI: `.github/workflows/build.yml` (windows-latest) roda testes, clippy, `npm test` e o instalador em push no master; tag `v*` publica o setup na Release

## Armadilhas

- `pops-cli.exe` precisa estar ao lado do `Pops.exe` (`real.rs` procura em `current_exe().parent()`); o bundle o leva como resource, entao o CLI tem que ser compilado em release antes do `cargo tauri build`
- `cargo tauri build` extrai o NSIS em `%LOCALAPPDATA%\tauri`; no sandbox do Claude Code isso da "Acesso negado (os error 5)"
- dados em `%LOCALAPPDATA%\com.b2list.pops` (config, sessoes, skill do operador); a caixinha da desinstalacao apaga essa pasta (precisa bater com `identifier`); o programa fica em `%LOCALAPPDATA%\Pops`
- `customLanguageFiles` do NSIS substitui o arquivo de idioma inteiro: `crates/app/nsis/PortugueseBR.nsh` tem todas as LangStrings e fica sem BOM (o Tauri poe o BOM ao copiar)
- `claude mcp login`/`claude auth login` saem com 1 sem terminal: o Pops roda num ConPTY invisivel (`portable-pty`), responde ao `ESC[6n` que o ConPTY manda ao abrir (sem resposta ele trava) e abre a URL lida; prova manual: `cargo test -p screenmanual-app --bin Pops -- --ignored pty`
- a URL que o `claude auth login` imprime e a do fluxo manual (`code=true`): a pagina mostra um codigo que a CLI espera em `Paste code here`; o Pops tem o campo "Codigo que apareceu no navegador" e o `colar_codigo_login` digita o codigo (e o Enter a parte) no ConPTY. A wiki volta sozinha pelo localhost; prova: `--ignored pty` (`pty_digita_o_codigo`)
- agente headless: so o MCP `Wiki_Auster` (`--strict-mcp-config --mcp-config`); escrita so por `Edit(...)`; scripts da skill so por `pops-cli py|baixar|tamanho|tarjar` (regra com caminho do python entre aspas e negada); `claude -p` aninhado numa sessao do Claude Code falha com "Linha de comando muito longa"
- a skill `skill/criar-pop` e embutida no app e sobrescreve `~/.claude/skills/criar-pop`; `skill/.gitattributes` (`* -text`) mantem os bytes estaveis
- area do `pops-cli tarjar` sempre entre aspas: o Windows PowerShell 5.1 transforma `0.0,0.0,1.0,1.0` sem aspas em `0,0,1,1`
- atualizacao automatica (`tauri-plugin-updater`, `src/atualizacao.rs`): o Pops confere `latest.json` da ultima Release ao abrir e a cada 6 h; o build exige a chave `TAURI_SIGNING_PRIVATE_KEY` (secret do repo no CI, `~/.tauri/pops.key` local) e a `pubkey` do `tauri.conf.json` tem que ser o par dela; perder a chave deixa os Pops instalados sem atualizacao
- publicar versao: subir `version` nos dois arquivos, merge no master e tag `v<versao>`; a Release leva o setup, o `.sig` e o `latest.json`
- criacao em que a pessoa escolhe atualizar uma pagina existente: a skill termina com `fase: erro` e o `doc_id` dela no `result.json`; o app oferece "Atualizar ... com esta gravacao" (`converter_em_edicao`: vira `editar` com `alvo_id`, apaga a IA e o `estado.json`). `logs/` nao e apagado no refazer: a skill e instruida a nao ler
- a lista mostra uma linha por POP: sessoes com o mesmo `doc_id` (o `pop.doc_id` ou o `alvo_id` da edicao) se juntam, a mais recente representa o POP e as outras aparecem no painel em "Outras gravacoes deste POP" (sessao de gravacao aberta) ou "Outras sessoes deste POP" (sessao de material aberta)
- `pop_docx.py` desenha tabela Markdown recuada dentro de um passo (sem quebrar a numeracao); antes ela saia como texto com barras e a IA parava em erro
- o MCP nao informa permissao por usuario; a lista de POPs vem dos `tool_result` do stream-json (nao do texto da IA) e a permissao de edicao so e conferida ao aplicar
- sessao de material (`session.json` `origem: material`): `material.json` + `material/enviado/` (texto digitado em `texto.md`) + prints em `crops/m###.png`, sem `registro.md`/`shots/`; a skill le PDF com `Read` do arquivo inteiro, nunca com `pages` (exige poppler, ausente), e o app divide PDF acima de 90 paginas ou 12 MB em `partes`; o `Read` recusa PDF acima de 20 MB e descarta o que passa do limite da requisicao (~15 MB), e o PDF lido antes sai do contexto quando entra outro

<!-- hooks:start — gerenciado por ~/.claude/scripts; edite la, nao aqui -->
## Tarefa, branch e commit

- Branch: `feat|fix|chore|docs/<assunto-em-kebab-case>`
- Nao commitar direto em: main, master — main e a branch publicada
- Commit: `tipo(escopo): assunto`, so assunto, sem corpo, sem Co-Authored-By

## Documentacao viva

- Schema, env, rota/contrato ou deploy que muda atualiza a doc do repo no mesmo trabalho (`.env.example`, doc da API, doc de deploy).
- Regra de negocio, armadilha ou comando que nao se deduz do codigo: este arquivo (fora do bloco) e a wiki, sem perguntar ao usuario o que registrar.
- Wiki `~/Documents/wiki/pessoal-wiki`, dominio `projects`: consulte o `llms.txt` antes de perguntar; escreva seguindo o AGENTS.md dela, com entrada no `log.md`. O Stop cobra commit e push.

## Qualidade

- Antes de fechar: `/code-review` e `/simplify` no diff; `/security-review` quando tocar auth, segredo, permissao ou exposicao.
- UI, texto, acessibilidade, layout mobile ou comentarios: skills `antislop*` (modo `during`, com o Delivery Gate antes de entregar).
<!-- hooks:end -->
