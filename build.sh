#!/bin/sh
# Tests, builds and installs Corvus.app; puts `corvus` in ~/.local/bin
# `./build.sh app` only makes Corvus.app here. UNIVERSAL=1 makes one app for Apple silicon and Intel.
set -e
cd "$(dirname "$0")"
cargo test --release --quiet
A=Corvus.app/Contents; mkdir -p $A/MacOS $A/Resources
if [ "$UNIVERSAL" = 1 ]; then
  for t in aarch64-apple-darwin x86_64-apple-darwin; do cargo build --release --quiet --target $t; done
  lipo -create target/aarch64-apple-darwin/release/corvus target/x86_64-apple-darwin/release/corvus -output $A/MacOS/corvus
else
  cargo build --release --quiet
  cp target/release/corvus $A/MacOS/corvus
fi
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
cat > $A/Info.plist <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>local.corvus</string>
<key>CFBundleName</key><string>Corvus</string>
<key>CFBundleShortVersionString</key><string>$V</string>
<key>CFBundleVersion</key><string>$V</string>
<key>CFBundleExecutable</key><string>corvus</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
I=$(mktemp -d)/icon.iconset; mkdir -p "$I"
for s in 16 32 128 256 512; do
  sips -z $s $s docs/icon.png --out "$I/icon_${s}x$s.png" >/dev/null
  sips -z $((s*2)) $((s*2)) docs/icon.png --out "$I/icon_${s}x$s@2x.png" >/dev/null
done
iconutil -c icns "$I" -o $A/Resources/icon.icns
codesign --force --sign - Corvus.app
if [ "$1" = app ]; then echo "built Corvus.app"; exit; fi
# a fresh copy: agents that have the old one open keep running it until they restart
rm -rf /Applications/Corvus.app
ditto Corvus.app /Applications/Corvus.app
mkdir -p ~/.local/bin && ln -sf /Applications/Corvus.app/Contents/MacOS/corvus ~/.local/bin/corvus
echo "installed /Applications/Corvus.app"
