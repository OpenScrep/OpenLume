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
$extra += "  <Clip layer=`"3`" column=`"4`" name=`"c4-v1`" path=`"$((Resolve-Path "v1.mp4").Path)`" loop=`"true`"/>"
$clipes = 1..3 | ForEach-Object { "  <Clip layer=`"$_`" column=`"1`" name=`"v$_`" path=`"$((Resolve-Path "v$_.mp4").Path)`" loop=`"true`"/>" }
@('<?xml version="1.0" encoding="UTF-8"?>', '<OpenLumeComposition version="1" opacity="1">',
  '  <Layer index="1" opacity="1" hidden="false"/>', '  <Layer index="2" opacity="0.5" hidden="false"/>',
  '  <Layer index="3" opacity="0.5" hidden="false"/>') + $clipes + $extra + '</OpenLumeComposition>' | Set-Content $comp
$env:OPENLUME_LOG = '1'
function Monitor {
    $img = New-Object System.Drawing.Bitmap 246, 52
    $g = [System.Drawing.Graphics]::FromImage($img); $g.CopyFromScreen(5, 463, 0, 0, $img.Size)
    $h = @(); for ($i = 2; $i -lt 246; $i += 4) { for ($j = 2; $j -lt 52; $j += 4) { $h += $img.GetPixel($i, $j).ToArgb() } }
    $g.Dispose(); $img.Dispose(); $h -join ','
}
function Rajada($x, $y, $nome) {
    # Clica e amostra o Output Monitor sem parar por 3 s; conta quadros pretos.
    $img = New-Object System.Drawing.Bitmap 246, 52
    $g = [System.Drawing.Graphics]::FromImage($img)
    [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300
    [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    $t = [Diagnostics.Stopwatch]::StartNew(); $total = 0; $pretos = 0; $primeiro = -1; $ultimo = -1; $mudancas = 0; $antes = ''
    while ($t.ElapsedMilliseconds -lt 3000) {
        $g.CopyFromScreen(5, 463, 0, 0, $img.Size)
        $max = 0; $sinal = ''
        for ($i = 4; $i -lt 246; $i += 8) { for ($j = 4; $j -lt 52; $j += 8) { $c = $img.GetPixel($i, $j); $m = [Math]::Max($c.R, [Math]::Max($c.G, $c.B)); if ($m -gt $max) { $max = $m } } }
        $total++
        if ($max -lt 40) { $pretos++; if ($primeiro -lt 0) { $primeiro = $t.ElapsedMilliseconds }; $ultimo = $t.ElapsedMilliseconds }
    }
    $g.Dispose(); $img.Dispose()
    Write-Host "RAJADA| $nome amostras=$total pretas=$pretos de_ms=$primeiro ate_ms=$ultimo"
    Start-Sleep -Seconds 1
}
function Ritmo($passo) { Start-Sleep -Seconds 3; $l = Get-Content "$Out\stderr-1-aberta.txt" | Select-String 'ritmo' | Select-Object -Last 1; Write-Host "LOG| $passo (total de linhas ritmo: $((Get-Content "$Out\stderr-1-aberta.txt" | Select-String 'ritmo').Count)) $l" }
$p = $null
try {
    Abrir @($comp) '1-aberta'
    Clique 297 66 '2-coluna1'; Ritmo 'coluna1'
    Clique 418 66 '3-coluna2-layer3-vazia'; Ritmo 'coluna2'
    # Controle do detector: coluna toda vazia TEM de dar preto.
    Clique 297 66 '4-coluna1'
    Rajada 538 66 'controle-coluna3-vazia'
    Captura '5-coluna3'; Ritmo 'coluna3'
    # Coluna com clipe só na Layer 3: não pode haver quadro preto na troca.
    foreach ($n in 1..6) {
        Clique 297 66 "6-coluna1-rep$n"
        Rajada 658 66 "troca-coluna4-rep$n"
    }
    Captura '7-coluna4'; Ritmo 'coluna4'
    # Com Ignore Column Trigger na Layer 2
    Clique 297 66 '8-coluna1'
    Clique 201 220 '9-menu-layer2'
    Teclas '{DOWN}{DOWN}{DOWN}{DOWN}{DOWN}{ENTER}' '10-layer2-ignora'
    Rajada 658 66 'troca-com-ignore'
    Captura '11-coluna4-com-ignore'; Ritmo 'ignore'
    Teclas '^s' '12-salva'
    # Três camadas pausadas: o Output Monitor deve ficar parado e acompanhar o Solo.
    Clique 297 66 '13-coluna1'
    foreach ($y in 158, 254, 342) { Clique 265 $y "14-seleciona-$y"; Clique 564 556 "15-pausa-$y" }
    $m1 = Monitor; Start-Sleep -Seconds 2; $m2 = Monitor
    Write-Host "PAUSADO| parado=$($m1 -eq $m2)"; Captura '16-pausado'
    Clique 71 223 '17-pausado-solo'
    $m3 = Monitor; Write-Host "PAUSADO| mudou_com_solo=$($m3 -ne $m2)"
    Clique 71 223 '18-pausado-sem-solo'
    $m4 = Monitor; Write-Host "PAUSADO| voltou_igual=$($m4 -eq $m2)"
    Teclas '^s' $null
    Fechar
}
finally {
    if ($p -and -not $p.HasExited) { $p.Kill() }
    Get-ChildItem $Out -Filter 'stderr-*' | ForEach-Object { Get-Content $_.FullName | Select-Object -Last 8 | ForEach-Object { Write-Host "LOG| $_" } }
}
