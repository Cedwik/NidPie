# Essai du vrai bandeau sous Windows (machine de fabrication GitHub) :
# apparition, taille qui suit le réglage, déplacement à la souris, double-clic qui ouvre les réglages au premier plan.
# Données d'exemple (option « essai »), aucune connexion réseau.
param([string]$Exe = "nidpiebar\target\release\nidpiebar.exe", [string]$Sortie = "essai-bandeau")
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  public static List<IntPtr> Of(uint pid) {
    var l = new List<IntPtr>();
    EnumWindows((h, p) => { uint q; GetWindowThreadProcessId(h, out q); if (q == pid && IsWindowVisible(h)) l.Add(h); return true; }, IntPtr.Zero);
    return l;
  }
}
"@
New-Item -ItemType Directory -Force $Sortie | Out-Null
$cfg = Join-Path $env:RUNNER_TEMP "npb-essai"
if (-not $env:RUNNER_TEMP) { $cfg = Join-Path $env:TEMP "npb-essai" }
Remove-Item -Recurse -Force $cfg -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $cfg | Out-Null
[IO.File]::WriteAllText("$cfg\config.json", '{"server_url":"http://192.168.1.2:8420","code":"","bar_visible":true}')
$env:NIDPIEBAR_CONFIG_DIR = $cfg; $env:NIDPIEBAR_DEMO = "1"; $env:NIDPIEBAR_NOTRAY = "1"

function Photo($nom) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save((Join-Path $Sortie "$nom.png")); $bmp.Dispose()
}
function Fenetres($p) {
  $r = @()
  foreach ($h in [W]::Of([uint32]$p.Id)) { $q = New-Object W+RECT; [void][W]::GetWindowRect($h, [ref]$q)
    $r += [pscustomobject]@{ H = $h; X = $q.L; Y = $q.T; L = $q.R - $q.L; Ht = $q.B - $q.T } }
  return $r
}
function Bandeau($p) { Fenetres $p | Where-Object { $_.Ht -lt 120 -and $_.L -gt 20 } | Select-Object -First 1 }
function Reglages($p) { Fenetres $p | Where-Object { $_.Ht -ge 300 } | Select-Object -First 1 }
$echecs = @()
function Verifie($ok, $texte) { if ($ok) { Write-Host "  OK     $texte" } else { Write-Host "  ECHEC  $texte"; $script:echecs += $texte } }

$p = Start-Process -FilePath $Exe -PassThru
try {
  # --- apparition : une photo très tôt (rectangle blanc ?), puis le bandeau en place
  Start-Sleep -Milliseconds 400; Photo "1-depart-0.4s"
  Start-Sleep -Milliseconds 600; Photo "2-depart-1s"
  Start-Sleep -Seconds 5
  $b = Bandeau $p; Photo "3-compact"
  Verifie ($null -ne $b) "le bandeau est visible"
  Verifie ($null -eq (Reglages $p)) "la fenêtre des réglages est fermée au départ"
  if ($null -eq $b) { throw "pas de bandeau" }
  Write-Host ("  bandeau compact : {0} x {1} en ({2}, {3})" -f $b.L, $b.Ht, $b.X, $b.Y)
  $compact = $b

  # --- mémoire (sans carte graphique ici : le pilote du PC s'y ajoute)
  $p.Refresh()
  $propre = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate / 1MB
  $reserve = $p.PrivateMemorySize64 / 1MB
  Write-Host ("  mémoire : {0:N0} Mo propres, {1:N0} Mo réservés" -f $propre, $reserve)
  Verifie ($propre -lt 40 -and $reserve -lt 150) "la mémoire reste contenue"

  # --- la taille de la fenêtre suit le réglage
  [IO.File]::WriteAllText("$cfg\taille.txt", "grand"); Start-Sleep -Seconds 4
  $g = Bandeau $p; Photo "4-grand"
  Write-Host ("  bandeau grand   : {0} x {1}" -f $g.L, $g.Ht)
  Verifie ($g.L -gt $compact.L + 30) "grand est plus long que compact"
  Verifie ($g.Ht -gt $compact.Ht) "grand est plus haut que compact"
  [IO.File]::WriteAllText("$cfg\taille.txt", "compact"); Start-Sleep -Seconds 4
  $c2 = Bandeau $p
  Write-Host ("  retour compact  : {0} x {1}" -f $c2.L, $c2.Ht)
  Verifie ([math]::Abs($c2.L - $compact.L) -le 3) "le retour à compact rétrécit la fenêtre"
  Verifie ($compact.Ht -le 30) "le bandeau compact fait 30 px de haut au plus"

  # --- déplacement à la souris
  $x = $c2.X + 40; $y = $c2.Y + [int]($c2.Ht / 2)
  [void][W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300
  [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150
  for ($i = 1; $i -le 20; $i++) { [void][W]::SetCursorPos($x - 15 * $i, $y - 8 * $i); Start-Sleep -Milliseconds 40 }
  Start-Sleep -Milliseconds 200; [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Seconds 1
  $d = Bandeau $p; Photo "5-deplace"
  Write-Host ("  après glisser   : ({0}, {1}) au lieu de ({2}, {3})" -f $d.X, $d.Y, $c2.X, $c2.Y)
  Verifie (($c2.X - $d.X) -gt 150 -and ($c2.Y - $d.Y) -gt 80) "le bandeau suit la souris"

  # --- la place choisie est retenue après un redémarrage
  Stop-Process -Id $p.Id -Force; Start-Sleep -Seconds 1
  $p = Start-Process -FilePath $Exe -PassThru; Start-Sleep -Seconds 5
  $d2 = Bandeau $p
  Write-Host ("  après relance   : ({0}, {1})" -f $d2.X, $d2.Y)
  Verifie ($d2 -and $d2.X -eq $d.X -and $d2.Y -eq $d.Y) "relancé, le bandeau revient où il a été laissé"

  # --- double-clic : la fenêtre des réglages s'ouvre, au premier plan
  $x = $d.X + 40; $y = $d.Y + [int]($d.Ht / 2)
  [void][W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300
  foreach ($n in 1..2) { [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 90 }
  Start-Sleep -Seconds 3
  $r = Reglages $p; Photo "6-reglages"
  Verifie ($null -ne $r) "le double-clic ouvre la fenêtre des réglages"
  if ($r) {
    Write-Host ("  réglages : {0} x {1}" -f $r.L, $r.Ht)
    Verifie ([W]::GetForegroundWindow() -eq $r.H) "la fenêtre des réglages est au premier plan"
    # une autre fenêtre passe devant, puis nouveau double-clic sur le bandeau : les réglages reviennent devant
    $bloc = Start-Process notepad -PassThru; Start-Sleep -Seconds 2
    [void][W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300
    foreach ($n in 1..2) { [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 90 }
    Start-Sleep -Seconds 2; Photo "7-reglages-devant"
    Verifie ([W]::GetForegroundWindow() -eq $r.H) "un nouveau double-clic ramène les réglages devant une autre fenêtre"
    Stop-Process -Id $bloc.Id -Force -ErrorAction SilentlyContinue
  }
} finally {
  if (Test-Path "$cfg\journal.txt") { Write-Host "  journal :"; Get-Content "$cfg\journal.txt" | ForEach-Object { Write-Host "    $_" } }
  Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
}
if ($echecs.Count) { Write-Host "`n$($echecs.Count) échec(s)"; exit 1 }
Write-Host "`nTout est bon."
