#Requires -Version 7.4
# Run the exact executable from the portable ZIP. Check the folder argument,
# index, keyboard controls and history in a disposable, muted profile.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Music,
    [ValidateSet('x64','arm64','x86')][string]$Arch = 'x64',
    [switch]$PreparePreview,
    [switch]$CheckButtons
)
$ErrorActionPreference = 'Stop'
if (!$env:NATIVE_QA_DESKTOP) {
    . "$PSScriptRoot/../dev/direct.ps1"
    Start-DirectCheck $PSCommandPath $PSBoundParameters
    return
}
& "$PSScriptRoot/../dev/desktop.ps1" -Probe
. "$PSScriptRoot/../lib/windows-tools.ps1"
if (!$IsWindows -or !(Test-WaveleafWindowsHost $Arch)) { throw 'Use a compatible Windows host.' }
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").ProviderPath
$folder = Get-Item -LiteralPath $Music
if (!$folder.PSIsContainer -or $folder.PSProvider.Name -ne 'FileSystem') { throw '请选择音乐文件夹。' }
if (!('WaveleafProbe' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
public static class WaveleafProbe {
    delegate bool Visitor(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumThreadWindows(uint id, Visitor fn, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder name, int len);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr key, IntPtr data);
    static bool Owns(IntPtr hwnd, int id) {
        GetWindowThreadProcessId(hwnd, out uint pid);
        var name = new StringBuilder(128);
        GetClassName(hwnd, name, name.Capacity);
        return pid == id && name.ToString() == "Zed::Window";
    }
    [StructLayout(LayoutKind.Sequential)] struct Bounds { public int L,T,R,B; }
    [StructLayout(LayoutKind.Sequential)] struct Point { public int X,Y; }
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref Point point);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out Bounds bounds);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h,IntPtr dc,uint flags);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    public static int[] Layout(IntPtr h,int id) {
        if (!Owns(h,id) || !GetClientRect(h,out var b)) throw new Exception("Missing test player");
        return new[]{ b.R,b.B,(int)GetDpiForWindow(h) };
    }
    public static bool Draw(IntPtr h,int id,IntPtr dc) => Owns(h,id) && PrintWindow(h,dc,3);
    public static void Pointer(IntPtr h,int id,int x,int y,int wheel,bool hover) {
        var point = new Point { X=x,Y=y };
        void Send(uint message,int value) {
            var xy=(IntPtr)((point.Y<<16)|(point.X&65535));
            if (!Owns(h,id) || !PostMessageW(h,message,(IntPtr)value,xy))
                throw new Exception("Missing control in test player");
        }
        Send(0x200,0);
        if (hover) return;
        System.Threading.Thread.Sleep(120);
        if (wheel!=0) {
            if (!ClientToScreen(h,ref point)) throw new Exception("Missing origin");
            Send(0x20a,wheel<<16);
        } else {
            Send(0x201,1);
            System.Threading.Thread.Sleep(48);
            Send(0x202,0);
        }
    }
    public static IntPtr Player(Process process) {
        IntPtr found = IntPtr.Zero;
        process.Refresh();
        foreach (ProcessThread thread in process.Threads) {
            EnumThreadWindows((uint)thread.Id, (hwnd, _) => {
                if (!Owns(hwnd,process.Id)) return true;
                found = hwnd;
                return false;
            },IntPtr.Zero);
            if (found != IntPtr.Zero) break;
        }
        return found;
    }
    public static bool Key(IntPtr hwnd, int pid, int key) {
        return Owns(hwnd,pid) && PostMessageW(hwnd,0x100,(IntPtr)key,(IntPtr)1)
            && PostMessageW(hwnd,0x101,(IntPtr)key,(IntPtr)unchecked((int)0xc0000001));
    }
    public static bool Close(IntPtr hwnd, int pid) {
        return Owns(hwnd,pid) && PostMessageW(hwnd,0x10,IntPtr.Zero,IntPtr.Zero);
    }
}
"@
}

function Read-WaveleafSettings([string]$File) {
    $json = node --disable-warning=ExperimentalWarning "$root/scripts/lib/fixture.mjs" read $File
    if ($LASTEXITCODE) { throw 'Cannot read the isolated Waveleaf database' }
    $json | ConvertFrom-Json -AsHashtable
}

$base = if ($PreparePreview) { Join-Path $root 'local' } else { Join-Path $root 'target' }
[void][IO.Directory]::CreateDirectory($base)
foreach ($p in $root,$base,"$root/dist") {
    if ((Get-Item -LiteralPath $p -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Unexpected redirect $p" }
}
$name = if ($PreparePreview) { 'preview' } else { 'run-' + [guid]::NewGuid().ToString('N') }
$dir = Join-Path $base $name
if (Test-Path -LiteralPath $dir) { throw "Destination already exists $dir" }
$null = New-Item -ItemType Directory -Path $dir
$exe = Join-Path $dir 'Waveleaf.exe'
$settings = Join-Path $dir 'data/waveleaf.db'
$process = $null
try {
    $zip = [IO.Compression.ZipFile]::OpenRead("$root/dist/Waveleaf-Windows-$Arch-Portable.zip")
    try {
        foreach ($entry in 'Waveleaf.exe','data/portable.flag') {
            $file = Join-Path $dir $entry
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
            [IO.Compression.ZipFileExtensions]::ExtractToFile($zip.GetEntry("Waveleaf/$entry"),$file,$false)
        }
    } finally { $zip.Dispose() }
    $expected = "$root/target/$(Get-WaveleafWindowsTarget $Arch)/package/waveleaf.exe"
    if ((Get-FileHash -LiteralPath $exe).Hash -ne (Get-FileHash -LiteralPath $expected).Hash -or
        [IO.File]::ReadAllText("$dir/data/portable.flag") -cne '1') { throw 'Invalid portable payload' }
    if (!$PreparePreview) {
        node --disable-warning=ExperimentalWarning "$root/scripts/lib/fixture.mjs" create $settings
        if ($LASTEXITCODE) { throw 'Cannot create a muted profile' }
    }
    $arg = '"' + ($folder.FullName -replace '(\\+)$', '$1$1') + '"'
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process -FilePath $exe -WorkingDirectory $dir -PassThru -ArgumentList $arg -WindowStyle Hidden -Environment @{
        WAVELEAF_NO_ACTIVATE='1'
        WAVELEAF_DATA=$null
    }
    while (!(Test-Path -LiteralPath $settings) -or !(Read-WaveleafSettings $settings).tracks.Count) {
        if ($process.WaitForExit(80) -or $timer.Elapsed.TotalSeconds -gt 180) { throw 'No index created' }
    }
    $elapsed = $timer.ElapsedMilliseconds
    $window = [WaveleafProbe]::Player($process)
    if (!$window) { throw 'Missing player window' }
    $cfg = Read-WaveleafSettings $settings
    $tracks = $cfg.tracks
    if ($cfg.roots.Count -ne 1 -or $cfg.recent.Count -ne 0 -or !$tracks.Count) { throw 'Unexpected profile' }
    Write-Output "Windows $Arch portable opened and scanned $($tracks.Count) tracks in $elapsed ms."
    if (!$PreparePreview) {
        if ($cfg.volume -ne 0 -or $tracks.Count -lt 2) { throw 'Use a folder with two playable songs' }
        if ($CheckButtons) {
            . "$PSScriptRoot/../lib/player-buttons.ps1"
            Test-WaveleafButtons $process $window $settings
        }
        foreach ($step in @(@(32,0),@(39,1),@(37,0))) {
            if (![WaveleafProbe]::Key($window,$process.Id,$step[0])) { throw 'Cannot send playback key' }
            $timer.Restart()
            do {
                if ($process.WaitForExit(90) -or $timer.Elapsed.TotalSeconds -gt 15) { throw "Playback key failed $($step[0])" }
                $cfg = Read-WaveleafSettings $settings
            } until ($cfg.recent.Count -gt 0 -and $cfg.recent[0] -ceq $tracks[$step[1]].path)
        }
        if ($cfg.recent.Count -ne 2 -or $cfg.volume -ne 0) { throw 'History or volume mismatch' }
        Write-Output "Windows $Arch portable verified play, next and previous at zero application volume."
    }
} finally {
    if ($process -and !$process.HasExited) {
        $handle = [WaveleafProbe]::Player($process)
        if (!$handle -or ![WaveleafProbe]::Close($handle,$process.Id) -or !$process.WaitForExit(15000)) {
            throw 'The test window did not close.'
        }
        if ($process.ExitCode -ne 0) { throw "Player exit code $($process.ExitCode)" }
    }
    if (!$PreparePreview) {
        $actual = (Resolve-Path -LiteralPath $dir).ProviderPath
        if ($actual -eq $dir -and [IO.Path]::GetDirectoryName($actual) -eq "$root\target" -and
            [IO.Path]::GetFileName($actual) -match '^run-[a-f0-9]{32}$' -and
            !((Get-Item -LiteralPath $actual -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -and
            !(Get-ChildItem -LiteralPath $actual -Recurse -Force -Attributes ReparsePoint)) {
            Remove-Item -LiteralPath $actual -Recurse -Force
        }
    }
}
