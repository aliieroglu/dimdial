# Copies DimDial to its permanent place and adds it to the Start menu. No admin rights needed.
# DimDial'ı kalıcı yerine kopyalar ve Başlat menüsüne ekler. Yönetici izni gerekmez.
$ErrorActionPreference = 'Stop'
$tr = (Get-UICulture).Name -like 'tr*'
$hedef = Join-Path $env:LOCALAPPDATA 'Programs\DimDial'
$exe = Join-Path $hedef 'DimDial.exe'
$menu = [Environment]::GetFolderPath('Programs')
# İndirilen paketteki program, yoksa kaynak koddan derlenen.
$kaynak = 'DimDial.exe', 'target\release\dimdial.exe' | ForEach-Object { Join-Path $PSScriptRoot $_ } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $kaynak) { Write-Host $(if ($tr) { 'DimDial.exe bulunamadı.' } else { 'DimDial.exe was not found.' }); exit 1 }

if (Get-Process DimDial -ErrorAction SilentlyContinue) {
    Write-Host $(if ($tr) { 'DimDial açık. Önce simgesine sağ tıklayıp Çıkış de, sonra tekrar çalıştır.' } else { 'DimDial is running. Right-click its icon, choose Exit, then run this again.' })
    exit 1
}
New-Item -ItemType Directory -Force $hedef | Out-Null
Copy-Item $kaynak $exe -Force

$k = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $menu 'DimDial.lnk'))
$k.TargetPath = $exe
$k.WorkingDirectory = $hedef
$k.IconLocation = "$exe,0"
$k.Save()
Write-Host "$(if ($tr) { 'Kuruldu' } else { 'Installed' }): $exe"
