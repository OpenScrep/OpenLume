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
$extra = @(@(1,'v3'), @(2,'v1')) | ForEach-Object { "  <Clip layer=`"$($_[0])`" column=`"2`" name=`"c2-$($_[1])`" path=`"$((Resolve-Path "$($_[1]).mp4").Path)`" loop=`"true`"/>" }
$clipes = 1..3 | ForEach-Object { "  <Clip layer=`"$_`" column=`"1`" name=`"v$_`" path=`"$((Resolve-Path "v$_.mp4").Path)`" loop=`"true`"/>" }
@('<?xml version="1.0" encoding="UTF-8"?>', '<OpenLumeComposition version="1" opacity="1">',
  '  <Layer index="1" opacity="1" hidden="false"/>', '  <Layer index="2" opacity="0.5" hidden="false"/>',
  '  <Layer index="3" opacity="0.5" hidden="false"/>') + $clipes + $extra + '</OpenLumeComposition>' | Set-Content $comp
$env:OPENLUME_LOG = '1'
function Ritmo($passo) { Start-Sleep -Seconds 3; $l = Get-Content "$Out\stderr-1-aberta.txt" | Select-String 'ritmo' | Select-Object -Last 1; Write-Host "LOG| $passo (total de linhas ritmo: $((Get-Content "$Out\stderr-1-aberta.txt" | Select-String 'ritmo').Count)) $l" }
$p = $null
try {
    Abrir @($comp) '1-aberta'
    Clique 297 66 '2-coluna1'; Ritmo 'coluna1'
    Clique 201 220 '3-menu-layer2'
    Teclas '{DOWN}{DOWN}{DOWN}{DOWN}{DOWN}{ENTER}' '4-layer2-ignora'
    Clique 418 66 '5-coluna2-vazio-na-layer3'; Ritmo 'coluna2'
    Clique 538 66 '6-coluna3-toda-vazia'; Ritmo 'coluna3'
    Clique 297 66 '7-coluna1-volta'; Ritmo 'coluna1b'
    Clique 201 124 '8-menu-layer3'
    Teclas '{DOWN}{DOWN}{ENTER}' '9-layer3-alpha'
    Clique 201 124 '10-menu-layer3'
    Teclas '{DOWN}{DOWN}{DOWN}{ENTER}' '11-layer3-screen'
    Teclas '^s' '12-salva'
    Get-Content $comp | ForEach-Object { Write-Host "OLCOMP| $_" }
    Fechar
    Abrir @() '13-reaberta'
    Clique 297 66 '14-coluna1'
    Clique 418 66 '15-coluna2'
    Fechar
}
finally {
    if ($p -and -not $p.HasExited) { $p.Kill() }
    Get-ChildItem $Out -Filter 'stderr-*' | ForEach-Object { Get-Content $_.FullName | Select-Object -Last 8 | ForEach-Object { Write-Host "LOG| $_" } }
}
