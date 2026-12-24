# Run before playback, only in the disposable release QA profile. Compare
# rendered icons in the owned client area without moving the real pointer.
function Test-WaveleafButtons($App, [IntPtr]$Handle, [string]$File) {
    Add-Type -AssemblyName System.Drawing
    $owner = $App.Id
    $previous = [WaveleafProbe]::SetThreadDpiAwarenessContext([IntPtr](-4))
    try {
        $width,$height,$dpi = [WaveleafProbe]::Layout($Handle,$owner)
        $scale = $dpi / 96.0
        # controls() aligns six buttons to the right inside the player bar.
        $spacing = if ($width / $scale -lt 872) { 34 } else { 37 }
        $y = $height - [int](36*$scale)
        $x = foreach ($index in 3,2,1) { $width - [int]((37+$spacing*$index)*$scale) }
        $frame = [Drawing.Bitmap]::new($width,$height)
        $graphics = [Drawing.Graphics]::FromImage($frame)
        function Read-WaveleafIcons {
            $dc = $graphics.GetHdc()
            try {
                if (![WaveleafProbe]::Draw($Handle,$owner,$dc)) { throw 'Cannot inspect player controls' }
            } finally { $graphics.ReleaseHdc($dc) }
            $radius = [int](11*$scale)
            foreach ($left in $x) {
                $colors = for ($i=-$radius; $i -le $radius; $i++) {
                    for ($j=-$radius; $j -le $radius; $j++) {
                        $frame.GetPixel(($left+$i),($y+$j)).ToArgb()
                    }
                }
                $colors -join ','
            }
        }
        function Invoke-WaveleafButton([int]$Index,[int]$Wheel=0) {
            [WaveleafProbe]::Pointer($Handle,$owner,$x[$Index],$y,$Wheel,$false)
            if ($App.WaitForExit(300)) { throw 'Player closed on a toolbar action' }
            [WaveleafProbe]::Pointer($Handle,$owner,($width/2),($height/2),0,$true)
            if ($App.WaitForExit(800)) { throw 'Player closed during the toolbar transition' }
            Read-WaveleafIcons
        }

        if ($App.WaitForExit(600)) { throw 'Player closed while loading the library' }
        $quiet = Read-WaveleafIcons
        $up = Invoke-WaveleafButton 0 120
        $level = (Read-WaveleafSettings $File).volume
        if ($level -le 0 -or $up[0] -eq $quiet[0]) { throw 'Could not raise the application volume' }
        $muted = Invoke-WaveleafButton 0
        $restored = Invoke-WaveleafButton 0
        if ($muted[0] -ne $quiet[0] -or $restored[0] -ne $up[0] -or
            (Read-WaveleafSettings $File).volume -ne $level) { throw 'Mute did not restore the chosen volume' }
        $down = Invoke-WaveleafButton 0 -120
        if ($down[0] -ne $quiet[0] -or (Read-WaveleafSettings $File).volume -ne 0) {
            throw 'Refusing to exercise playback at a nonzero level'
        }

        $visible = Invoke-WaveleafButton 1
        $locked = Invoke-WaveleafButton 2
        $hidden = Invoke-WaveleafButton 1
        if ($visible[1] -eq $quiet[1] -or $visible[2] -ne $quiet[2] -or
            $locked[1] -ne $visible[1] -or $locked[2] -eq $quiet[2] -or
            $hidden[1] -ne $quiet[1] -or $hidden[2] -ne $locked[2] -or
            !(Read-WaveleafSettings $File).lyricsLocked) { throw 'Lyric visibility changed its lock state' }
        $unlocked = Invoke-WaveleafButton 2
        $saved = Read-WaveleafSettings $File
        if ($unlocked[1] -ne $quiet[1] -or $unlocked[2] -ne $quiet[2] -or $saved.lyricsLocked -or $saved.volume -ne 0) {
            throw 'Cannot unlock hidden lyrics independently'
        }
        Write-Output 'Verified mute, restore, wheel volume, lyric visibility and independent lock.'
    } finally {
        if ($graphics) { $graphics.Dispose() }
        if ($frame) { $frame.Dispose() }
        if ($previous -ne [IntPtr]::Zero) { [void][WaveleafProbe]::SetThreadDpiAwarenessContext($previous) }
    }
}
