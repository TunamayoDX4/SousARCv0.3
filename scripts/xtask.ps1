Set-PSDebug -Off
$status = 1
try {
    Push-Location -LiteralPath (Join-Path $PSScriptRoot '..') -ErrorAction Stop
    try {
        & cargo xtask @args 2>$null
        $status = $LASTEXITCODE
    } finally {
        Pop-Location
    }
} catch {
    $status = 1
}
if ($status -ne 0) {
    [Console]::Error.WriteLine('SousARC xtask failed')
}
exit $status
