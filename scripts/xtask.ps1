Push-Location -LiteralPath (Join-Path $PSScriptRoot '..') -ErrorAction Stop
try {
    & cargo xtask @args
    $status = $LASTEXITCODE
} finally {
    Pop-Location
}
exit $status
