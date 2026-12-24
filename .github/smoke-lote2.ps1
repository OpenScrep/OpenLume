# TEMPORÁRIO (só nesta branch de CI): abre uma composição de 3 camadas, toca, testa Solo e mescla, salva e reabre.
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

$comp = Join-Path (Resolve-Path $Out) 'camadas.olcomp'
# Formato da 0.5.0 (sem blend nem solo), para conferir a compatibilidade.
$clipes = 1..3 | ForEach-Object { "  <Clip layer=`"$_`" column=`"1`" name=`"v$_`" path=`"$((Resolve-Path "v$_.mp4").Path)`" loop=`"true`"/>" }
@('<?xml version="1.0" encoding="UTF-8"?>', '<OpenLumeComposition version="1" opacity="1">',
  '  <Layer index="1" opacity="1" hidden="false"/>', '  <Layer index="2" opacity="0.5" hidden="false"/>',
  '  <Layer index="3" opacity="0.5" hidden="false"/>') + $clipes + '</OpenLumeComposition>' | Set-Content $comp
$env:OPENLUME_LOG = '1'
$p = $null
try {
    Abrir @($comp) '1-aberta'
    Clique 297 66 '2-coluna1'
    Start-Sleep -Seconds 20; Captura '3-tres-camadas'
    Clique 71 223 '4-solo-layer2'
    Clique 71 223 '5-sem-solo'
    Clique 201 124 '6-menu-mescla'
    Teclas '{DOWN}{DOWN}{DOWN}{DOWN}{ENTER}' '7-mescla-escolhida'
    Teclas '^s' '8-salva'
    Get-Content $comp | ForEach-Object { Write-Host "OLCOMP| $_" }
    Fechar
    Abrir @() '9-reaberta'
    if ([W]::Titulos([uint32]$p.Id) -like 'OpenLume - camadas*') { Write-Host 'REABRIU=ok' } else { Write-Host 'REABRIU=nao' }
    Clique 297 66 '10-coluna1-de-novo'
    Clique 492 38 '11-menu-output'
    Clique 505 163 '12-advanced'
    if ([W]::Titulos([uint32]$p.Id) -contains 'Advanced Output') { Write-Host 'ADVANCED_OUTPUT=aberto' } else { Write-Host 'ADVANCED_OUTPUT=nao_aberto' }
    Fechar
}
finally {
    if ($p -and -not $p.HasExited) { $p.Kill() }
    Get-ChildItem $Out -Filter 'stderr-*' | ForEach-Object { Get-Content $_.FullName | Select-Object -Last 8 | ForEach-Object { Write-Host "LOG| $_" } }
}
