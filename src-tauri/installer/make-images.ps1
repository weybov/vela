param([string]$Root = (Split-Path -Parent $PSScriptRoot))
Add-Type -AssemblyName System.Drawing
$logo = [System.Drawing.Image]::FromFile((Join-Path $Root 'icons\128x128@2x.png'))
$fonts = New-Object System.Drawing.Text.PrivateFontCollection
$fonts.AddFontFile((Join-Path (Split-Path -Parent $Root) 'ui\fonts\Onest.ttf'))
$family = $fonts.Families[0]

function New-Canvas($w, $h, $bg) {
  $bmp = New-Object System.Drawing.Bitmap $w, $h, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'; $g.InterpolationMode = 'HighQualityBicubic'; $g.TextRenderingHint = 'AntiAliasGridFit'
  $g.Clear([System.Drawing.ColorTranslator]::FromHtml($bg))
  return $bmp, $g
}
$center = New-Object System.Drawing.StringFormat; $center.Alignment = 'Center'

$bmp, $g = New-Canvas 164 314 '#0b0b0b'
$g.DrawImage($logo, 34, 70, 96, 96)
$g.DrawString('Vela', (New-Object System.Drawing.Font $family, 22, ([System.Drawing.FontStyle]::Bold), 'Pixel'), [System.Drawing.Brushes]::White, (New-Object System.Drawing.RectangleF 0, 184, 164, 34), $center)
$grey = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#8a8a8a'))
$g.DrawString('Браузер', (New-Object System.Drawing.Font $family, 13, ([System.Drawing.FontStyle]::Regular), 'Pixel'), $grey, (New-Object System.Drawing.RectangleF 0, 216, 164, 22), $center)
$bmp.Save((Join-Path $PSScriptRoot 'sidebar.bmp'), [System.Drawing.Imaging.ImageFormat]::Bmp); $g.Dispose(); $bmp.Dispose()

$bmp, $g = New-Canvas 150 57 '#ffffff'
$g.DrawImage($logo, 98, 8, 41, 41)
$g.DrawString('Vela', (New-Object System.Drawing.Font $family, 18, ([System.Drawing.FontStyle]::Bold), 'Pixel'), [System.Drawing.Brushes]::Black, 40, 16)
$bmp.Save((Join-Path $PSScriptRoot 'header.bmp'), [System.Drawing.Imaging.ImageFormat]::Bmp); $g.Dispose(); $bmp.Dispose()
$logo.Dispose()
"ok"
