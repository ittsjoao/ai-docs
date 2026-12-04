# Fase 0: ambiente

Rode sempre, no início. Quando tudo já está instalado, leva segundos e você só diz "está tudo pronto". Nunca instale nada sem a pessoa dizer "sim" para aquele item.

## 1. Wiki (servidor `Wiki_Auster`)

Teste com `mcp__Wiki_Auster__list_collections`.

| Situação | O que fazer |
|---|---|
| Devolve as collections | Ok, siga. |
| A ferramenta `mcp__Wiki_Auster__list_collections` não existe | Explique: "Preciso ligar o Claude à wiki da Auster para criar a página do POP. Posso configurar?" Com o "sim", rode `claude mcp add --transport http --scope user Wiki_Auster https://wiki.auster.local/mcp`. Depois oriente o login (abaixo) e pare. |
| Pede autenticação / erro 401 / "needs auth" | Oriente o login (abaixo) e pare. |
| Erro de rede (não conecta, timeout, nome não resolve) | A wiki só funciona na rede da Auster. Peça para conferir se está no escritório ou na VPN e tentar de novo; persistindo, falar com a TI. |

O nome do servidor **tem de ser exatamente `Wiki_Auster`**: esta skill chama as ferramentas `mcp__Wiki_Auster__*`. Se `claude mcp add` disser que já existe um servidor com esse nome, rode `claude mcp list` e veja se ele aponta para `https://wiki.auster.local/mcp`; se aponta, o problema é só o login. Se já existe outro servidor para a mesma URL com outro nome, explique que a skill precisa dele com o nome `Wiki_Auster` e peça permissão para adicionar com esse nome.

**Login (texto para a pessoa, em passos curtos):**
1. Digite `/mcp` aqui no Claude Code e tecle Enter.
2. Escolha **Wiki_Auster** e depois a opção de autenticar.
3. O navegador vai abrir: entre com o seu usuário da Auster e autorize.
4. Volte aqui. Se a wiki ainda não aparecer, feche o Claude Code, abra de novo e digite `/criar-pop`.

## 2. Python

Os scripts da skill precisam de Python 3.10 ou mais novo. Descubra o comando (`<PY>`) nesta ordem, parando no primeiro que mostrar `Python 3.x` com x ≥ 10:
1. `python --version`
2. `py -3 --version`
3. caminhos completos: `%LOCALAPPDATA%\Programs\Python\Python312\python.exe`, `C:\Program Files\Python312\python.exe`

Mensagem "Python was not found; run without arguments to install from the Microsoft Store" ou nada impresso = **não instalado** (é o atalho da loja do Windows).

Faltando ou antigo:
- Explique: "Para gerar o PDF do POP no layout da Auster, preciso do Python, um programa gratuito. Posso instalar? O Windows vai pedir confirmação de administrador; é só aceitar."
- Com o "sim": `winget install --id Python.Python.3.12 -e --silent --accept-package-agreements --accept-source-agreements`
- Depois tente de novo os comandos acima (o `python` pode não aparecer na mesma sessão; o caminho completo costuma funcionar). Se nenhum funcionar, peça para fechar e abrir o Claude Code e chamar `/criar-pop` de novo.
- Recusou → encerre (ver "Recusa").

## 3. LibreOffice e curl: `ambiente.py`

Rode `<PY> "<SKILL>\scripts\ambiente.py"`. Ele **não instala nada**; só devolve:

```json
{"python": "3.12.8", "python_ok": true, "soffice": "C:\\Program Files\\LibreOffice\\program\\soffice.exe",
 "curl": "C:\\Windows\\System32\\curl.exe", "faltando": [], "comandos_instalacao": {}}
```

Para cada item de `faltando`, um de cada vez:

| Item | Para que serve (diga assim) | Ação com o "sim" |
|---|---|---|
| `libreoffice` | "O LibreOffice é um programa gratuito que transforma o POP em PDF no layout da Auster. Ocupa uns 350 MB. Posso instalar? O Windows vai pedir confirmação de administrador." | Rode o comando de `comandos_instalacao.libreoffice` (`winget install --id TheDocumentFoundation.LibreOffice -e --silent …`). Pode levar alguns minutos; avise. |
| `python` | (versão antiga) igual ao item 2 | Comando de `comandos_instalacao.python`. |
| `curl` | O Windows deveria trazer o `curl.exe` (Windows 10 ou mais novo). | Não há o que instalar pela skill: oriente procurar a TI e encerre. |

Depois de instalar, rode `ambiente.py` de novo e confirme que `faltando` ficou vazio.

Problemas comuns:
- `winget` não reconhecido: o "Instalador de Aplicativo" do Windows está faltando ou desatualizado. Oriente atualizar "Instalador de Aplicativo" pela Microsoft Store ou pedir à TI.
- A instalação terminou com erro de permissão / UAC negado: explique que é preciso aceitar a confirmação de administrador; se a pessoa não tiver essa permissão, pedir à TI.

## Recusa

Se a pessoa disser "não" a qualquer instalação: não insista e não tente alternativa. Encerre dizendo, em linguagem simples, **o que falta** e **para que serve**, e que ela pode chamar `/criar-pop` de novo quando quiser instalar (ou pedir à TI).

## Permissão na wiki

Para criar e editar POPs a pessoa precisa de permissão de **edição** na collection do departamento (o padrão da wiki é só leitura). Se `create_document` ou `update_document` falharem por permissão, oriente pedir à TI essa permissão, informando o nome da collection. Um envio de anexo recusado pelo `anexar.py` (ex.: 403 "Policy Condition failed") não é falta de permissão: segue o caminho de nova tentativa da Fase 6 do SKILL.md.
