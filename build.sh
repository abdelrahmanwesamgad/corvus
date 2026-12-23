#!/bin/sh
# Tests, builds and installs Corvus.app; puts `corvus` in ~/.local/bin
set -e
cd "$(dirname "$0")"
cargo test --release --quiet
cargo build --release --quiet
A=Corvus.app/Contents; mkdir -p $A/MacOS $A/Resources
cp target/release/corvus $A/MacOS/corvus
cat > $A/Info.plist <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>local.corvus</string>
<key>CFBundleName</key><string>Corvus</string>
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
# a fresh copy: agents that have the old one open keep running it until they restart
rm -rf /Applications/Corvus.app
ditto Corvus.app /Applications/Corvus.app
mkdir -p ~/.local/bin && ln -sf /Applications/Corvus.app/Contents/MacOS/corvus ~/.local/bin/corvus
echo "installed /Applications/Corvus.app"
