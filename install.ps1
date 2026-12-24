# Installs or updates Hotkey Overlay for the current user, without administrator
# rights. In PowerShell:
#
#   irm https://github.com/oleksiialieksieienko/hotkey-overlay/releases/latest/download/install.ps1 | iex
#
# Downloads the latest release to a temporary folder, checks it, has it install
# itself (`hotkey-overlay.exe install`), and removes the temporary folder.

# In a block, so that nothing runs if the script arrives cut short, and nothing
# stays defined in the session of the user. Errors are thrown: `exit` would close
# the window.
& {
    $ErrorActionPreference = 'Stop'
    # Windows PowerShell downloads many times slower while it draws the progress.
    $ProgressPreference = 'SilentlyContinue'

    $url = 'https://github.com/oleksiialieksieienko/hotkey-overlay/releases/latest/download'
    $file = 'hotkey-overlay-windows-x86_64.exe'
    $errorPrefix = 'Hotkey Overlay is not installed:'

    if ($env:OS -ne 'Windows_NT') {
        throw "$errorPrefix it needs Windows 11. For Linux there is install.sh."
    }
    # Windows 11 still calls itself 10.0; only the build tells them apart.
    $version = [Environment]::OSVersion.Version
    if ($version.Build -lt 22000) {
        throw "$errorPrefix it needs Windows 11 (build 22000 or later), this is Windows $version."
    }
    # From the registry: the variable of this process names the architecture that
    # PowerShell was built for, not the one of the computer.
    $environmentKey = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
    $architecture = (Get-ItemProperty -LiteralPath $environmentKey).PROCESSOR_ARCHITECTURE
    if ($architecture -ne 'AMD64') {
        throw "$errorPrefix it needs an x86_64 processor, this is $architecture."
    }

    $dir = Join-Path ([IO.Path]::GetTempPath()) "hotkey-overlay-$([guid]::NewGuid())"
    $null = New-Item -ItemType Directory -Path $dir
    try {
        'Downloading Hotkey Overlay'
        foreach ($name in $file, "$file.sha256") {
            try {
                Invoke-WebRequest -UseBasicParsing -Uri "$url/$name" -OutFile (Join-Path $dir $name)
            } catch {
                throw "$errorPrefix cannot download $url/$name. $($_.Exception.Message)"
            }
        }
        $exe = Join-Path $dir $file
        $expected = (-split (Get-Content -LiteralPath "$exe.sha256" -Raw))[0]
        if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne $expected) {
            throw "$errorPrefix the download is damaged. Try again."
        }

        try {
            $install = Start-Process -FilePath $exe -ArgumentList 'install' -NoNewWindow -PassThru
        } catch {
            throw "$errorPrefix cannot run the downloaded program. $($_.Exception.Message)"
        }
        # Without the handle Windows PowerShell does not learn the exit code. Not
        # `-Wait`: it would also wait for the installed copy that `install` starts.
        $null = $install.Handle
        $install.WaitForExit()
        if ($install.ExitCode -ne 0) {
            throw "$errorPrefix its install command failed with exit code $($install.ExitCode)."
        }
    } finally {
        # An error here must not hide the one above.
        Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction Continue
    }
}
