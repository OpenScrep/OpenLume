# TEMPORÁRIO (só nesta branch de CI): abre o app, tenta Output > Advanced e captura a tela.
param([Parameter(Mandatory)][string]$Exe, [string]$Out = 'capturas', [string]$Cliques = '')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  delegate bool Cb(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Cb cb, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int n);
  public static List<string> Titulos(uint alvo) {
    var r = new List<string>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p);
      if (p == alvo && IsWindowVisible(h)) { var s = new StringBuilder(256); GetWindowText(h, s, 256); r.Add(s.ToString()); }
      return true; }, IntPtr.Zero);
    return r;
  }
}
'@
[W]::SetProcessDPIAware() | Out-Null
New-Item -ItemType Directory -Force $Out | Out-Null
function Captura($nome) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $img = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($img)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $img.Save((Join-Path (Resolve-Path $Out) "$nome.png")); $g.Dispose(); $img.Dispose()
    $t = [W]::Titulos([uint32]$p.Id) -join ' | '
    Write-Host "$nome (tela $($b.Width)x$($b.Height)); janelas do processo: $t"
}

function Abrir([string[]]$argumentos, $nome) {
    $o = @{ FilePath = $Exe; PassThru = $true; RedirectStandardError = "$Out\stderr-$nome.txt" }
    if ($argumentos) { $o.ArgumentList = $argumentos }
    $script:p = Start-Process @o
    $limite = (Get-Date).AddSeconds(60)
    do {
        Start-Sleep -Seconds 1; $p.Refresh()
        if ($p.HasExited) { throw "o processo saiu sozinho (código $($p.ExitCode))" }
    } until (([W]::Titulos([uint32]$p.Id) -like 'OpenLume*') -or (Get-Date) -gt $limite)
    Start-Sleep -Seconds 8; $p.Refresh()
    [W]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
    Start-Sleep -Seconds 2
    Captura $nome
}
function Teclas($k, $nome) { [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Seconds 4; if ($nome) { Captura $nome } }
function Clique($x, $y, $nome) {
    [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 500
    [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
    [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Seconds 4
    Captura $nome
}
function Fechar {
    $p.CloseMainWindow() | Out-Null
    if (-not $p.WaitForExit(15000)) { Captura 'nao-fechou'; throw 'o processo não encerrou' }
    Write-Host "FECHOU=ok codigo=$($p.ExitCode)"
}

$video = (Resolve-Path 'teste.mp4').Path
$comp = Join-Path (Resolve-Path $Out) 'prova.olcomp'
$p = $null
try {
    Abrir @($video) '1-com-video'
    Teclas '^s' '2-dialogo-salvar'
    Teclas "$comp{ENTER}" '3-salvo'
    if (-not (Test-Path $comp)) { throw 'a composição não foi salva' }
    Write-Host 'SALVOU=ok'; Get-Content $comp | ForEach-Object { Write-Host "OLCOMP| $_" }
    Fechar
    Abrir @() '4-reaberto'
    if ([W]::Titulos([uint32]$p.Id) -like 'OpenLume - prova*') { Write-Host 'REABRIU=ok' } else { Write-Host 'REABRIU=nao' }
    Clique 268 342 '4b-previa-a'
    Start-Sleep -Seconds 2; Captura '4c-previa-b'
    # Salvar como sem extensão, com destino já existente (bloqueio da revisão do Tech Lead)
    $show = Join-Path (Resolve-Path $Out) 'show.olcomp'
    Set-Content $show 'SENTINELA'
    Teclas '^+s' '4d-salvar-como'
    $sem = $show -replace '\.olcomp$',''
    Teclas "$sem{ENTER}" '4e-apos-enter'
    if ((Get-Content $show -Raw).Trim() -eq 'SENTINELA') { Write-Host 'SOBRESCREVEU_ANTES_DE_RESPONDER=nao' } else { Write-Host 'SOBRESCREVEU_ANTES_DE_RESPONDER=sim' }
    Clique 625 378 '4f-cancelar'
    if ((Get-Content $show -Raw).Trim() -eq 'SENTINELA') { Write-Host 'APOS_CANCELAR_INTACTO=sim' } else { Write-Host 'APOS_CANCELAR_INTACTO=nao' }
    Teclas '^+s' $null
    Teclas "$sem{ENTER}" '4f2-confirmar-de-novo'
    Clique 533 378 '4f3-substituir'
    if ((Get-Content $show -Raw).Trim() -eq 'SENTINELA') { Write-Host 'SUBSTITUIR_GRAVOU=nao' } else { Write-Host 'SUBSTITUIR_GRAVOU=sim' }
    # Ctrl+N com clipe no ar deve pedir confirmação
    Clique 298 305 '4g-no-ar'
    Teclas '^n' '4h-nova'
    Clique 625 378 '4i-nova-cancelada'
    Clique 492 38 '5-menu-output'
    Clique 505 163 '6-advanced'
    if ([W]::Titulos([uint32]$p.Id) -contains 'Advanced Output') { Write-Host 'ADVANCED_OUTPUT=aberto' } else { Write-Host 'ADVANCED_OUTPUT=nao_aberto' }
}
finally {
    if ($p -and -not $p.HasExited) { $p.Kill() }
}
