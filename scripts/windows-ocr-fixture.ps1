$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$env:EDITR_OCR_FIXTURE=Join-Path $env:TEMP ('editr-ocr-'+[guid]::NewGuid())
New-Item -ItemType Directory -Path $env:EDITR_OCR_FIXTURE -Force | Out-Null
$random=[Random]::new(6513)
$labels='Harbor','Orbit','Meadow','Winter','Maple','Falcon','Morning','Canvas','Bridge'
$targets=@()
for($round=0;$round -lt 56;$round++){
 $dpi=@(96,120,144,192)[$round%4]
 $scale=$dpi/96
 $fontName=@('Segoe UI','Arial','Calibri')[$round%3]
 $font=[Drawing.Font]::new($fontName,[single]((14+$round%5)*$scale),[Drawing.GraphicsUnit]::Pixel)
 $bitmap=[Drawing.Bitmap]::new([int](640*$scale),[int](360*$scale))
 $bitmap.SetResolution($dpi,$dpi)
 $g=[Drawing.Graphics]::FromImage($bitmap)
 $dark=($round%7 -ge 4)
 $g.Clear($(if($dark){[Drawing.Color]::FromArgb(28,30,34)}else{[Drawing.Color]::WhiteSmoke}))
 $bg=if($dark){[Drawing.Brushes]::DarkSlateGray}else{[Drawing.Brushes]::White}
 $fg=if($dark){[Drawing.Brushes]::White}else{[Drawing.Brushes]::Black}
 $g.TextRenderingHint=[Drawing.Text.TextRenderingHint]::AntiAliasGridFit
 for($i=0;$i -lt 9;$i++){
  $text=$labels[($i+$round)%9]
  $x=[int](($i%3*210+$random.Next(6,54))*$scale)
  $y=[int](([math]::Floor($i/3)*117+$random.Next(5,59))*$scale)
  $w=[int]((130+$random.Next(22))*$scale)
  $h=[int]((42+$random.Next(12))*$scale)
  $g.FillRectangle($bg,$x,$y,$w,$h)
  $g.DrawRectangle([Drawing.Pens]::Gray,$x,$y,$w,$h)
  $size=$g.MeasureString($text,$font)
  $g.DrawString($text,$font,$fg,[single]($x+($w-$size.Width)/2),[single]($y+($h-$size.Height)/2))
  if($targets.Count -lt 500){$targets+=,"$round $text $x $y $w $h"}
 }
 $bitmap.Save((Join-Path $env:EDITR_OCR_FIXTURE "$round.jpg"),[Drawing.Imaging.ImageFormat]::Jpeg)
 $g.Dispose()
 $bitmap.Dispose()
 $font.Dispose()
}
[IO.File]::WriteAllLines((Join-Path $env:EDITR_OCR_FIXTURE 'targets.txt'),[string[]]$targets)
cargo test --manifest-path windows/src-tauri/Cargo.toml --locked --lib seeded_ocr -- --nocapture
exit $LASTEXITCODE
