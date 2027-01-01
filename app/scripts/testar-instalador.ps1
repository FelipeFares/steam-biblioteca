# Instala a 1.0.0, a última com o nome antigo, e atualiza para a versão recém-compilada, como o app
# faz. No fim só pode existir um app, com o nome novo. Mexe no Windows em que roda: é para o CI.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Este teste instala e remove o app. Rode só no CI.' }
$new = 'Minha Estante'; $old = 'Minha estante Steam'
$version = (Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
$bundle = 'src-tauri/target/release/bundle'
$from = 'https://github.com/FelipeFares/steam-biblioteca/releases/download/v1.0.0/Minha.estante.Steam_1.0.0_x64'
$tmp = Join-Path $env:RUNNER_TEMP 'instalador'; New-Item $tmp -ItemType Directory -Force | Out-Null
Invoke-WebRequest "$from-setup.exe" -OutFile "$tmp/velho.exe"
Invoke-WebRequest "${from}_pt-BR.msi" -OutFile "$tmp/velho.msi"
$exe = "$tmp\novo.exe"; Invoke-WebRequest 'https://github.com/FelipeFares/steam-biblioteca/releases/download/v1.2.0/Minha.Estante_1.2.0_x64-setup.exe' -OutFile $exe

$data = "$env:APPDATA\io.github.felipefares.estantesteam"; $marks = "$data\teste.txt"
New-Item $data -ItemType Directory -Force | Out-Null; Set-Content $marks 'fica'
$lnk = @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))
# Os textos das janelas de um processo: o que ele espera, quando não termina
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Janelas {
  delegate bool F(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(F f, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, F f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, StringBuilder s, uint f, uint t, out IntPtr r);
  static string One(IntPtr h) {
    var c = new StringBuilder(99); GetClassName(h, c, 99); var t = new StringBuilder(999); IntPtr r;
    var ok = SendMessageTimeout(h, 13, (IntPtr)999, t, 2, 500, out r) != IntPtr.Zero;
    return (IsWindowVisible(h) ? "visivel " : "oculta  ") + c + ": " + (ok ? t.ToString() : "(nao responde)");
  }
  public static List<string> Of(uint id) {
    var l = new List<string>();
    EnumWindows((h, x) => { uint p; GetWindowThreadProcessId(h, out p); if (p == id) { l.Add(One(h)); EnumChildWindows(h, (c, y) => { l.Add("    " + One(c)); return true; }, IntPtr.Zero); } return true; }, IntPtr.Zero);
    return l;
  }
}
'@
function Run($file, $arguments) {
  $p = Start-Process $file $arguments -PassThru
  $null = $p.Handle # sem isto o código de saída se perde
  if (-not $p.WaitForExit(90000)) {
    Write-Host "TRAVOU $file $arguments"
    [Janelas]::Of($p.Id) | Out-Host
    Get-CimInstance Win32_Process | Where-Object { $_.ParentProcessId -eq $p.Id -or $_.Name -like 'estante*' -or $_.Name -like '*uninst*' } | Format-List Name, ProcessId, ParentProcessId, CommandLine | Out-Host
    $p.Threads | Format-Table Id, ThreadState, WaitReason | Out-Host
    Get-ChildItem $oldDir, $newDir -ErrorAction Ignore | Format-Table Name, Length, LastWriteTime | Out-Host
    $p.Kill()
    throw "$file $arguments não terminou em 90 segundos"
  }
  if ($p.ExitCode) { throw "$file $arguments terminou com $($p.ExitCode)" }
}
function Check($what, $ok) { if ($ok) { "ok     $what" } else { "FALHOU $what"; $script:bad = $true } }
function Apps {
  Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction Ignore |
    Where-Object DisplayName -like 'Minha estante*'
}
function One($case) {
  $a = @(Apps)
  Check "${case}: só um app, com o nome e a versão novos" ($a.Count -eq 1 -and $a[0].DisplayName -ceq $new -and $a[0].DisplayVersion -eq $version)
  Check "${case}: os dados ficaram" (Test-Path $marks)
}
function Links($name) { @($lnk | Where-Object { Test-Path "$_\$name.lnk" }).Count }
function Remove($dir) {
  Start-Process "$dir\uninstall.exe" "/S _?=$dir" -Wait
  Remove-Item $dir -Recurse -Force
  Check 'desinstalar não deixa o app nem atalhos' (-not (Apps) -and -not (Links $new) -and (Test-Path $marks))
}
$oldDir = "$env:LOCALAPPDATA\$old"; $newDir = "$env:LOCALAPPDATA\$new"

# TEMPORÁRIO: repete o caso que trava às vezes
$hung = 0
foreach ($n in 1..3) {
  Run "$tmp/velho.exe" '/S'
  $t = Get-Date
  try { Run $exe '/P /UPDATE'; "volta $n`: $([int]((Get-Date) - $t).TotalMilliseconds) ms" } catch { "volta $n`: $_"; $hung++; if ($hung -ge 3) { break } }
  Start-Process "$oldDir\uninstall.exe" "/S _?=$oldDir" -Wait
  Remove-Item $oldDir -Recurse -Force -ErrorAction Ignore
  Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Minha*' -Recurse -ErrorAction Ignore
}
"travou $hung vezes"
if ($hung) { exit 1 } else { exit 0 }

foreach ($how in '/P /UPDATE', '/S /UPDATE', '/S') {
  Run "$tmp/velho.exe" '/S'
  Check "$how`: a 1.0.0 está instalada" (@(Apps).Count -eq 1 -and (Links $old) -eq 2)
  Run $exe $how
  One $how
  Check "$how`: na mesma pasta, sem criar outra" ((Get-Item "$oldDir\estante-steam.exe").VersionInfo.ProductVersion -like "$version*" -and -not (Test-Path $newDir))
  Check "$how`: os dois atalhos têm o nome novo" ((Links $new) -eq 2 -and (Links $old) -eq 0)
  $target = (New-Object -ComObject WScript.Shell).CreateShortcut("$($lnk[0])\$new.lnk").TargetPath
  Check "$how`: o atalho abre o app" (Test-Path $target)
  Run $exe $how # a próxima atualização encontra a pasta sozinha
  One "$how de novo"
  Check "$how de novo: na mesma pasta" (-not (Test-Path $newDir))
  Remove $oldDir
}

Run "$tmp/velho.exe" '/S'
$other = "$tmp\outra pasta"
Run $exe "/S /D=$other"
One 'outra pasta'
Check 'outra pasta: o app antigo saiu' ((Test-Path "$other\estante-steam.exe") -and -not (Test-Path $oldDir))
Remove $other

Run $exe '/S'
One 'do zero'
Check 'do zero: na pasta com o nome novo' (Test-Path "$newDir\estante-steam.exe")
Remove $newDir

Run msiexec "/i `"$tmp\velho.msi`" /qn"
Check 'msi: a 1.0.0 está instalada' (@(Apps).Count -eq 1)
Run msiexec "/i `"$msi`" /qn"
One 'msi'
Run msiexec "/x `"$msi`" /qn"
Check 'msi: desinstalar não deixa o app' (-not (Apps))
Remove-Item $marks
if ($bad) { exit 1 }
