## Installer La Boîte à Photos

1. Téléchargez **La_Boite_a_Photos-x86_64.AppImage** (plus bas, dans « Assets »).
2. Rendez-le exécutable : clic droit › Propriétés › Permissions › « Autoriser l'exécution »
   (ou `chmod +x La_Boite_a_Photos-x86_64.AppImage`).
3. Double-cliquez dessus.

**Rien à installer** sur Linux Mint 21, Ubuntu 22.04, Debian 12 et plus récents, avec un
bureau Cinnamon, GNOME, MATE ou Xfce : ce dont la Boîte a besoin pour lire le téléphone
(gvfs, et `usbmuxd` pour un iPhone) est livré avec ces bureaux. L'AppImage n'a pas besoin
de `libfuse2`.

Sur un autre bureau (KDE par exemple), la Boîte dit elle-même, sur l'accueil, ce qui
manque, avec la commande d'installation à donner à un proche.

Facultatif : `ffmpegthumbnailer` (ou `totem`, ou `ffmpeg`) pour voir une image des vidéos ;
sans eux, un dessin la remplace. `wmctrl` ramène la fenêtre devant si une autre s'ouvre
par-dessus.

Les réglages sont gardés dans `~/.config/boite-a-photos`, les photos copiées dans
`Images › Photos du téléphone` (ou à l'endroit choisi dans la Boîte).
