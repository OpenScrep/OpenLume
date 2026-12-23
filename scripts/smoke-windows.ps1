# Teste rápido: o .exe abre a janela "OpenLume", continua vivo e fecha.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'

$p = Start-Process -FilePath $Exe -PassThru
try {
    $limite = (Get-Date).AddSeconds(30)
    do {
        Start-Sleep -Seconds 1
        $p.Refresh()
        if ($p.HasExited) { throw "o processo saiu sozinho (código $($p.ExitCode))" }
    } until ($p.MainWindowTitle -eq 'OpenLume' -or (Get-Date) -gt $limite)

    if ($p.MainWindowTitle -ne 'OpenLume') { throw 'a janela "OpenLume" não apareceu em 30 s' }
    Start-Sleep -Seconds 5
    $p.Refresh()
    if ($p.HasExited) { throw 'o processo caiu depois de abrir a janela' }

    if (-not $p.CloseMainWindow()) { throw 'não foi possível pedir o fechamento da janela' }
    if (-not $p.WaitForExit(10000)) { throw 'o processo não encerrou em 10 s' }
    Write-Host 'Janela abriu, processo ficou vivo e fechou.'
}
finally {
    if (-not $p.HasExited) { $p.Kill() }
}
