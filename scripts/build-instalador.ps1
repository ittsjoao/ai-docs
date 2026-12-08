# Gera o instalador NSIS do Pops (Pops_<versao>_x64-setup.exe) em target/release/bundle/nsis/.
# O mesmo script roda local e no GitHub Actions. O pops-cli precisa sair antes do bundle:
# o tauri.conf.json o empacota como recurso, ao lado do Pops.exe. A ultima tela do NSIS
# (modelo padrao do Tauri) oferece abrir o app.
# A atualizacao automatica exige o instalador assinado (.sig): a chave vem de
# TAURI_SIGNING_PRIVATE_KEY (secret no CI) ou de ~/.tauri/pops.key. Ao lado do instalador sai o
# latest.json que o Pops instalado confere na ultima Release.
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
$app = Join-Path $raiz 'crates/app'

if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
    $chave = Join-Path $HOME '.tauri/pops.key'
    if (-not (Test-Path $chave)) { throw "sem TAURI_SIGNING_PRIVATE_KEY nem $chave" }
    $env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content $chave -Raw).Trim()
}
if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = '' }

Push-Location $app
try {
    npm ci
    if ($LASTEXITCODE) { throw 'npm ci falhou' }
    npm run build
    if ($LASTEXITCODE) { throw 'tsc falhou' }
} finally { Pop-Location }

Push-Location $raiz
try {
    cargo build --release -p pops-cli
    if ($LASTEXITCODE) { throw 'build do CLI falhou' }
} finally { Pop-Location }

Push-Location $app
try {
    cargo tauri build
    if ($LASTEXITCODE) { throw 'cargo tauri build falhou' }
} finally { Pop-Location }

$versao = (Get-Content (Join-Path $app 'tauri.conf.json') -Raw | ConvertFrom-Json).version
$nsis = Join-Path $raiz 'target/release/bundle/nsis'
$setup = "Pops_${versao}_x64-setup.exe"
$assinatura = (Get-Content (Join-Path $nsis "$setup.sig") -Raw).Trim()
$latest = [ordered]@{
    version   = $versao
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = [ordered]@{
        'windows-x86_64' = [ordered]@{
            signature = $assinatura
            url       = "https://github.com/ittsjoao/ai-docs/releases/download/v$versao/$setup"
        }
    }
}
$latest | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $nsis 'latest.json') -Encoding ascii

Get-ChildItem (Join-Path $nsis '*') -Include *.exe, *.sig, latest.json | ForEach-Object { $_.FullName }
