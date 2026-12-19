param([string]$Root = 'C:\_Proyectos\weather-viwer', [string]$Out)
$ErrorActionPreference = 'Stop'
$sb = [System.Text.StringBuilder]::new()
function W($s = '') { [void]$sb.AppendLine($s) }

# Copyright lines from a package's own license files (template placeholders skipped).
function Get-Holders([string]$dir) {
    if (-not $dir -or -not (Test-Path $dir)) { return @() }
    $files = Get-ChildItem $dir -File | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT)' }
    $lines = foreach ($f in $files) {
        Get-Content $f.FullName -ErrorAction SilentlyContinue | Where-Object {
            $_ -match '(?i)^\s*(copyright\s*(\(c\)|©|\d{4})|\(c\)\s*\d{4}|©)' -and
            $_ -notmatch '(?i)\[yyyy\]|\{yyyy\}|<year>|\[year\]|copyright owner|\[name of|\{name of'
        } | ForEach-Object { $_.Trim() }
    }
    @($lines | Select-Object -Unique | Select-Object -First 3)
}
function Esc([string]$s) { if ($s.Trim()) { $s.Replace('|', '\|') } else { '(el paquete no incluye aviso de copyright)' } }
$own = @{}   # packages whose own license text must be reproduced (not MIT/Apache-2.0)

function Add-Rust([string]$proj, [string]$title) {
    Push-Location "$Root\$proj"
    $meta = cargo metadata --format-version 1 2>$null | ConvertFrom-Json
    $byKey = @{}; foreach ($p in $meta.packages) { $byKey["$($p.name) v$($p.version)"] = $p }
    $self = (cargo metadata --format-version 1 --no-deps 2>$null | ConvertFrom-Json).packages[0].name
    $keys = cargo tree -e normal --prefix none --format '{p}' --target all 2>$null |
        ForEach-Object { ($_ -replace ' \(\*\)$', '' -replace ' \(.*\)$', '').Trim() } | Sort-Object -Unique
    Pop-Location
    W "## $title"; W
    W '| Paquete | Versión | Licencia | Copyright |'; W '|---|---|---|---|'
    foreach ($k in $keys) {
        $p = $byKey[$k]; if (-not $p -or $p.name -eq $self) { continue }
        $dir = Split-Path $p.manifest_path
        $h = Get-Holders $dir
        if (-not $h.Count -and $p.authors) { $h = @($p.authors | ForEach-Object { $_ -replace '\s*<[^>]*>', '' }) }
        W "| $($p.name) | $($p.version) | $(Esc $p.license) | $(Esc (($h -join '; ') -replace '\s+', ' ')) |"
        if ($p.license -notmatch 'MIT|Apache-2\.0') { $own["$($p.name) $($p.version)"] = $dir }
    }
    W
}

function Add-Web {
    Push-Location "$Root\web"
    $j = pnpm licenses list --prod --json 2>$null | ConvertFrom-Json
    Pop-Location
    W '## Web (`web/`, lo que entra en el bundle)'; W
    W '| Paquete | Versión | Licencia | Copyright |'; W '|---|---|---|---|'
    $rows = foreach ($lic in $j.PSObject.Properties) { foreach ($p in $lic.Value) { [pscustomobject]@{ n = $p.name; v = ($p.versions -join ', '); l = $lic.Name; d = $p.paths[0] } } }
    foreach ($r in ($rows | Sort-Object n)) {
        $h = Get-Holders $r.d
        W "| $($r.n) | $($r.v) | $(Esc $r.l) | $(Esc (($h -join '; ') -replace '\s+', ' ')) |"
        if ($r.l -notmatch 'MIT|Apache-2\.0') { $own["$($r.n) $($r.v)"] = $r.d }
    }
    W
}

W '# Avisos de terceros / Third-party notices'
W
W 'Este proyecto (PolyForm Noncommercial 1.0.0, ver `LICENSE`) incluye en sus ejecutables y en el bundle web'
W 'software de terceros con licencias abiertas. Este archivo reproduce sus avisos de copyright y licencias, como'
W 'ellas exigen. Cuando un paquete ofrece varias licencias a elegir ("MIT OR Apache-2.0"), se usa la primera'
W 'permisiva de la lista (MIT o Apache-2.0).'
W
W '> Generado a partir de las dependencias reales (`cargo tree -e normal`, `pnpm licenses list --prod`,'
W '> `gradlew :androidApp:dependencies`). Hay que regenerarlo al cambiar dependencias.'
W
W '## Recursos gráficos'
W
W '| Recurso | Dónde | Licencia | Copyright |'; W '|---|---|---|---|'
W '| Meteocons (íconos del clima) | web, `desktop/assets/icons` | MIT | Copyright (c) 2020-2021 Bas Milius |'
W '| Lucide (íconos de interfaz) | web, escritorio (`main.rs`), móvil (`Icons.kt`) | ISC | Copyright (c) Lucide Contributors 2022; partes (c) Cole Bemis 2013-2022 (Feather, MIT) |'
W
Add-Web
Add-Rust 'desktop' 'Escritorio (`desktop/`)'
W '## Móvil Android (`mobile/`)'
W
W '| Componente | Licencia | Copyright |'; W '|---|---|---|'
W '| Kotlin stdlib, kotlinx.coroutines, kotlinx.serialization, JetBrains annotations | Apache-2.0 | Copyright JetBrains s.r.o. and contributors |'
W '| Compose Multiplatform, JetBrains AndroidX lifecycle/savedstate | Apache-2.0 | Copyright JetBrains s.r.o. and contributors; The Android Open Source Project |'
W '| AndroidX (activity, compose, core, lifecycle, fragment, window, etc.) | Apache-2.0 | Copyright The Android Open Source Project |'
W '| Ktor client | Apache-2.0 | Copyright JetBrains s.r.o. and contributors |'
W '| OkHttp, Okio | Apache-2.0 | Copyright Square, Inc. |'
W '| Gson, Guava | Apache-2.0 | Copyright Google LLC / The Guava Authors |'
W '| Timber | Apache-2.0 | Copyright Jake Wharton |'
W '| JSpecify | Apache-2.0 | Copyright The JSpecify Authors |'
W '| SLF4J API | MIT | Copyright (c) 2004-2023 QOS.ch |'
W '| MapLibre Native para Android | BSD-2-Clause | Copyright (c) 2021 MapLibre contributors; Copyright (c) 2014-2020 Mapbox |'
W
W 'MapLibre Native incluye además sus propios avisos de terceros dentro de la librería.'
W
Add-Rust 'backend' 'Backend (`backend/`, servidor; no se distribuye como ejecutable)'

W '## Textos de licencia'
W
W '### MIT'; W
W '```'
W @'
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of
the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO
THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
'@
W '```'; W
$apache = Get-ChildItem "$env:USERPROFILE\.cargo\registry\src\*\serde-1.*\LICENSE-APACHE" | Select-Object -First 1
W '### Apache-2.0'; W; W '```'; W ((Get-Content $apache.FullName -Raw).Trim()); W '```'; W
$isc = Get-ChildItem "$Root\web\node_modules\.pnpm\@lucide+svelte*\node_modules\@lucide\svelte\LICENSE" | Select-Object -First 1
W '### ISC (Lucide)'; W; W '```'; W ((Get-Content $isc.FullName -Raw).Trim()); W '```'; W
W '### Otras licencias (texto propio de cada paquete)'; W
foreach ($k in ($own.Keys | Sort-Object)) {
    $f = Get-ChildItem $own[$k] -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING)' } | Select-Object -First 1
    W "#### $k"; W
    if ($f) { W '```'; W ((Get-Content $f.FullName -Raw).Trim()); W '```' } else { W 'Ver la licencia indicada en la tabla (el paquete no trae archivo de licencia).' }
    W
}
[IO.File]::WriteAllText($Out, $sb.ToString(), [Text.UTF8Encoding]::new($false))
"listo: $((Get-Content $Out).Count) líneas, $($own.Count) textos propios"


