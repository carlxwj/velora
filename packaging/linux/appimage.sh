#!/bin/sh
# Packs a release build into dist/Velora-<version>-linux-<arch>.AppImage with
# its .sha256. Run from the repository root after
# `cargo build --release -p velora`. Needs appimagetool on PATH, or its path
# in APPIMAGETOOL: https://github.com/AppImage/appimagetool/releases
set -eu

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
arch=$(uname -m)
case "$arch" in
    x86_64|aarch64) ;;
    *) echo "Unsupported architecture: $arch" >&2; exit 1 ;;
esac
tool=${APPIMAGETOOL:-appimagetool}
if [ ! -x "$tool" ] && ! command -v "$tool" >/dev/null 2>&1; then
    echo "appimagetool is needed (set APPIMAGETOOL or put it on PATH)" >&2
    exit 1
fi
if [ ! -x target/release/velora ]; then
    echo "Build Velora first: cargo build --release -p velora" >&2
    exit 1
fi

name="Velora-$version-linux-$arch"
stage="dist/$name.AppDir"

rm -rf "$stage"
mkdir -p "$stage/usr/bin" "$stage/usr/share/applications" "$stage/usr/share/icons/hicolor/256x256/apps"
install -m 755 target/release/velora "$stage/usr/bin/velora"
install -m 644 apps/velora/assets/icon-256.png "$stage/velora.png"
install -m 644 apps/velora/assets/icon-256.png "$stage/usr/share/icons/hicolor/256x256/apps/velora.png"
ln -s velora.png "$stage/.DirIcon"
install -m 644 packaging/linux/velora.desktop "$stage/velora.desktop"
install -m 644 packaging/linux/velora.desktop "$stage/usr/share/applications/velora.desktop"

cat > "$stage/AppRun" <<'EOF'
#!/bin/sh
here=$(dirname "$(readlink -f "$0")")
exec "$here/usr/bin/velora" "$@"
EOF
chmod 755 "$stage/AppRun"

ARCH="$arch" "$tool" --no-appstream "$stage" "dist/$name.AppImage"
(cd dist && sha256sum "$name.AppImage" > "$name.AppImage.sha256")
rm -rf "$stage"
echo "dist/$name.AppImage"
