# Package the same files as the portable ZIP. Test only on a fresh CI runner.
param(
    [Parameter(Mandatory)][string]$Version,
    [switch]$SmokeTest
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid version' }
$workspace = (Resolve-Path "$PSScriptRoot\..").Path
$packages = "$workspace\target\packages"
$stage = "$workspace\target\installer-$([guid]::NewGuid())"
$setup = "$packages\Collector-Setup.exe"
$list = "$stage\uninstall.nsh"
$source = "$stage\app"
Expand-Archive -LiteralPath "$packages\Collector-Windows-x64.zip" -DestinationPath $source
$files = @(Get-ChildItem -LiteralPath $source -File -Recurse)
$remove = foreach ($file in $files) {
    $relative = [IO.Path]::GetRelativePath($source, $file.FullName)
    if ($relative -notmatch '^[a-zA-Z0-9._ \\-]+$') { throw "Unexpected path $relative" }
    'Delete "$INSTDIR\' + $relative + '"'
}
$dirs = Get-ChildItem -LiteralPath $source -Directory -Recurse | Sort-Object -Descending FullName
$remove += foreach ($dir in $dirs) {
    'RMDir "$INSTDIR\' + [IO.Path]::GetRelativePath($source, $dir.FullName) + '"'
}
$remove | Set-Content -LiteralPath $list -Encoding utf8BOM

$compiler = (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source
if (!$compiler) { $compiler = "${env:ProgramFiles(x86)}\NSIS\makensis.exe" }
& $compiler /V2 /INPUTCHARSET UTF8 "/DVERSION=$Version" "/DOUTPUT=$setup" "/DSTAGE=$source" "/DFILELIST=$list" "/DICON=$workspace\assets\icon.ico" "$PSScriptRoot\collector.nsi"
if ($LASTEXITCODE -ne 0 -or !(Test-Path $setup)) { throw 'NSIS failed to build the installer' }
if (!$SmokeTest) { return }
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'The installation test requires a GitHub-hosted runner'
}

$base = Join-Path $env:LOCALAPPDATA 'sk.ggxc3.collector'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Collector.lnk'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\sk.ggxc3.collector'
foreach ($path in @($base, $link, $key)) {
    if (Test-Path -LiteralPath $path) { throw "Test requires an empty profile: $path" }
}
$install = Start-Process -FilePath $setup -ArgumentList '/S' -Wait -PassThru
if ($install.ExitCode -ne 0) { throw 'Silent setup failed' }
foreach ($file in $files) {
    $dest = Join-Path $base ([IO.Path]::GetRelativePath($source, $file.FullName))
    if ((Get-FileHash $dest).Hash -ne (Get-FileHash $file.FullName).Hash) { throw "Incorrect file $dest" }
}
if (!(Test-Path -LiteralPath $link)) { throw 'Missing Start Menu shortcut' }
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
if ($shortcut.TargetPath -ne "$base\Collector.exe") { throw 'Wrong shortcut target' }
if ((Get-ItemProperty $key).DisplayVersion -ne $Version) { throw 'Wrong installed version' }
Write-Host "Verified Collector $Version, $($files.Count) files and Start Menu shortcut."
New-Item -ItemType Directory -Path "$base\installed" | Out-Null
Set-Content "$base\installed\user-test.txt" 'keep'
$uninstall = Start-Process -FilePath "$base\Uninstall.exe" -ArgumentList '/S' -Wait -PassThru
if ($uninstall.ExitCode -ne 0) { throw 'Uninstall failed' }
foreach ($path in @("$base\Collector.exe", "$base\Tools", $link, $key)) {
    if (Test-Path -LiteralPath $path) { throw "Left behind $path" }
}
if ((Get-Content "$base\installed\user-test.txt") -ne 'keep') { throw 'Uninstall removed user files' }
Write-Host 'Verified uninstall and preservation of user data.'
