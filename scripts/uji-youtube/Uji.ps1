# Uji lokal untuk satu instalasi. Jangan unggah kredensial ke GitHub.
$ErrorActionPreference = 'Stop'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'ChatStream Labs.lnk'
if (!(Test-Path -LiteralPath $shortcut)) { throw 'Pasang build uji ChatStream Labs terlebih dahulu.' }
$root = Split-Path -Parent ((New-Object -ComObject WScript.Shell).CreateShortcut($shortcut).TargetPath)
if ($root -notmatch '^[A-Za-z]:\\') { throw 'Gunakan instalasi di drive lokal.' }
$exe = Join-Path $root 'chatstream-labs.exe'
$server = Join-Path $root 'csl-server.exe'
function Test-LocalInstall {
    if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne '@APP_HASH@' -or
        (Get-FileHash -LiteralPath $server -Algorithm SHA256).Hash -ne '@SERVER_HASH@' -or
        (Get-FileHash -LiteralPath (Join-Path $root 'app/index.html') -Algorithm SHA256).Hash -ne '@UI_HASH@') {
        throw 'Versi aplikasi berubah. Batalkan uji ini.'
    }
    if (Get-Process -Name 'chatstream-labs','csl-server' -ErrorAction SilentlyContinue) {
        throw 'Keluar sepenuhnya dari ChatStream Labs, termasuk ikon tray, lalu ulangi.'
    }
}
function New-TestStartInfo([string]$credential) {
    if ($credential -cnotmatch '^GOCSPX-[a-zA-Z0-9_-]{16,128}$') {
        throw 'Format tidak sesuai. Gunakan Client Secret aktif dari aplikasi Desktop.'
    }
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $exe
    $info.WorkingDirectory = $root
    $info.UseShellExecute = $false
    $info.EnvironmentVariables.Remove('CSL_GOOGLE_CLIENT_ID')
    $info.EnvironmentVariables['CSL_GOOGLE_DESKTOP_SECRET'] = $credential
    return $info
}
function Start-LocalTest {
    Test-LocalInstall
    Write-Host 'Sesi uji lokal YouTube. Tutup aplikasi sepenuhnya setelah pengujian.'
    Write-Host 'Gunakan secret aktif ChatStream Labs Desktop. Jangan masukkan sandi akun Google.'
    $inputSecret = Read-Host 'Client Secret (tersembunyi)' -AsSecureString
    $ptr = [IntPtr]::Zero
    $info = $null
    try {
        Test-LocalInstall
        $ptr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($inputSecret)
        $info = New-TestStartInfo ([Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr))
        $app = [Diagnostics.Process]::Start($info)
        $app.Dispose()
    } finally {
        if ($info) { $info.EnvironmentVariables.Remove('CSL_GOOGLE_DESKTOP_SECRET') }
        if ($ptr -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr) }
        $inputSecret.Dispose()
    }
}
Start-LocalTest
