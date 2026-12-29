# Install or update the extracted Zword-CN Windows x64 bundle for this user.
# Verify the archive against the published SHA256SUMS before extracting it.
[CmdletBinding()]
param([switch]$NoShortcuts, [switch]$CheckOnly)
$ErrorActionPreference = 'Stop'
$version = '5.1.0'
$programs = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs'
$current = Join-Path $programs 'Zword-CN'
$exe = Join-Path $current 'zword-gui.exe'
$links = @(
    (Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Zword-CN.lnk')
    (Join-Path ([Environment]::GetFolderPath('Programs')) 'Zword-CN.lnk')
)
function Test-ZwordBundle([string]$Directory) {
    $gui = Join-Path $Directory 'zword-gui.exe'
    $guiVersion = (Get-Item -LiteralPath $gui).VersionInfo.ProductVersion
    if ($guiVersion -ne $version) { throw "Unexpected GUI version $guiVersion" }
    $expected = @{
        'zword.exe' = '0c302f04abba7929da90f4e63d8788fde19b3dcdc54ef9615d955aa617f3364f'
        'zword-mcp.exe' = '0eaaa0a3379e5baab9a78d62dfb33781d5d794d1f7c62c4cba4f1160b8d8936b'
    }
    foreach ($name in $expected.Keys) {
        $actual = (Get-FileHash -LiteralPath (Join-Path $Directory $name) -Algorithm SHA256).Hash
        if ($actual -ne $expected[$name]) { throw "Invalid engine file: $name" }
    }
    $hash = (Get-FileHash -LiteralPath $gui -Algorithm SHA256).Hash
    if (!(Select-String -LiteralPath (Join-Path $Directory 'THIRD-PARTY-NOTICES.txt') -SimpleMatch -Pattern $hash -Quiet)) {
        throw 'GUI digest does not match the inventory'
    }
}
Test-ZwordBundle $PSScriptRoot
if ($CheckOnly) { Write-Output "Verified Zword-CN $version"; return }
if ($PSScriptRoot -eq $current -or $PSScriptRoot.StartsWith($current + '\',[StringComparison]::OrdinalIgnoreCase)) {
    throw 'Run the installer from a separate extracted bundle.'
}
if (Test-Path -LiteralPath $current) {
    $item = Get-Item -LiteralPath $current -Force
    if (!$item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        !(Test-Path -LiteralPath $exe -PathType Leaf) -or
        (Get-Item -LiteralPath $exe).VersionInfo.ProductName -notlike 'Zword-CN *') {
        throw "Unrecognized installation: $current"
    }
    if (Get-Process -Name zword-gui -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) {
        throw 'Save changes and exit Zword-CN before upgrading.'
    }
}
$suffix = [guid]::NewGuid().ToString('N')
$backup = Join-Path $programs "Zword-CN.backup-$suffix"
$stage = Join-Path $programs "Zword-CN.stage-$suffix"
New-Item -ItemType Directory -Path $stage | Out-Null
foreach ($name in @('zword-gui.exe','zword-mcp.exe','zword.exe','LICENSE','NOTICES.md','THIRD-PARTY-NOTICES.txt',
    'fonts','engine-notices','DEPENDENCIES.tsv','COPYRIGHT-library.html','CODEX.md','MCP.md','QUICKSTART.md','RELEASE.md','UPSTREAM.md','Install-Zword-CN.ps1')) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $stage -Recurse
}
Test-ZwordBundle $stage
function Move-ZwordDirectory([string]$From, [string]$To) {
    foreach ($value in @($From,$To)) {
        $root = [IO.Path]::GetFullPath($value)
        if ([IO.Path]::GetDirectoryName($root) -ne [IO.Path]::GetFullPath($programs) -or
            [IO.Path]::GetFileName($root) -notmatch '^Zword-CN(\.(stage|backup)-[a-f0-9]{32})?$') {throw 'Invalid installation path'}
    }
    for ($retry = 0; $retry -lt 12; $retry++) {
        if (Test-Path -LiteralPath $To) {throw "Destination exists: $To"}
        try {
            [IO.Directory]::Move($From,$To)
            return
        } catch {
            if ($retry -eq 11 -or ($_.Exception.GetBaseException().HResult -band 65535) -notin 5,32,33) {throw}
            Start-Sleep -Milliseconds ([Math]::Min(1000, [int](50 * [Math]::Pow(2, $retry))))
        }
    }
}
$swapped = $false
try {
    if (Test-Path -LiteralPath $current) {
        Move-ZwordDirectory $current $backup
        Write-Output "Retained previous version: $backup"
    }
    Move-ZwordDirectory $stage $current
    $swapped = $true
    Test-ZwordBundle $current
} catch {
    if ($swapped) { Move-ZwordDirectory $current $stage }
    if ((Test-Path -LiteralPath $backup) -and !(Test-Path -LiteralPath $current)) {
        Move-ZwordDirectory $backup $current
    }
    throw
}
if (!$NoShortcuts) {
    $shell = New-Object -ComObject WScript.Shell
    foreach ($path in $links) {
        $shortcut = $shell.CreateShortcut($path)
        if ((Test-Path -LiteralPath $path) -and $shortcut.TargetPath -ne $exe) {
            Write-Warning "Unrelated shortcut left untouched: $path"
            continue
        }
        $shortcut.TargetPath = $exe
        $shortcut.WorkingDirectory = $current
        $shortcut.IconLocation = "$exe,0"
        $shortcut.Description = "Zword-CN $version"
        $shortcut.Save()
    }
}
Write-Output "Installed Zword-CN $version at $current"
