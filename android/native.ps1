$ErrorActionPreference='Stop'
$ndk=Join-Path $env:ANDROID_HOME 'ndk/27.2.12479018/toolchains/llvm/prebuilt/windows-x86_64/bin'
if (!(Test-Path "$ndk/clang.exe")) { throw "Install Android NDK 27.2.12479018" }
$env:RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384"
Push-Location "$PSScriptRoot/native"
try {
$targets=@{
 'x86_64-linux-android'='x86_64'
 'aarch64-linux-android'='arm64-v8a'
 'armv7-linux-androideabi'='armeabi-v7a'
 'i686-linux-android'='x86'
}
foreach($target in $targets.Keys){
 $t=$target.Replace('-','_')
 $cc="$ndk/$($target.Replace('armv7-','armv7a-'))33-clang.cmd"
 Set-Item "env:CC_$t" $cc
 Set-Item "env:AR_$t" "$ndk/llvm-ar.exe"
 Set-Item "env:CARGO_TARGET_$($t.ToUpper())_LINKER" $cc
 cargo build --locked --release --target $target -j 8
 if ($LASTEXITCODE) {throw "Rust $target"}
 $dir="../app/src/main/jniLibs/$($targets[$target])"
 New-Item -ItemType Directory -Force $dir|Out-Null
 Copy-Item "target/$target/release/libwavely_mobile.so" $dir -Force
}
} finally {Pop-Location}
