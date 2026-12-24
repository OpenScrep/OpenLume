# TEMPORÁRIO (só nesta branch de CI): decks: troca com vídeo no ar, menu Deck, arraste de clipe, salvar e reabrir.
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

function Menu($n, $nome) {
    Clique 230 38 "$nome-menu"
    Teclas (('{DOWN}' * $n) + '{ENTER}') $nome
}
function Botao($texto, $nome) {
    # Botão do diálogo nativo, achado pelo texto.
    $doProcesso = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ProcessIdProperty), ([int]$p.Id)
    $porNome = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $texto
    $alvo = $null
    foreach ($j in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $doProcesso)) {
        $alvo = $j.FindFirst('Descendants', $porNome); if ($alvo) { break }
    }
    if (-not $alvo) { Captura "$nome-sem-botao"; throw "botão '$texto' não encontrado" }
    $r = $alvo.Current.BoundingRectangle
    Clique ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2)) $nome
}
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
function Andando($passo) {
    $a = Monitor; Start-Sleep -Milliseconds 1500; $b = Monitor
    Write-Host "PAUSADO| $passo video_andando=$($a -ne $b)"
}
function Salvo($passo) {
    Teclas '^s' $null
    Get-Content $comp | ForEach-Object { Write-Host "OLCOMP| $passo $($_ -replace '[A-Za-z]:\\[^"]*\\', '')" }
}
$p = $null
try {
    Abrir @($comp) '1-aberta'
    Salvo 'antes-sem-decks'
    Clique 297 66 '2-coluna1'; Ritmo 'coluna1'; Andando 'deck1'
    # Troca de deck com vídeo no ar: sem quadro preto e o vídeo segue.
    foreach ($n in 1..3) {
        Rajada 325 365 "para-deck2-rep$n"; Captura "3-deck2-rep$n"; Andando "no-deck2-rep$n"
        Rajada 265 365 "para-deck1-rep$n"
    }
    Rajada 380 365 'para-deck3'; Captura '4-deck3'; Ritmo 'no-deck3'
    Clique 265 365 '5-deck1'
    # Menu Deck
    Menu 2 '6-duplicado'; Andando 'apos-duplicar'
    Menu 3 '7-renomear'
    Teclas 'Refrao{ENTER}' '8-renomeado'
    Menu 1 '9-novo'
    Menu 4 '10-removido-vazio'
    Clique 325 365 '11-refrao'
    Menu 2 '12-duplicado-para-remover'
    Menu 4 '13-pergunta'
    Botao 'Cancelar' '14-cancelado'
    Menu 4 '15-pergunta'
    Botao 'Remover' '16-removido-com-clipes'
    Andando 'apos-remover-copia'
    # Arraste pelo nome, no deck Refrao: mover, trocar e copiar (Ctrl).
    Clique 325 365 '17-refrao'
    Arrasta 418 254 538 222 $false '18-movido'
    Arrasta 418 342 538 254 $false '19-trocado'
    Arrasta 640 158 538 124 $true '20-copiado'
    Andando 'apos-arrastar'; Ritmo 'fim'
    Salvo 'com-decks'
    Fechar
    Abrir @($comp) '21-reaberta'
    Clique 325 365 '22-reaberta-refrao'
    Salvo 'reaberta'
    # Clipe no ar levado para outra camada: remover o deck tem de tirá-lo do ar também.
    Clique 265 365 '23-deck1'
    Clique 297 66 '24-coluna1'; Andando 'antes-de-remover-no-ar'
    Arrasta 265 342 538 222 $false '24b-levado-para-layer2'
    Andando 'apos-levar'; Ritmo 'levado'
    Menu 4 '25-pergunta-no-ar'
    Botao 'Remover' '26-removido-no-ar'
    Rajada 100 420 'controle-saida-vazia'
    # Muitos decks: a barra tem de rolar até o deck novo.
    foreach ($n in 1..16) { Menu 1 "27-novo-$n" }
    Captura '28-muitos-decks'
    $p.Kill(); $p.WaitForExit()
    # Aviso de vídeos ausentes em dois decks: remover um deck tira o nome do aviso.
    $falta = Join-Path (Resolve-Path $Out) 'ausentes.olcomp'
    $pasta = (Resolve-Path $Out).Path
    @('<?xml version="1.0" encoding="UTF-8"?>', '<OpenLumeComposition version="1" opacity="1">',
      '  <Deck name="Deck 1"/>', '  <Deck name="Deck 2"/>', '  <Deck name="Deck 3"/>',
      "  <Clip deck=`"1`" layer=`"1`" column=`"1`" name=`"falta-um`" path=`"$pasta\nao-existe-1.mp4`" loop=`"true`"/>",
      "  <Clip deck=`"2`" layer=`"1`" column=`"1`" name=`"falta-dois`" path=`"$pasta\nao-existe-2.mp4`" loop=`"true`"/>",
      '</OpenLumeComposition>') | Set-Content $falta
    Abrir @($falta) '31-ausentes'
    Clique 318 365 '32-ausentes-deck2'
    Menu 4 '33-pergunta'
    Botao 'Remover' '34-removido-deck2'
    Clique 265 365 '35-deck1'
    Menu 4 '36-pergunta'
    Botao 'Remover' '37-removido-deck1'
    Write-Host 'FIM=ok'
}
finally {
    if ($p -and -not $p.HasExited) { $p.Kill() }
    Get-ChildItem $Out -Filter 'stderr-*' | ForEach-Object { Get-Content $_.FullName | Select-Object -Last 8 | ForEach-Object { Write-Host "LOG| $_" } }
}
