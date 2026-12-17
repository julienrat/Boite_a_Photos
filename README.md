# La Boîte à Photos

Copier, regarder et ranger les photos du téléphone, très simplement.
Pour les personnes âgées peu à l'aise avec l'informatique. Linux, Rust, Slint.

## Télécharger

La dernière version : **[La_Boite_a_Photos-x86_64.AppImage](https://github.com/julienrat/Boite_a_Photos/releases/latest/download/La_Boite_a_Photos-x86_64.AppImage)**
(toutes les versions : [Releases](https://github.com/julienrat/Boite_a_Photos/releases)).
Rendre le fichier exécutable, puis double-cliquer dessus (voir « Version AppImage » plus bas).

## Démarrer

1. Installer Rust : https://rustup.rs
2. Paquets système (Debian/Ubuntu) :
   ```
   sudo apt install build-essential pkg-config libfontconfig1-dev libxkbcommon-dev \
                    gvfs-backends gvfs-fuse
   ```
   Conseillés : `ffmpegthumbnailer` (images des vidéos ; sinon `totem` ou `ffmpeg`) et
   `wmctrl` (ramène la fenêtre devant si le gestionnaire de fichiers s'ouvre quand même).
3. Ouvrir le dossier dans VS Code et accepter les extensions recommandées
   (rust-analyzer, Slint, CodeLLDB…).
4. `cargo run` (ou F5 dans VS Code).

L'application lit le **vrai téléphone** (Android en mode « Transfert de fichiers », ou
iPhone après « Se fier à cet ordinateur », câble USB) à travers gvfs, et copie les photos
et les vidéos dans
`Images › Photos du téléphone › année › mois`. Rien n'est enlevé du téléphone sans que la
personne l'ait demandé, revu photo par photo et confirmé ; une photo sans copie passe par
la poubelle de l'ordinateur (30 jours).

- Le téléphone est détecté tout seul (vérification toutes les 2 s). S'il n'apparaît pas :
  le déverrouiller et suivre les consignes de l'accueil (Android : volet du haut → ligne
  « … via USB » → « Transfert de fichiers », puis « Autoriser » s'il le demande ;
  iPhone : « Se fier »).
- Pendant que la Boîte est ouverte, le bureau n'ouvre plus le gestionnaire de fichiers
  quand un téléphone est branché (réglages `media-handling` de Cinnamon/GNOME/MATE, remis
  comme avant à la fermeture ; voir `docs/ARCHITECTURE.md`). `gio mount -l` doit montrer
  un `mtp://…` (ou `afc://…` pour un iPhone, avec `usbmuxd` et `libimobiledevice`).
- Les tests utilisent un téléphone simulé (`FauxTelephone`) : aucun téléphone n'est
  nécessaire pour `cargo test`.

## Version AppImage (un seul fichier à donner)

```
packaging/appimage/construire.sh
```

Le script compile la version optimisée, prépare `target/appimage/AppDir` et produit
`target/appimage/La_Boite_a_Photos-x86_64.AppImage`. Il lui faut `appimagetool` (variable
`APPIMAGETOOL`, ou dans le `PATH`, sinon il propose de le télécharger depuis GitHub dans
`target/outils-appimage/`).

### Publier une version sur GitHub

Mettre le numéro de version à jour dans `Cargo.toml`, puis envoyer une étiquette :
```
git tag v0.2.0
git push origin v0.2.0
```
GitHub (`.github/workflows/version.yml`) lance les tests, construit l'AppImage sur Ubuntu
22.04 et la publie dans « Releases » avec les notes de `packaging/appimage/notes-de-version.md`.
À chaque envoi sur `main`, `.github/workflows/verification.yml` vérifie le formatage,
clippy et les tests.

Sur l'ordinateur de la personne : rendre le fichier exécutable (clic droit › Propriétés ›
Permissions › « Autoriser l'exécution », ou `chmod +x`), puis double-cliquer dessus.

- **Rien à installer** sur Linux Mint 21, Ubuntu 22.04, Debian 12 et plus récents, avec un
  bureau Cinnamon, GNOME, MATE ou Xfce.
- Le lanceur de l'AppImage est autonome (appimagetool actuel) : **pas besoin de
  `libfuse2`**. Il lui faut seulement `fusermount`, présent partout ; à défaut,
  `./La_Boite_a_Photos-x86_64.AppImage --appimage-extract-and-run`.
- Le programme ne demande que la glibc (≥ 2.35). Affichage, polices et OpenGL viennent de
  l'ordinateur.
- Ce que l'AppImage ne peut pas emporter, parce que ce sont des services du bureau : gvfs
  (le téléphone y apparaît comme un dossier) et `usbmuxd` pour un iPhone. Ils sont livrés
  avec les bureaux cités plus haut. S'ils manquent (bureau KDE, installation minimale),
  l'accueil le dit, avec la commande à donner à un proche (`src/installation.rs`).
- Facultatifs : `ffmpegthumbnailer` (ou `totem`, ou `ffmpeg`) pour les images des vidéos ;
  `wmctrl` pour ramener la fenêtre devant.

## Aperçu de l'interface

Dans VS Code, ouvrir `ui/app.slint` puis « Show Preview » (extension Slint) pour voir
l'interface se mettre à jour en direct.

## Documents

- [docs/UTILISATEURS.md](docs/UTILISATEURS.md) — pour qui on fait ce logiciel
- [docs/INTERFACE.md](docs/INTERFACE.md) — règles d'or, couleurs, lexique
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — organisation du code, notes MTP
- [AGENTS.md](AGENTS.md) — instructions pour les assistants IA
