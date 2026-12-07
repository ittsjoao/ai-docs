# ai-docs

## O que e

screenManual: app Windows (Tauri v2 + Rust) que grava um procedimento e gera com Claude Code um manual passo a passo no Outline.

## Como rodar

- UI: `crates/app/ts` compila com `npm run build` (tsc) para `crates/app/ui/*.js`, que e gitignored
- instalador: `scripts/build-instalador.ps1` -> `target/release/bundle/nsis/screenManual_<versao>_x64-setup.exe`
- CI: `.github/workflows/build.yml` (windows-latest) roda o mesmo script em push no master; tag `v*` publica o setup na Release

## Armadilhas

- `pops-cli.exe` precisa estar ao lado do `screenManual.exe` (`real.rs` procura em `current_exe().parent()`); o bundle o leva como resource, entao o CLI tem que ser compilado em release antes do `cargo tauri build`
- `cargo tauri build` extrai o NSIS em `%LOCALAPPDATA%\tauri`; no sandbox do Claude Code isso da "Acesso negado (os error 5)"
- dados em `%LOCALAPPDATA%\com.b2list.pops` (config, sessoes, skill do operador); a caixinha da desinstalacao apaga essa pasta (precisa bater com `identifier`); o programa fica em `%LOCALAPPDATA%\Pops`
- `claude mcp login`/`claude auth login` saem com 1 sem terminal: o Pops roda num ConPTY invisivel (`portable-pty`), responde ao `ESC[6n` que o ConPTY manda ao abrir (sem resposta ele trava) e abre a URL lida; prova manual: `cargo test -p screenmanual-app --bin Pops -- --ignored pty`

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
