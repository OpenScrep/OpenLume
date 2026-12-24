# TEMPORÁRIO (só nesta branch de CI): Advanced Output: grade Linear e Bezier, salvar, carregar e reabrir preset.
param([Parameter(Mandatory)][string]$Exe, [string]$Out = 'capturas', [string]$Cliques = '')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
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
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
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

$comp = Join-Path (Resolve-Path $Out) 'warp.olcomp'
@('<?xml version="1.0" encoding="UTF-8"?>', '<OpenLumeComposition version="1" opacity="1">',
  "  <Clip layer=`"1`" column=`"1`" name=`"v1`" path=`"$((Resolve-Path 'v1.mp4').Path)`" loop=`"true`"/>",
  '</OpenLumeComposition>') | Set-Content $comp
$env:OPENLUME_LOG = '1'
$presets = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'OpenLume\presets\screensetup'
function Arrasta($x1, $y1, $x2, $y2, $ctrl, $nome) {
    [W]::SetCursorPos($x1, $y1) | Out-Null; Start-Sleep -Milliseconds 500
    [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 200
    foreach ($i in 1..10) {
        [W]::SetCursorPos([int]($x1 + ($x2 - $x1) * $i / 10), [int]($y1 + ($y2 - $y1) * $i / 10)) | Out-Null
        [W]::mouse_event(1, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
    }
    if ($ctrl) { [W]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300; [W]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300 }
    [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
    if ($ctrl) { [W]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }
    Start-Sleep -Seconds 3
    Captura $nome
}
function Preset($nome) {
    $f = Join-Path $presets "$nome.xml"
    if (-not (Test-Path $f)) { Write-Host "PRESET| $nome NAO-EXISTE"; return }
    Write-Host "PRESET| $nome sha=$((Get-FileHash $f).Hash.Substring(0,12))"
    Get-Content $f | ForEach-Object { Write-Host "PRESET| $_" }
}
function Campo($y, $valor, $nome) { Clique 930 $y "$nome-foco"; Teclas "^a$valor{ENTER}" $nome }
function Advanced($nome) { Clique 492 38 "$nome-menu"; Clique 505 163 $nome }
$p = $null
try {
    Abrir @($comp) '1-aberta'
    Clique 297 66 '2-no-ar'
    Advanced '3-advanced'
    Clique 187 99 '4-saida'
    Clique 60 200 '5-slice'
    Clique 68 66 '6-menu-preset'; Clique 100 104 '7-salvar-como'; Teclas '^areto{ENTER}' '8-salvo-reto'; Preset 'reto'
    Clique 408 99 '9-edit-points'
    Campo 528 3 '10-colunas3'
    Campo 556 3 '11-linhas3'
    Arrasta 507 410 560 380 $false '12-centro-arrastado'
    Teclas '{RIGHT}{RIGHT}' '13-setas'
    Teclas '^z' '14-desfeito'; Teclas '^y' '15-refeito'
    Clique 68 66 '16-menu-preset'; Clique 100 104 '17-salvar-como'; Teclas '^alinear{ENTER}' '18-salvo-linear'; Preset 'linear'
    Clique 900 498 '19-bezier'
    Arrasta 646 380 646 320 $false '20-alca-arrastada'
    Clique 888 66 '21-testcard'
    Clique 68 66 '22-menu-preset'; Clique 100 104 '23-salvar-como'; Teclas '^abezier{ENTER}' '24-salvo-bezier'; Preset 'bezier'
    Clique 900 586 '25-reset'
    Clique 68 66 '26-menu-preset'; Clique 100 104 '27-salvar-como'; Teclas '^azerado{ENTER}' '28-salvo-zerado'; Preset 'zerado'
    # Load: os presets aparecem em ordem (bezier, linear, reto, zerado) depois de Save e Save As.
    Clique 68 66 '29-menu-preset'; Clique 100 128 '29b-carregou-bezier'
    Clique 68 66 '29c-menu-preset'; Clique 100 80 '29d-regravou'; Preset 'bezier'
    Clique 993 29 '30-fechou-advanced'
    Fechar
    Abrir @($comp) '31-reaberto'
    Clique 297 66 '32-no-ar'
    Advanced '33-advanced'
    Clique 187 99 '34-saida'
    Clique 60 200 '35-slice'
    Clique 408 99 '36-edit-points'
    Write-Host 'FIM=ok'
}
finally {
    if ($p -and -not $p.HasExited) { $p.Kill() }
    Get-ChildItem $Out -Filter 'stderr-*' | ForEach-Object { Get-Content $_.FullName | Select-Object -Last 8 | ForEach-Object { Write-Host "LOG| $_" } }
}
