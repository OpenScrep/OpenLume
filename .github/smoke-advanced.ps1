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

$p = Start-Process -FilePath $Exe -PassThru -WindowStyle Normal -RedirectStandardError "$Out\stderr.txt"
try {
    $limite = (Get-Date).AddSeconds(60)
    do {
        Start-Sleep -Seconds 1; $p.Refresh()
        if ($p.HasExited) { throw "o processo saiu sozinho (código $($p.ExitCode))" }
    } until (([W]::Titulos([uint32]$p.Id) -contains 'OpenLume') -or (Get-Date) -gt $limite)
    Start-Sleep -Seconds 8; $p.Refresh()
    [W]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
    Start-Sleep -Seconds 2
    Captura '1-principal'
    $n = 1
    foreach ($c in ($Cliques -split ';' | Where-Object { $_ })) {
        $x, $y = $c -split ',' | ForEach-Object { [int]$_ }
        [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 500
        [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
        [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Seconds 4
        $n++; Captura "$n-clique-$x-$y"
        $p.Refresh(); if ($p.HasExited) { throw "o processo caiu depois do clique (código $($p.ExitCode))" }
    }
    if ([W]::Titulos([uint32]$p.Id) -contains 'Advanced Output') { Write-Host 'ADVANCED_OUTPUT=aberto' }
    else { Write-Host 'ADVANCED_OUTPUT=nao_aberto' }
}
finally {
    if (-not $p.HasExited) { $p.Kill() }
}
