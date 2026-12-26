# 生成 XDM 图标（自绘：蓝色圆角方块 + 白色下载箭头），输出 PNG 与 ICO。
# 用法：pwsh -File tools\make-icons.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$iconsDir = Join-Path $root 'src-tauri\icons'
$uiDir = Join-Path $root 'ui\renderer'
New-Item -ItemType Directory -Force -Path $iconsDir, $uiDir | Out-Null

function New-RoundedPath([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
  $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
  $d = $r * 2
  $p.AddArc($x, $y, $d, $d, 180, 90)
  $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
  $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
  $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
  $p.CloseFigure()
  return $p
}

function New-IconBitmap([int]$size) {
  $bmp = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $scale = [single]($size / 256.0)
  $g.ScaleTransform($scale, $scale)

  $bg = New-RoundedPath 8 8 240 240 54
  $rect = [System.Drawing.RectangleF]::new(8, 8, 240, 240)
  $brush = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
    $rect,
    [System.Drawing.Color]::FromArgb(255, 52, 132, 246),
    [System.Drawing.Color]::FromArgb(255, 20, 82, 190),
    90.0)
  $g.FillPath($brush, $bg)

  # 顶部高光带（轻微）
  $gloss = New-RoundedPath 8 8 240 108 54
  $gb = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
    [System.Drawing.RectangleF]::new(8, 8, 240, 108),
    [System.Drawing.Color]::FromArgb(46, 255, 255, 255),
    [System.Drawing.Color]::FromArgb(0, 255, 255, 255),
    90.0)
  $g.FillPath($gb, $gloss)

  $white = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 255, 255, 255))
  # 箭头杆
  $stem = New-RoundedPath 110 42 36 96 12
  $g.FillPath($white, $stem)
  # 箭头头部
  $pts = [System.Drawing.PointF[]]@(
    [System.Drawing.PointF]::new(54, 122),
    [System.Drawing.PointF]::new(202, 122),
    [System.Drawing.PointF]::new(128, 200)
  )
  $g.FillPolygon($white, $pts)
  # 底部托盘线
  $tray = New-RoundedPath 50 206 156 20 10
  $g.FillPath($white, $tray)

  $g.Dispose()
  return $bmp
}

function Save-Resized([System.Drawing.Bitmap]$src, [int]$size, [string]$outPath) {
  $b = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($b)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $g.DrawImage($src, [System.Drawing.Rectangle]::new(0, 0, $size, $size), 0, 0, $src.Width, $src.Height, [System.Drawing.GraphicsUnit]::Pixel)
  $g.Dispose()
  $b.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
  $b.Dispose()
}

function Get-ScaledPngBytes([System.Drawing.Bitmap]$master, [int]$size) {
  $ms = [System.IO.MemoryStream]::new()
  $b = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($b)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $g.DrawImage($master, [System.Drawing.Rectangle]::new(0, 0, $size, $size), 0, 0, $master.Width, $master.Height, [System.Drawing.GraphicsUnit]::Pixel)
  $g.Dispose()
  $b.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  $b.Dispose()
  $bytes = $ms.ToArray()
  $ms.Dispose()
  return ,$bytes
}

$master = New-IconBitmap 256
$master.Save((Join-Path $iconsDir 'icon.png'), [System.Drawing.Imaging.ImageFormat]::Png)
Save-Resized $master 32 (Join-Path $iconsDir '32x32.png')
Save-Resized $master 128 (Join-Path $iconsDir '128x128.png')
Save-Resized $master 256 (Join-Path $iconsDir '128x128@2x.png')
Save-Resized $master 128 (Join-Path $uiDir 'logo.png')
Save-Resized $master 32 (Join-Path $uiDir 'tray.png')

# 组装 ICO（各尺寸用 PNG 压缩条目，Vista+ 支持）
$sizes = @(16, 24, 32, 48, 64, 128, 256)
$entries = @()
foreach ($sz in $sizes) {
  $entries += ,@{ Size = $sz; Bytes = (Get-ScaledPngBytes $master $sz) }
}
$icoPath = Join-Path $iconsDir 'icon.ico'
$fs = [System.IO.File]::Create($icoPath)
$bw = [System.IO.BinaryWriter]::new($fs)
$bw.Write([uint16]0)          # reserved
$bw.Write([uint16]1)          # type = icon
$bw.Write([uint16]$entries.Count)
$offset = 6 + 16 * $entries.Count
foreach ($e in $entries) {
  $sz = [int]$e.Size
  $dim = if ($sz -ge 256) { [byte]0 } else { [byte]$sz }
  $bw.Write($dim)             # width
  $bw.Write($dim)             # height
  $bw.Write([byte]0)          # color count
  $bw.Write([byte]0)          # reserved
  $bw.Write([uint16]1)        # planes
  $bw.Write([uint16]32)       # bit count
  $bw.Write([uint32]$e.Bytes.Length)
  $bw.Write([uint32]$offset)
  $offset += $e.Bytes.Length
}
foreach ($e in $entries) { $bw.Write([byte[]]$e.Bytes) }
$bw.Flush(); $bw.Dispose(); $fs.Dispose()
$master.Dispose()

Get-ChildItem $iconsDir, $uiDir -File | Where-Object { $_.Name -in @('icon.png','32x32.png','128x128.png','128x128@2x.png','icon.ico','logo.png','tray.png') } |
  Select-Object Name, Length | Format-Table -AutoSize