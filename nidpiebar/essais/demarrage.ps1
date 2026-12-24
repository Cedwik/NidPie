# Démarrage lent (comme à l'ouverture de Windows) : le bandeau ne doit jamais apparaître blanc,
# et doit revenir exactement où il avait été laissé, sans que sa position enregistrée change.
param([string]$Exe = "nidpiebar\target\release\nidpiebar.exe")
$ErrorActionPreference = "Stop"
Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class D {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
  [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc, int x, int y);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int s);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  // état du bandeau : "" si rien de visible, sinon "x y largeur hauteur blancs/points"
  public static string Etat(uint pid) {
    string res = "";
    EnumWindows((h, p) => {
      uint q; GetWindowThreadProcessId(h, out q); if (q != pid || !IsWindowVisible(h)) return true;
      int cache; if (DwmGetWindowAttribute(h, 14, out cache, 4) == 0 && cache != 0) return true;
      RECT r; GetWindowRect(h, out r); if (r.R - r.L < 20 || r.B - r.T < 5) return true;
      IntPtr dc = GetDC(IntPtr.Zero); int blancs = 0, n = 0;
      for (int i = 1; i < 12; i++) foreach (int dy in new[] { 2, (r.B - r.T) - 3 }) {
        uint c = GetPixel(dc, r.L + (r.R - r.L) * i / 12, r.T + dy); if (c == 0xFFFFFFFF) continue; n++;
        if ((c & 255) > 200 && ((c >> 8) & 255) > 200 && ((c >> 16) & 255) > 200) blancs++;
      }
      ReleaseDC(IntPtr.Zero, dc);
      res = r.L + " " + r.T + " " + (r.R - r.L) + " " + (r.B - r.T) + " " + blancs + "/" + n; return false;
    }, IntPtr.Zero);
    return res;
  }
}
"@
$cfg = Join-Path $env:RUNNER_TEMP "npb-dem"
$env:NIDPIEBAR_CONFIG_DIR = $cfg; $env:NIDPIEBAR_DEMO = "1"; $env:NIDPIEBAR_NOTRAY = "1"
$echecs = 0; $X = 210; $Y = 160
foreach ($charge in 0, 12, 24) {
  Remove-Item -Recurse -Force $cfg -ErrorAction SilentlyContinue; New-Item -ItemType Directory -Force $cfg | Out-Null
  [IO.File]::WriteAllText("$cfg\config.json", "{`"server_url`":`"http://192.168.1.2:8420`",`"code`":`"`",`"bar_visible`":true,`"bar_pos`":[$X.0,$Y.0]}")
  $occupe = @(); for ($i = 0; $i -lt $charge; $i++) { $occupe += Start-Process pwsh -ArgumentList '-NoProfile', '-Command', 'while($true){}' -WindowStyle Hidden -PassThru }
  if ($charge) { Start-Sleep 4 }
  $p = Start-Process $Exe -PassThru; if ($charge) { $p.PriorityClass = "BelowNormal" }
  $t = [Diagnostics.Stopwatch]::StartNew(); $avant = ""; $suite = @(); $blanc = 0; $vues = 0; $premiere = $null
  while ($t.Elapsed.TotalSeconds -lt $(if ($charge) { 25 } else { 8 })) {
    $e = [D]::Etat([uint32]$p.Id)
    if ($e) { $vues++; $a = $e.Split(" "); $b = $a[4].Split("/"); if ([int]$b[1] -gt 0 -and [int]$b[0] * 2 -gt [int]$b[1]) { $blanc++ }
      if (-not $premiere) { $premiere = "$($a[0]),$($a[1])" } }
    if ($e -ne $avant) { $suite += ("{0:N2}s[{1}]" -f $t.Elapsed.TotalSeconds, $e); $avant = $e }
  }
  Stop-Process $p -Force; $occupe | Stop-Process -Force -ErrorAction SilentlyContinue
  $fin = $avant.Split(" "); $c = Get-Content "$cfg\config.json" -Raw | ConvertFrom-Json
  $enr = if ($c.bar_px) { $c.bar_px -join "," } else { $c.bar_pos -join "," }
  $pbs = @()
  if (-not $vues) { $pbs += "jamais visible" }
  if ($blanc) { $pbs += "vu blanc $blanc fois sur $vues" }
  if ($premiere -ne "$X,$Y") { $pbs += "apparu en $premiere" }
  if ("$($fin[0]),$($fin[1])" -ne "$X,$Y") { $pbs += "fini en $($fin[0]),$($fin[1])" }
  if ($enr -ne "$X,$Y") { $pbs += "position enregistrée devenue $enr" }
  if ($pbs) { $echecs++; Write-Host "  ECHEC  charge $charge : $($pbs -join ' ; ')" } else { Write-Host "  OK     charge $charge : à sa place, jamais blanc" }
  Write-Host "         $(($suite | Select-Object -First 7) -join ' ')"
  Start-Sleep 1
}
# bandeau masqué par la personne : il ne doit pas se montrer au démarrage
[IO.File]::WriteAllText("$cfg\config.json", '{"server_url":"http://192.168.1.2:8420","code":"","bar_visible":false}')
$p = Start-Process $Exe -PassThru; $t = [Diagnostics.Stopwatch]::StartNew(); $vu = 0
while ($t.Elapsed.TotalSeconds -lt 6) { if ([D]::Etat([uint32]$p.Id)) { $vu++ } }
Stop-Process $p -Force
if ($vu) { $echecs++; Write-Host "  ECHEC  bandeau masqué mais vu $vu fois" } else { Write-Host "  OK     bandeau masqué : reste masqué au démarrage" }
if ($echecs) { exit 1 }
