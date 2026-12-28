$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
if(Test-Path .tools\cargo\bin\rustc.exe){
 $env:CARGO_HOME="$PWD\.tools\cargo"
 $env:RUSTUP_HOME="$PWD\.tools\rustup"
 $env:Path="$env:CARGO_HOME\bin;$env:Path"
 $bin="$(rustc --print sysroot)\lib\rustlib\x86_64-pc-windows-gnu\bin"
 $env:Path="$PWD\.tools;$bin\self-contained;$bin;$env:Path"
 $env:RUSTFLAGS='-C link-self-contained=yes -C linker=rust-lld.exe -C linker-flavor=ld.lld -C dlltool=llvm-dlltool.exe'
}
cargo build --locked --release
if($LASTEXITCODE){throw 'Build failed'}
cargo test --locked --release --bin DiskDiff
if($LASTEXITCODE){throw 'Test failed'}
Copy-Item target\release\DiskDiff.exe . -Force
