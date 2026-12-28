$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$path=Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString()+'.json')
function Read-Pins($items) {
    foreach ($item in $items) {
        if ($item.packagedAppId) { [string]$item.packagedAppId }
        elseif ($item.desktopAppId) { [string]$item.desktopAppId }
        elseif ($item.desktopAppLink) {
            $target=[Environment]::ExpandEnvironmentVariables([string]$item.desktopAppLink)
            if ($target -match '^[A-Za-z]:\\' -and (Test-Path -LiteralPath $target -PathType Leaf)) { $target }
        }
        elseif ($item.folder.pinnedList) {Read-Pins $item.folder.pinnedList}
        elseif ($item.pinnedList) {Read-Pins $item.pinnedList}
        elseif ($item.folder.items) {Read-Pins $item.folder.items}
        elseif ($item.items) {Read-Pins $item.items}
    }
}
try {
    try {Export-StartLayout -Path $path -UseDesktopApplicationID | Out-Null}
    catch {Export-StartLayout -Path $path | Out-Null}
    $layout=[IO.File]::ReadAllText($path) | ConvertFrom-Json
    $ids=@(Read-Pins $layout.pinnedList)
    [Console]::Write((ConvertTo-Json -InputObject $ids -Compress))
} finally {
    if(Test-Path -LiteralPath $path){Remove-Item -LiteralPath $path}
}
