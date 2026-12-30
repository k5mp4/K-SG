$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$public = Join-Path $PSScriptRoot 'public'
Push-Location $root
try {
    cargo build --locked -p k-sg-core --example playground --target wasm32-unknown-unknown --release
    if ($LASTEXITCODE -ne 0) { throw 'WASM のビルドに失敗しました。' }
    $target = (cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json).target_directory
    Copy-Item -LiteralPath (Join-Path $target 'wasm32-unknown-unknown/release/examples/playground.wasm') -Destination $public

    # チュートリアル用に、台本と図形を1つにまとめる。
    $scenes = [Collections.Generic.List[object]]::new()
    $art = [ordered]@{}
    $files = Get-ChildItem reviews/*.review | Sort-Object { [int]($_.BaseName -split '-')[0] }, BaseName
    foreach ($file in $files) {
        $text = [IO.File]::ReadAllText($file.FullName)
        # desktop の行がある台本は、ブラウザ版にない操作を使う。
        if ($text -match '(?m)^desktop\s*$') { continue }
        $scenes.Add(@($file.BaseName, $text))
        if ($text -notmatch '(?m)^open (.+?)\s*$') { throw "open がありません: $($file.Name)" }
        $name = $Matches[1]
        $art[$name] = [IO.File]::ReadAllText((Join-Path $root "reviews/$name"))
    }
    $catalog = [IO.File]::ReadAllText((Join-Path $root 'reviews/tutorials.tsv'))
    $shortcuts = [IO.File]::ReadAllText((Join-Path $root 'reviews/shortcuts.tsv'))
    $data = @{ shortcuts = $shortcuts; scenes = $scenes; art = $art; catalog = $catalog } | ConvertTo-Json -Depth 4 -Compress
    [IO.File]::WriteAllText((Join-Path $public 'scenes.json'), $data)
} finally {
    Pop-Location
}
