# Builds the phone's app without Gradle: aapt2, javac, d8, zipalign, apksigner.
# The signing key stays in C:\dev\android on the build machine. An app signed with another key cannot
# update an installed one: the user would remove it and pair again.
param([string]$Android = 'C:\dev\android', [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$tools = "$Android\sdk\build-tools\34.0.0"
$jar = "$Android\sdk\platforms\android-34\android.jar"
$env:JAVA_HOME = "$Android\jdk"
$env:Path = "$Android\jdk\bin;$env:Path"
$work = Join-Path ([IO.Path]::GetTempPath()) "ahw-apk-$PID"
New-Item -ItemType Directory -Force "$work\classes", "$work\dex" | Out-Null

function Step([string]$Name, [scriptblock]$Run) {
    # These tools write notes to stderr; only their exit code tells a failure.
    $ErrorActionPreference = 'Continue'
    & $Run
    if ($LASTEXITCODE -ne 0) { throw "$Name failed ($LASTEXITCODE)" }
}

try {
    # The version is the day of the commit, so a later build updates an older one.
    $code = [int]((git -C $here log -1 --format=%ct) / 60 - 29000000)
    $version = (git -C $here log -1 --format=%cs)
    Step 'aapt2 compile' { & "$tools\aapt2.exe" compile --dir "$here\res" -o "$work\res.zip" }
    Step 'aapt2 link' {
        & "$tools\aapt2.exe" link -I $jar --manifest "$here\AndroidManifest.xml" --java "$work" `
            --min-sdk-version 30 --target-sdk-version 34 --version-code $code --version-name $version `
            -o "$work\base.apk" "$work\res.zip"
    }
    $src = (Get-ChildItem "$here\src" -Recurse -Filter *.java).FullName
    Step 'javac' { & javac -encoding UTF-8 --release 11 -Xlint:all,-options,-deprecation,-classfile,-serial -Werror -classpath $jar -d "$work\classes" $src "$work\vn\oft\ahw\R.java" }
    $classes = (Get-ChildItem "$work\classes" -Recurse -Filter *.class).FullName
    Step 'd8' { & "$tools\d8.bat" --release --min-api 30 --lib $jar --output "$work\dex" $classes }
    Step 'jar' { & jar uf "$work\base.apk" -C "$work\dex" classes.dex }
    Step 'zipalign' { & "$tools\zipalign.exe" -f 4 "$work\base.apk" "$work\aligned.apk" }

    $store = "$Android\ahw-ky.jks"
    $pass = "$Android\ahw-ky.txt"
    if (-not (Test-Path $store)) {
        $bytes = [byte[]]::new(24)
        $random = [Security.Cryptography.RandomNumberGenerator]::Create()
        $random.GetBytes($bytes)
        [IO.File]::WriteAllText($pass, [Convert]::ToBase64String($bytes))
        Step 'keytool' { & keytool -genkeypair -keystore $store -storepass:file $pass -alias ahw -keyalg RSA -keysize 3072 -validity 10950 -dname 'CN=AHWorkflow' }
    }
    Step 'apksigner' { & "$tools\apksigner.bat" sign --ks $store --ks-pass "file:$pass" --out $Out "$work\aligned.apk" }
    Step 'verify' { & "$tools\apksigner.bat" verify --min-sdk-version 30 $Out }
    Get-Item $Out | Select-Object Length, FullName
} finally {
    Remove-Item -Recurse -Force $work
}
