#requires -Version 5.1
<#
.SYNOPSIS
  Luminex Optimizer verification gate. Run from the repository root.
  Exit code 0 = every check passed. Non-zero = at least one check failed.

.PARAMETER Quick
  Skips supply-chain audits (cargo audit / cargo deny / npm audit). For inner-loop use only;
  the full gate (no -Quick) is required before a slice may be reported READY.
#>
param([switch]$Quick)

$ErrorActionPreference = 'Continue'
$script:failed  = New-Object System.Collections.Generic.List[string]
$script:skipped = New-Object System.Collections.Generic.List[string]
$script:passed  = New-Object System.Collections.Generic.List[string]

function Invoke-Step {
    param([string]$Name, [scriptblock]$Body)
    Write-Host ""
    Write-Host "=== $Name ===" -ForegroundColor Cyan
    $global:LASTEXITCODE = 0
    try {
        & $Body
        $code = $global:LASTEXITCODE
    } catch {
        Write-Host $_.Exception.Message -ForegroundColor Red
        $code = 1
    }
    if ($code -ne 0) {
        $script:failed.Add($Name)
        Write-Host "FAILED: $Name (exit $code)" -ForegroundColor Red
    } else {
        $script:passed.Add($Name)
        Write-Host "OK: $Name" -ForegroundColor Green
    }
}

function Test-Tool {
    param([string]$Command)
    return [bool](Get-Command $Command -ErrorAction SilentlyContinue)
}

function Get-NpmScripts {
    if (-not (Test-Path package.json)) { return @() }
    $pkg = Get-Content package.json -Raw | ConvertFrom-Json
    if ($null -eq $pkg.scripts) { return @() }
    return @($pkg.scripts.PSObject.Properties.Name)
}

$hasCargo = Test-Path Cargo.toml
$hasNode  = Test-Path package.json
$npmScripts = Get-NpmScripts

# ---------------------------------------------------------------- Rust
if ($hasCargo) {
    Invoke-Step 'cargo fmt --check'      { cargo fmt --all -- --check }
    Invoke-Step 'cargo clippy -D warnings' { cargo clippy --workspace --all-targets -- -D warnings }
    Invoke-Step 'cargo test'             { cargo test --workspace }

    if (-not $Quick) {
        Invoke-Step 'cargo audit' {
            if (Test-Tool 'cargo-audit') { cargo audit }
            else { Write-Host 'cargo-audit missing: cargo install cargo-audit --locked'; $global:LASTEXITCODE = 1 }
        }
        Invoke-Step 'cargo deny' {
            if (Test-Tool 'cargo-deny') { cargo deny check }
            else { Write-Host 'cargo-deny missing: cargo install cargo-deny --locked'; $global:LASTEXITCODE = 1 }
        }
    } else { $script:skipped.Add('cargo audit / cargo deny (-Quick)') }
} else {
    Write-Host 'No Cargo.toml found - Rust checks skipped (expected only before S00 scaffolding).' -ForegroundColor Yellow
    $script:skipped.Add('Rust checks (no Cargo.toml)')
}

# ---------------------------------------------------------------- Frontend
if ($hasNode) {
    Invoke-Step 'tsc --noEmit' { npx --no-install tsc --noEmit }

    if ($npmScripts -contains 'lint') { Invoke-Step 'eslint (npm run lint)' { npm run lint --silent } }
    else { Invoke-Step 'eslint (npm run lint)' { Write-Host "Missing 'lint' script in package.json"; $global:LASTEXITCODE = 1 } }

    if ($npmScripts -contains 'test') { Invoke-Step 'vitest (npm test)' { npm test --silent -- --run } }
    else { Invoke-Step 'vitest (npm test)' { Write-Host "Missing 'test' script in package.json"; $global:LASTEXITCODE = 1 } }

    if (-not $Quick) {
        Invoke-Step 'npm audit (high+)' { npm audit --audit-level=high }
    } else { $script:skipped.Add('npm audit (-Quick)') }
} else {
    Write-Host 'No package.json found - frontend checks skipped (expected only before S00 scaffolding).' -ForegroundColor Yellow
    $script:skipped.Add('Frontend checks (no package.json)')
}

# ---------------------------------------------------------------- Forbidden patterns
Invoke-Step 'forbidden patterns' {
    $problems = New-Object System.Collections.Generic.List[string]

    # 1) `unsafe` anywhere except luminex-platform
    $rsRoots = @('src-tauri', 'crates') | Where-Object { Test-Path $_ }
    foreach ($root in $rsRoots) {
        Get-ChildItem -Path $root -Recurse -Filter *.rs -File -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -notmatch '[\\/](target|luminex-platform)[\\/]' } |
            Select-String -Pattern '\bunsafe\b' |
            ForEach-Object { $problems.Add("unsafe outside luminex-platform: $($_.Path):$($_.LineNumber)") }

        # 2) unfinished-code markers in Rust
        Get-ChildItem -Path $root -Recurse -Filter *.rs -File -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -notmatch '[\\/]target[\\/]' } |
            Select-String -Pattern '\btodo!\s*\(|\bunimplemented!\s*\(|\bdbg!\s*\(|//\s*(TODO|FIXME|HACK)\b' |
            ForEach-Object { $problems.Add("unfinished marker: $($_.Path):$($_.LineNumber)") }

        # 3) unbounded channels
        Get-ChildItem -Path $root -Recurse -Filter *.rs -File -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -notmatch '[\\/]target[\\/]' } |
            Select-String -Pattern 'unbounded_channel\s*\(' |
            ForEach-Object { $problems.Add("unbounded channel: $($_.Path):$($_.LineNumber)") }
    }

    # 4) frontend red flags
    if (Test-Path src) {
        Get-ChildItem -Path src -Recurse -Include *.ts, *.tsx -File -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -notmatch '[\\/](node_modules|dist|bindings)[\\/]' -and $_.Name -notmatch '\.(test|spec)\.tsx?$' } |
            Select-String -Pattern ':\s*any\b|\bas\s+any\b|dangerouslySetInnerHTML|\beval\s*\(|new\s+Function\s*\(|console\.log\s*\(|@ts-ignore' |
            ForEach-Object { $problems.Add("frontend red flag: $($_.Path):$($_.LineNumber)") }
    }

    # 5) crate-level lint headers present
    foreach ($lib in @(Get-ChildItem -Path . -Recurse -Include lib.rs, main.rs -File -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -notmatch '[\\/]target[\\/]' -and $_.FullName -match '[\\/](src-tauri|crates)[\\/]' })) {
        $text = Get-Content $lib.FullName -Raw
        if ($text -notmatch 'clippy::unwrap_used') {
            $problems.Add("missing deny(clippy::unwrap_used) header: $($lib.FullName)")
        }
    }

    if ($problems.Count -gt 0) {
        $problems | ForEach-Object { Write-Host $_ -ForegroundColor Red }
        $global:LASTEXITCODE = 1
    } else {
        Write-Host 'No forbidden patterns found.'
    }
}

# ---------------------------------------------------------------- Summary
Write-Host ""
Write-Host "================ SUMMARY ================" -ForegroundColor Cyan
foreach ($p in $script:passed)  { Write-Host "  PASS  $p" -ForegroundColor Green }
foreach ($s in $script:skipped) { Write-Host "  SKIP  $s" -ForegroundColor Yellow }
foreach ($f in $script:failed)  { Write-Host "  FAIL  $f" -ForegroundColor Red }

if ($script:failed.Count -gt 0) {
    Write-Host "`nVERIFY FAILED ($($script:failed.Count) failing step(s))." -ForegroundColor Red
    exit 1
}
if ($Quick) {
    Write-Host "`nQuick run passed. Full gate (without -Quick) is still required before reporting a slice READY." -ForegroundColor Yellow
} else {
    Write-Host "`nVERIFY PASSED." -ForegroundColor Green
}
exit 0
