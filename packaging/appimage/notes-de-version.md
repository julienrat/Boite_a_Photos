## Installer La Boîte à Photos

1. Téléchargez **La_Boite_a_Photos-x86_64.AppImage** (plus bas, dans « Assets »).
2. Rendez-le exécutable : clic droit › Propriétés › Permissions › « Autoriser l'exécution »
   (ou `chmod +x La_Boite_a_Photos-x86_64.AppImage`).
3. Double-cliquez dessus.

Pour Linux Mint 21, Ubuntu 22.04, Debian 12 et plus récents. L'ordinateur doit avoir
`gvfs-backends`, `gvfs-fuse`, `zenity` et `libfuse2` (`libfuse2t64` sur Ubuntu 24.04 /
Mint 22) ; pour un iPhone, `usbmuxd` et `libimobiledevice-utils`.
Conseillés : `ffmpegthumbnailer` (images des vidéos) et `wmctrl`.

Les réglages sont gardés dans `~/.config/boite-a-photos`, les photos copiées dans
`Images › Photos du téléphone`.
