param(
    [string]$OutputDir = (Join-Path (Split-Path -Parent $PSScriptRoot) 'app\msix\Assets')
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

function New-RoundedRectPath {
    param(
        [float]$X,
        [float]$Y,
        [float]$Width,
        [float]$Height,
        [float]$Radius
    )
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $Radius * 2.0
    if ($d -le 0.5) {
        $path.AddRectangle([System.Drawing.RectangleF]::new($X, $Y, $Width, $Height))
        return $path
    }
    $path.AddArc($X, $Y, $d, $d, 180, 90)
    $path.AddArc($X + $Width - $d, $Y, $d, $d, 270, 90)
    $path.AddArc($X + $Width - $d, $Y + $Height - $d, $d, $d, 0, 90)
    $path.AddArc($X, $Y + $Height - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    return $path
}

function Draw-Badge {
    param(
        [System.Drawing.Graphics]$Graphics,
        [float]$X,
        [float]$Y,
        [float]$Size,
        [bool]$Outline = $true
    )

    $bgColor = [System.Drawing.Color]::FromArgb(255, 214, 235, 180)
    $inkColor = [System.Drawing.Color]::FromArgb(255, 22, 51, 21)
    $strokeColor = [System.Drawing.Color]::FromArgb(255, 16, 20, 29)

    $strokeWidth = if ($Outline) { [Math]::Max(1.0, [float]($Size * 0.036)) } else { 0.0 }
    $inset = $strokeWidth * 0.5
    $rectSize = $Size - $strokeWidth
    $radius = $rectSize * 0.275

    $path = New-RoundedRectPath -X ($X + $inset) -Y ($Y + $inset) -Width $rectSize -Height $rectSize -Radius $radius
    try {
        $fillBrush = New-Object System.Drawing.SolidBrush($bgColor)
        try {
            $Graphics.FillPath($fillBrush, $path)
        } finally {
            $fillBrush.Dispose()
        }
        if ($Outline) {
            $pen = New-Object System.Drawing.Pen($strokeColor, $strokeWidth)
            try {
                $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
                $Graphics.DrawPath($pen, $path)
            } finally {
                $pen.Dispose()
            }
        }
    } finally {
        $path.Dispose()
    }

    # Draw crisp geometric "iR" monogram optically centered inside badge
    $monogramBrush = New-Object System.Drawing.SolidBrush($inkColor)
    try {
        $cx = $X + $Size * 0.50
        $cy = $Y + $Size * 0.53
        $fontSize = $Size * 0.44
        $fontFamily = New-Object System.Drawing.FontFamily('Segoe UI')
        try {
            $font = New-Object System.Drawing.Font($fontFamily, $fontSize, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
            $sf = New-Object System.Drawing.StringFormat([System.Drawing.StringFormat]::GenericTypographic)
            try {
                $sf.Alignment = [System.Drawing.StringAlignment]::Center
                $sf.LineAlignment = [System.Drawing.StringAlignment]::Center
                $textPath = New-Object System.Drawing.Drawing2D.GraphicsPath
                try {
                    $emSize = $fontSize * 1.15
                    $layoutRect = [System.Drawing.RectangleF]::new($X, $Y + $Size * 0.02, $Size, $Size)
                    $textPath.AddString('iR', $fontFamily, [int][System.Drawing.FontStyle]::Bold, $emSize, $layoutRect, $sf)
                    $Graphics.FillPath($monogramBrush, $textPath)
                } finally {
                    $textPath.Dispose()
                }
            } finally {
                $sf.Dispose()
                $font.Dispose()
            }
        } finally {
            $fontFamily.Dispose()
        }
    } finally {
        $monogramBrush.Dispose()
    }
}

function New-SquareAsset {
    param(
        [string]$FileName,
        [int]$CanvasSize,
        [double]$FillRatio,
        [bool]$OpaqueBackground = $false
    )

    $bmp = New-Object System.Drawing.Bitmap($CanvasSize, $CanvasSize, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    try {
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        try {
            $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
            $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality

            if ($OpaqueBackground) {
                $g.Clear([System.Drawing.Color]::FromArgb(255, 16, 20, 29))
            } else {
                $g.Clear([System.Drawing.Color]::Transparent)
            }

            $badgeSize = [float]($CanvasSize * $FillRatio)
            $offset = [float](($CanvasSize - $badgeSize) * 0.5)
            Draw-Badge -Graphics $g -X $offset -Y $offset -Size $badgeSize -Outline ($CanvasSize -ge 24)
        } finally {
            $g.Dispose()
        }
        $outPath = Join-Path $OutputDir $FileName
        $bmp.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $bmp.Dispose()
    }
}

function New-WideAsset {
    param(
        [string]$FileName,
        [int]$Width,
        [int]$Height
    )

    $bmp = New-Object System.Drawing.Bitmap($Width, $Height, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    try {
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        try {
            $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
            $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
            $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit

            $g.Clear([System.Drawing.Color]::FromArgb(255, 16, 20, 29))

            $badgeSize = [float]($Height * 0.56)
            $gap = [float]($Height * 0.12)
            $titleEm = [float]($Height * 0.28)
            $fontFamily = New-Object System.Drawing.FontFamily('Segoe UI')
            try {
                $sf = New-Object System.Drawing.StringFormat([System.Drawing.StringFormat]::GenericTypographic)
                $textPath = New-Object System.Drawing.Drawing2D.GraphicsPath
                $capPath = New-Object System.Drawing.Drawing2D.GraphicsPath
                try {
                    $sf.Alignment = [System.Drawing.StringAlignment]::Near
                    $sf.LineAlignment = [System.Drawing.StringAlignment]::Near
                    $textPath.AddString('iReSign', $fontFamily, [int][System.Drawing.FontStyle]::Bold, $titleEm, [System.Drawing.PointF]::new(0, 0), $sf)
                    $capPath.AddString('iReSn', $fontFamily, [int][System.Drawing.FontStyle]::Bold, $titleEm, [System.Drawing.PointF]::new(0, 0), $sf)
                    $textBounds = $textPath.GetBounds()
                    $capBounds = $capPath.GetBounds()
                    $totalWidth = $badgeSize + $gap + $textBounds.Width
                    $startX = [float](($Width - $totalWidth) * 0.5)
                    $badgeY = [float](($Height - $badgeSize) * 0.5)

                    Draw-Badge -Graphics $g -X $startX -Y $badgeY -Size $badgeSize -Outline $false

                    $textX = $startX + $badgeSize + $gap - $textBounds.X
                    $textY = ($Height * 0.5) - ($capBounds.Y + $capBounds.Height * 0.5)
                    $shiftedPath = New-Object System.Drawing.Drawing2D.GraphicsPath
                    try {
                        $shiftedPath.AddString('iReSign', $fontFamily, [int][System.Drawing.FontStyle]::Bold, $titleEm, [System.Drawing.PointF]::new($textX, $textY), $sf)
                        $wordBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 240, 245, 238))
                        try {
                            $g.FillPath($wordBrush, $shiftedPath)
                        } finally {
                            $wordBrush.Dispose()
                        }
                    } finally {
                        $shiftedPath.Dispose()
                    }
                } finally {
                    $capPath.Dispose()
                    $textPath.Dispose()
                    $sf.Dispose()
                }
            } finally {
                $fontFamily.Dispose()
            }
        } finally {
            $g.Dispose()
        }
        $outPath = Join-Path $OutputDir $FileName
        $bmp.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $bmp.Dispose()
    }
}

# Store logo (app list / Store page badge)
New-SquareAsset -FileName 'StoreLogo.png' -CanvasSize 50 -FillRatio 0.86
New-SquareAsset -FileName 'StoreLogo.scale-200.png' -CanvasSize 100 -FillRatio 0.86

# Square 44x44 (Start All Apps, Taskbar, Search, Alt-Tab)
New-SquareAsset -FileName 'Square44x44Logo.png' -CanvasSize 44 -FillRatio 0.84
New-SquareAsset -FileName 'Square44x44Logo.scale-200.png' -CanvasSize 88 -FillRatio 0.84
foreach ($target in @(16, 24, 32, 48, 256)) {
    New-SquareAsset -FileName "Square44x44Logo.targetsize-$target.png" -CanvasSize $target -FillRatio 0.88
    New-SquareAsset -FileName "Square44x44Logo.altform-unplated_targetsize-$target.png" -CanvasSize $target -FillRatio 0.88
}

# Start tiles
New-SquareAsset -FileName 'Square71x71Logo.png' -CanvasSize 71 -FillRatio 0.66
New-SquareAsset -FileName 'Square71x71Logo.scale-200.png' -CanvasSize 142 -FillRatio 0.66

New-SquareAsset -FileName 'Square150x150Logo.png' -CanvasSize 150 -FillRatio 0.60
New-SquareAsset -FileName 'Square150x150Logo.scale-200.png' -CanvasSize 300 -FillRatio 0.60

New-SquareAsset -FileName 'Square310x310Logo.png' -CanvasSize 310 -FillRatio 0.56
New-SquareAsset -FileName 'Square310x310Logo.scale-200.png' -CanvasSize 620 -FillRatio 0.56

New-WideAsset -FileName 'Wide310x150Logo.png' -Width 310 -Height 150
New-WideAsset -FileName 'Wide310x150Logo.scale-200.png' -Width 620 -Height 300

Write-Host "Generated MSIX visual assets in $OutputDir"
