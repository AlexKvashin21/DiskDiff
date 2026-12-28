# Generate native Windows resources from the two SVG paths using WPF.
Add-Type -AssemblyName PresentationCore,PresentationFramework,WindowsBase
Set-Location $PSScriptRoot
[xml]$svg=Get-Content logo.svg -Raw
function Render-Logo([int]$n,[bool]$tile){
 $v=[Windows.Media.DrawingVisual]::new()
 $dc=$v.RenderOpen()
 $dc.PushTransform([Windows.Media.ScaleTransform]::new($n/64.0,$n/64.0))
 if($tile){
  $dc.DrawRoundedRectangle([Windows.Media.Brush]'#0B1220',$null,[Windows.Rect]::new(0,0,64,64),13,13)
  $dc.PushTransform([Windows.Media.ScaleTransform]::new(.8,.8,32,32))
 }
 foreach($p in $svg.svg.path){
  $dc.DrawGeometry([Windows.Media.Brush]$p.fill,$null,[Windows.Media.Geometry]::Parse($p.d))
 }
 if($tile){$dc.Pop()}
 $dc.Pop();$dc.Close()
 $bmp=[Windows.Media.Imaging.RenderTargetBitmap]::new($n,$n,96,96,[Windows.Media.PixelFormats]::Pbgra32)
 $bmp.Render($v)
 $png=[Windows.Media.Imaging.PngBitmapEncoder]::new()
 $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bmp))
 $stream=[IO.MemoryStream]::new();$png.Save($stream)
 return ,$stream.ToArray()
}
[IO.File]::WriteAllBytes("$PWD\logo.png",(Render-Logo 128 $false))
$sizes=16,20,24,32,40,48,64,128,256
$ico=[IO.BinaryWriter]::new([IO.File]::Create("$PWD\DiskDiff.ico"))
$group=[IO.BinaryWriter]::new([IO.MemoryStream]::new())
$res=[IO.BinaryWriter]::new([IO.File]::Create("$PWD\DiskDiff.res"))
function Write-Resource([int]$type,[int]$id,[byte[]]$bytes){
 $res.Write([int]$bytes.Length);$res.Write([int]32)
 foreach($x in 65535,$type,65535,$id){$res.Write([uint16]$x)}
 $res.Write([int]0);$res.Write([uint16]0);$res.Write([uint16]0);$res.Write([long]0)
 $res.Write($bytes)
 while($res.BaseStream.Position%4){$res.Write([byte]0)}
}
Write-Resource 0 0 ([byte[]]@())
foreach($w in $ico,$group){$w.Write([uint16]0);$w.Write([uint16]1);$w.Write([uint16]$sizes.Count)}
$offset=6+16*$sizes.Count;$images=@();$id=0
foreach($n in $sizes){
 $id++;$img=Render-Logo $n $true;$images+=,$img
 if($n -eq 256){[IO.File]::WriteAllBytes("$PWD\icon.png",$img)}
 foreach($w in $ico,$group){
  $w.Write([byte]($n%256));$w.Write([byte]($n%256));$w.Write([uint16]0)
  $w.Write([uint16]1);$w.Write([uint16]32);$w.Write([int]$img.Length)
 }
 $ico.Write([int]$offset);$offset+=$img.Length;$group.Write([uint16]$id)
 Write-Resource 3 $id $img
}
foreach($img in $images){$ico.Write($img)}
Write-Resource 14 1 $group.BaseStream.ToArray()
Write-Resource 24 1 ([IO.File]::ReadAllBytes("$PSScriptRoot\DiskDiff.manifest"))
$res.Close();$ico.Close();$group.Close()
