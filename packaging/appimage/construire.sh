#!/usr/bin/env bash
# Construit l'AppImage de La Boîte à Photos :
#   target/appimage/La_Boite_a_Photos-x86_64.AppImage
#
# Usage (depuis n'importe où) :
#   packaging/appimage/construire.sh
#
# Il faut `appimagetool`. Le script le prend, dans cet ordre :
#   1. dans la variable APPIMAGETOOL (chemin complet) ;
#   2. dans le PATH ;
#   3. dans target/outils-appimage/ (téléchargé là une fois, depuis GitHub, après accord).
#
# Ce que l'AppImage ne contient pas (fourni par le bureau Linux, voir docs/ARCHITECTURE.md) :
#   gvfs + gio (lire le téléphone), et pour un iPhone usbmuxd. La Boîte dit sur l'accueil
#   s'ils manquent (src/installation.rs). Bibliothèques graphiques (OpenGL, X11/Wayland,
#   polices) : celles de l'ordinateur. Le lanceur de l'AppImage est statique : pas de libfuse2.

set -euo pipefail

RACINE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ICI="$RACINE/packaging/appimage"
SORTIE="$RACINE/target/appimage"
APPDIR="$SORTIE/AppDir"
NOM_FICHIER="La_Boite_a_Photos-x86_64.AppImage"
URL_OUTIL="https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"

echo "==> Compilation (version optimisée)"
cargo build --release --manifest-path "$RACINE/Cargo.toml"

echo "==> Préparation de $APPDIR"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/scalable/apps"
install -m 755 "$RACINE/target/release/boite-a-photos" "$APPDIR/usr/bin/boite-a-photos"
install -m 755 "$ICI/AppRun" "$APPDIR/AppRun"
install -m 644 "$ICI/boite-a-photos.desktop" "$APPDIR/boite-a-photos.desktop"
install -m 644 "$ICI/boite-a-photos.desktop" "$APPDIR/usr/share/applications/"
install -m 644 "$ICI/boite-a-photos.svg" "$APPDIR/boite-a-photos.svg"
install -m 644 "$ICI/boite-a-photos.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/"
# .DirIcon doit être une image PNG (appimagetool refusera bientôt une SVG) : avec
# rsvg-convert (paquet librsvg2-bin) si possible, sinon un lien vers la SVG.
if command -v rsvg-convert > /dev/null; then
    rsvg-convert -w 256 -h 256 "$ICI/boite-a-photos.svg" -o "$APPDIR/.DirIcon"
else
    ln -sf boite-a-photos.svg "$APPDIR/.DirIcon"
fi

echo "==> Recherche d'appimagetool"
OUTIL="${APPIMAGETOOL:-}"
if [[ -z "$OUTIL" ]]; then
    OUTIL="$(command -v appimagetool || true)"
fi
if [[ -z "$OUTIL" ]]; then
    OUTIL="$RACINE/target/outils-appimage/appimagetool-x86_64.AppImage"
    if [[ ! -x "$OUTIL" ]]; then
        echo "appimagetool est introuvable. Il peut être téléchargé depuis :"
        echo "  $URL_OUTIL"
        read -r -p "Le télécharger dans target/outils-appimage/ ? [o/N] " reponse
        if [[ "$reponse" != [oO]* ]]; then
            echo "Rien n'est téléchargé. L'AppDir est prêt : $APPDIR"
            exit 1
        fi
        mkdir -p "$(dirname "$OUTIL")"
        curl -fL -o "$OUTIL" "$URL_OUTIL"
        chmod +x "$OUTIL"
    fi
fi

echo "==> Construction de l'AppImage avec $OUTIL"
# Sans FUSE (conteneur, machine minimale), appimagetool se décompresse et se lance quand même.
export APPIMAGE_EXTRACT_AND_RUN=1
ARCH=x86_64 "$OUTIL" --no-appstream "$APPDIR" "$SORTIE/$NOM_FICHIER"

echo
echo "C'est fait : $SORTIE/$NOM_FICHIER"
