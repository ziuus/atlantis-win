param(
    [Parameter(Mandatory = $true)]
    [string]$Executable
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$exePath = (Resolve-Path -LiteralPath $Executable).Path
$fixtureRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("atlantis-cli-fixture-" + [Guid]::NewGuid().ToString('N'))
[System.IO.Directory]::CreateDirectory($fixtureRoot) | Out-Null
$utf8 = [System.Text.UTF8Encoding]::new($false)

function Assert-That([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw $Message }
}

function Invoke-FixtureCli {
    param([string]$AppDataRoot, [string[]]$ArgsList)
    $psi = [System.Diagnostics.ProcessStartInfo]::new()
    $psi.FileName = $exePath
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.Environment.Clear()
    $psi.Environment['LOCALAPPDATA'] = $AppDataRoot
    $psi.Environment['HOME'] = $fixtureRoot
    if ($env:SystemRoot) { $psi.Environment['SystemRoot'] = $env:SystemRoot }
    foreach ($arg in $ArgsList) { $psi.ArgumentList.Add($arg) }
    $process = [System.Diagnostics.Process]::Start($psi)
    try {
        $outTask = $process.StandardOutput.ReadToEndAsync()
        $errTask = $process.StandardError.ReadToEndAsync()
        if (-not $process.WaitForExit(15000)) {
            $process.Kill($true)
            throw "Fixture CLI timed out: $ArgsList"
        }
        return [PSCustomObject]@{
            Code = $process.ExitCode
            Out = $outTask.Result
            Err = $errTask.Result
        }
    } finally {
        $process.Dispose()
    }
}

function New-FixtureConfig {
    param([string]$Name, [string]$Contents)
    $profilePath = Join-Path $fixtureRoot $Name
    $dir = Join-Path $profilePath 'atlantis'
    [System.IO.Directory]::CreateDirectory($dir) | Out-Null
    $file = Join-Path $dir 'config.json'
    [System.IO.File]::WriteAllText($file, $Contents, $utf8)
    return [PSCustomObject]@{ Home = $profilePath; File = $file; Dir = $dir }
}

function Bytes([string]$Path) {
    return [Convert]::ToBase64String([System.IO.File]::ReadAllBytes($Path))
}

try {
    # Actual compiled CLI; the only persistent files are synthetic LOCALAPPDATA.
    $fresh = Join-Path $fixtureRoot 'first run'
    $r = Invoke-FixtureCli -AppDataRoot $fresh -ArgsList @('theme', 'dark')
    Assert-That ($r.Code -eq 0) "First-run theme failed: $($r.Err)"
    $freshFile = Join-Path (Join-Path $fresh 'atlantis') 'config.json'
    Assert-That ((Get-Content -LiteralPath $freshFile -Raw | ConvertFrom-Json).theme_mode -eq 1) 'First-run theme was not persisted'
    $r = Invoke-FixtureCli -AppDataRoot $fresh -ArgsList @('status')
    Assert-That ($r.Code -eq 0) "Status after restart failed: $($r.Err)"
    Write-Host 'PASS first-run creation and restart'

    $valid = New-FixtureConfig -Name 'existing config' -Contents '{"future":{"custom":"preserve"},"dock":{"other":77}}'
    foreach ($command in @(@('theme', 'light'), @('style', 'frost'), @('dock-icons', 'glass'), @('eco', 'on'))) {
        $r = Invoke-FixtureCli -AppDataRoot $valid.Home -ArgsList $command
        Assert-That ($r.Code -eq 0) "Configuration update failed: $($r.Err)"
    }
    $data = Get-Content -LiteralPath $valid.File -Raw | ConvertFrom-Json
    Assert-That ($data.future.custom -eq 'preserve' -and $data.dock.other -eq 77) 'Unrelated configuration was lost'
    Assert-That ($data.theme_mode -eq 2 -and $data.style_mode -eq 1 -and $data.dock.icon_style -eq 'glass' -and $data.power_save) 'Expected choices not persisted'
    Write-Host 'PASS successive updates preserve unrelated keys'

    $bad = New-FixtureConfig -Name 'malformed' -Contents '{malformed original synthetic bytes'
    $before = Bytes $bad.File
    foreach ($command in @(@('status'), @('theme','dark'), @('style','solid'), @('eco','on'), @('layout','unified'), @('sub-glass','flat'), @('edges','middle'), @('dock-icons','glass'), @('hover','off'), @('launcher-descriptions','on'), @('launcher-details','off'))) {
        $r = Invoke-FixtureCli -AppDataRoot $bad.Home -ArgsList $command
        Assert-That ($r.Code -ne 0) "Malformed input was reported as successful: $command"
        Assert-That ((Bytes $bad.File) -eq $before) "Malformed input was overwritten: $command"
        Assert-That ($r.Err -match 'Could not read configuration') "Missing failure diagnostic: $command"
    }
    Write-Host 'PASS malformed configuration remains byte-identical across all CLI mutators'

    $nonobject = New-FixtureConfig -Name 'nonobject' -Contents '["synthetic","array"]'
    $before = Bytes $nonobject.File
    $r = Invoke-FixtureCli -AppDataRoot $nonobject.Home -ArgsList @('style','frost')
    Assert-That ($r.Code -ne 0 -and (Bytes $nonobject.File) -eq $before) 'Non-object config was accepted or overwritten'
    $dock = New-FixtureConfig -Name 'invalid-dock' -Contents '{"dock":"synthetic-invalid","retain":true}'
    $before = Bytes $dock.File
    $r = Invoke-FixtureCli -AppDataRoot $dock.Home -ArgsList @('dock-icons','glass')
    Assert-That ($r.Code -ne 0 -and (Bytes $dock.File) -eq $before) 'Invalid nested dock config accepted or overwritten'
    Write-Host 'PASS invalid root and nested dock types are preserved'

    $locked = New-FixtureConfig -Name 'locked file' -Contents '{"theme_mode":0,"retain":"unchanged"}'
    $before = Bytes $locked.File
    # Allow the CLI to read this file but deliberately deny replace/delete
    # sharing. This is a Windows-specific real write failure inside the fixture.
    $handle = [System.IO.File]::Open($locked.File, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::Read)
    try {
        $r = Invoke-FixtureCli -AppDataRoot $locked.Home -ArgsList @('theme','dark')
        Assert-That ($r.Code -ne 0) 'Failed write reported success'
        Assert-That ($r.Err -match 'Could not save configuration') "Expected save failure diagnostic: $($r.Err)"
    } finally {
        $handle.Dispose()
    }
    Assert-That ((Bytes $locked.File) -eq $before) 'Original file changed after denied replacement'
    Assert-That (@(Get-ChildItem -LiteralPath $locked.Dir -Filter '.config.json.*.tmp' -Force).Count -eq 0) 'Temporary file leaked after save failure'
    $r = Invoke-FixtureCli -AppDataRoot $locked.Home -ArgsList @('theme','dark')
    Assert-That ($r.Code -eq 0) "Retry after releasing fixture lock failed: $($r.Err)"
    Assert-That ((Get-Content -LiteralPath $locked.File -Raw | ConvertFrom-Json).retain -eq 'unchanged') 'Retry lost unrelated key'
    Write-Host 'PASS denied write keeps original bytes and allows retry'

    Write-Host 'All 5 compiled Windows CLI configuration workflows passed.'
} finally {
    Remove-Item -LiteralPath $fixtureRoot -Recurse -Force
}
