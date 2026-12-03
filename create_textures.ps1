# Create test PNG textures using .NET
Add-Type -AssemblyName System.Drawing

function Create-Png($filename, $width, $height, $r, $g, $b) {
    $bmp = New-Object System.Drawing.Bitmap($width, $height)
    $color = [System.Drawing.Color]::FromArgb(255, $r, $g, $b)
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $brush = New-Object System.Drawing.SolidBrush($color)
    $graphics.FillRectangle($brush, 0, 0, $width, $height)
    $bmp.Save($filename, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    $graphics.Dispose()
    $brush.Dispose()
}

Create-Png "C:\Users\A\Proyectos\Openstrike\assets\textures\floor.png" 256 256 139 119 101
Create-Png "C:\Users\A\Proyectos\Openstrike\assets\textures\ceiling.png" 256 256 100 100 120
Create-Png "C:\Users\A\Proyectos\Openstrike\assets\textures\wall_north.png" 256 256 150 140 120
Create-Png "C:\Users\A\Proyectos\Openstrike\assets\textures\wall_south.png" 256 256 140 130 110
Create-Png "C:\Users\A\Proyectos\Openstrike\assets\textures\wall_east.png" 256 256 160 150 130
Create-Png "C:\Users\A\Proyectos\Openstrike\assets\textures\wall_west.png" 256 256 150 140 120
Create-Png "C:\Users\A\Proyectos\Openstrike\assets\textures\box_top.png" 128 128 100 150 100
Create-Png "C:\Users\A\Proyectos\Openstrike\assets\textures\box_side.png" 128 128 80 130 80
Create-Png "C:\Users\A\Proyectos\Openstrike\assets\textures\ramp.png" 256 256 120 100 80

Write-Host "Test textures created!"