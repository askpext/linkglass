param([string]$Bin = "$PSScriptRoot\target\debug", [switch]$Remove)
$ErrorActionPreference='Stop'
$name='org.askpext.linkglass'
$key="HKCU:\Software\Google\Chrome\NativeMessagingHosts\$name"
$manifest=Join-Path $Bin "$name.json"
if ($Remove) {
    if (Test-Path $key) { Remove-Item -LiteralPath $key }
    if (Test-Path $manifest) { Remove-Item -LiteralPath $manifest }
    return
}
$exe=(Resolve-Path "$Bin\linkglass-sync.exe").Path
@{ name=$name; description='Linkglass dashboard';path=$exe;type='stdio';allowed_origins=@('chrome-extension://geddnpcgmnkaailhoihcpeakgkleeffd/') } | ConvertTo-Json | ForEach-Object {[IO.File]::WriteAllText($manifest,$_)}
New-Item -Path $key -Force | Out-Null
Set-Item -Path $key -Value (Resolve-Path $manifest).Path
