# Architecture

## Vue d'ensemble

```
ui/app.slint          Fenêtre : barre du haut (Retour · titre · Texte), aiguillage des écrans
  theme.slint         `Theme` : couleurs et tailles (seule source de vérité)
  etat.slint          `Appli` : état partagé avec Rust (écran courant, photos, copie…) + types
  composants.slint    GrosBouton, Tuile, Tirage, Presences, Encadre, Dessin (icônes au trait)…
  accueil.slint       Accueil (+ « Branchez le téléphone », éventail des nouvelles photos)
  choix.slint         « Les photos du téléphone » (choix, mois repliables) et « Vérifier avant d'enlever »
  confirmation.slint  Confirmation avant d'enlever du téléphone (deux étapes sans copie)
  copie.slint         Copie en cours, « C'est fait ! » (+ « Faire de la place »), problème
  photos.slint        « Mes photos » (par mois) et la visionneuse (+ diaporama)
  poubelle.slint      « La poubelle » (30 jours, « Remettre »)
  images/             Petites images unies (blanc, ombre) pour les tirages tournés de l'éventail
src/main.rs           Câblage : crée la fenêtre, relie `Appli` ↔ logique, lance les fils
src/lib.rs            Bibliothèque `boite_a_photos` : toute la logique, testable sans fenêtre
  telephone/mod.rs    Trait `Telephone` (dont `lire_par_morceaux`), `PhotoDuTelephone`, `ErreurTelephone`
  telephone/faux.rs   `FauxTelephone` : téléphone simulé avec des paysages dessinés (tests seulement)
  telephone/mtp.rs    `TelephoneMtp` : vrai téléphone (Android ou iPhone), lu à travers gvfs
  rangement.rs        Où ranger : Images › Photos du téléphone › année › « 11 - Novembre »
  copie.rs            Copie sûre, par morceaux : fichier temporaire → vérification → renommage, sans doublon
  doublons.rs         Photos identiques sur le téléphone (taille, puis début, puis contenu) : montrées une fois
  endroits.rs         « Où ranger les photos ? » : Images, Documents, Bureau, disques branchés
  installation.rs     Ce qui manquerait à l'ordinateur pour lire le téléphone (gvfs, usbmuxd)
  empreinte.rs        Empreinte d'un contenu (taille + FNV-1a + CRC-64), calculée par morceaux
  bibliotheque.rs     Toutes les photos (sur l'ordinateur et/ou le téléphone), triées par mois
  menage.rs           Enlever des photos du téléphone : copie vérifiée, rangée d'abord, ou poubelle
  poubelle.rs         Poubelle de l'ordinateur (30 jours) : garder, lister, remettre, vider les anciennes
  reglages.rs         Réglages gardés (l'endroit où ranger, la taille du texte, Android ou iPhone)
  bureau.rs           Empêche le gestionnaire de fichiers de s'ouvrir par-dessus (gsettings), wmctrl
  vignettes.rs        Lire une photo en petit ou en grand, dans le bon sens ; image d'une vidéo
packaging/appimage/   AppImage : construire.sh, AppRun, .desktop, icône (voir README)
```

Modules prévus ensuite : `albums.rs` (un album = un dossier), `corbeille.rs` (30 jours,
« Remettre »), `retouche.rs` (tourner / recadrer en gardant l'original).

### Circulation des données

- `main.rs` remplit la globale Slint `Appli` ; les écrans ne lisent que `Appli` et
  appellent ses callbacks (`copier`, `voir-photo`, `vignette-demandee`, `basculer-choix`…).
- **Surveillance du téléphone** : un fil appelle `Telephone::presence()` toutes les 2 s
  (rapide : gvfs l'a-t-il monté ? montre-t-il un espace de stockage ?). Dès que ça change
  (branché, autorisé, débranché), `actualiser()` relit tout : aucun clic nécessaire.
- `actualiser()` (dans un fil) liste le téléphone et l'ordinateur et envoie la liste à
  l'interface, sans vignettes (elles sont chargées à la demande, voir plus bas).
- Un numéro de « génération » écarte les vignettes d'une liste devenue ancienne.

### Performances (mesurées le 11/11/2026 sur un Pixel 7a, ~4 900 photos)

Avant : 1,5 Go de mémoire (swap plein) et l'interface figée pendant le chargement.
Après : ~190 Mo, interface fluide. Ce qui compte :
- **Vignettes** carrées de 176 px en RGB (≈ 90 Ko chacune), prises dans la **petite image
  EXIF** quand elle existe : on ne lit que les 96 premiers Ko (≈ 50 ms par photo par le
  câble), aussi pour les photos de l'ordinateur. Sans EXIF (captures d'écran) : lecture
  complète.
- **Vignettes à la demande** : chaque case qui apparaît à l'écran sans vignette appelle
  `vignette-demandee(index)` (`init` et `changed index`, car la `ListView` réutilise les
  cases). Un fil chargeur sert la **dernière demande d'abord** : en faisant défiler, ce
  qu'on regarde arrive tout de suite. Les vignettes prêtes partent par paquets (dès que la
  file est vide, ou toutes les 150 ms).
- Les grilles (« Mes photos », choix) sont des **`ListView`** de lignes découpées par Rust
  (`bibliotheque::lignes_de_grille`) : seules les lignes visibles existent.
- `[profile.dev] opt-level = 1` : le code Slint généré est très lent sans optimisation.
- Android garde des milliers de vignettes dans `Pictures/.thumbnails` : les ignorer est
  vital (les lister prend près de 3 minutes par gvfs).
- Les titres de la barre du haut sont dans des globales `Textes…` (`.slint`), parce qu'un
  élément dans un `if` ne peut pas être lu de l'extérieur.

### Mise en page Slint : le piège de `min-height`

Dans Slint 1.13, une `min-height` (ou `min-width`) écrite sur un élément **remplace** la
hauteur minimale calculée d'après son contenu, au lieu de s'y ajouter. Et un `ScrollView`
dimensionne son contenu d'après ces minimums. Résultat (constaté le 11/11/2026) : dès que la
place manque (texte ×1,5, petite fenêtre), les tuiles sont écrasées à leur minimum et le
texte déborde sur la tuile suivante.

Règle : toujours écrire `min-height: max(Theme.hauteur-bouton, contenu.min-height);` où
`contenu` est le layout enfant (voir `GrosBouton`, `Tuile`, `BoutonOutil`). Pour réserver
une place sans fixer de hauteur, utiliser un élément invisible (`visible: false`) de même
taille (voir la rangée d'actions de la visionneuse).

Autre limite de Slint 1.13 : `rotation-angle` n'existe que sur `Image` et `Text`, et un
élément tourné ne peut pas avoir d'enfants. L'éventail de l'accueil (`accueil.slint`)
tourne donc trois images par tirage (ombre, bord blanc, photo), prises dans `ui/images/`.

### Réglages et « Faire de la place »

- `reglages.rs` garde trois choses dans `~/.config/boite-a-photos/reglages.txt` :
  `destination=` (l'endroit où ranger), `taille-du-texte=` (1, 1.25 ou 1.5) et
  `telephone=` (`android`, par défaut, ou `iphone` : les consignes de branchement
  montrées sur l'accueil). `main.rs`
  lit le fichier une fois au démarrage (`Theme.zoom` est posé avant d'afficher quoi que
  ce soit) et le modifie par `modifier_les_reglages` (relire, changer, réécrire : un
  réglage n'en écrase jamais un autre).
- Après une copie réussie, `main.rs` retient les chemins des photos copiées
  (`Boite::dernieres_copiees`) et affiche `Appli.place-a-faire`. Le bouton « Faire de la
  place » appelle `faire-de-la-place` : `choisir_les_dernieres_copiees` coche exactement
  ces photos (la liste à l'écran peut ne pas être encore relue : la copie de chacune est
  vérifiée sur le disque avec `copie_sur_ordinateur`), remplit `a-verifier`, et l'écran
  « Vérifier avant d'enlever » s'ouvre. L'enlèvement lui-même passe par `menage`, qui
  revérifie la copie octet par octet.

## Principes

- **Logique séparée de l'interface.** `src/lib.rs` ne dépend pas de Slint. L'interface ne
  reçoit que des données prêtes à afficher (textes déjà en français, nombres).
- **Le fil de l'interface n'est jamais bloqué.** Travail long → `std::thread::spawn`, retour
  à l'interface par `slint::Weak::upgrade_in_event_loop`. Le bouton est désactivé pendant
  le travail (pas de double lancement).
- **Les photos de la personne sont sacrées.**
  - La copie n'efface jamais rien sur le téléphone.
  - « Faire de la place sur le téléphone » ne propose que des photos copiées **et vérifiées**.
  - Retoucher (tourner, recadrer) conserve toujours l'original (« Revenir à l'original »).
  - Jeter = déplacer vers la corbeille interne (30 jours), jamais `remove_file` direct.
- **Chaque erreur a un message pour la personne** (`message_pour_utilisateur()`) et un
  détail technique pour le journal. Pas de `unwrap()`/`expect()` hors des tests.

## Accès au téléphone (MTP, et iPhone)

**Choix fait** (`telephone/mtp.rs`) : gvfs, à travers son dossier FUSE
`$XDG_RUNTIME_DIR/gvfs/mtp:host=…/` (ou `gphoto2:host=…`, ou `afc:host=…` pour un
iPhone), lu avec `std::fs` — aucune dépendance. Si aucun téléphone n'y est, la surveillance lance `gio mount <mtp://…>`
**dans un fil à part** (au plus toutes les 6 s) : il peut attendre jusqu'à 20 s une
autorisation, et la surveillance ne doit pas s'arrêter de regarder pendant ce temps.
- Aucun espace de stockage visible = téléphone verrouillé ou accès non autorisé.
- Dossiers lus dans chaque espace : `DCIM`, `Pictures`, et les deux dossiers WhatsApp
  Images (sans `Sent`, `Private`, `.thumbnails`, ni fichiers cachés comme `.trashed-…`).
- Les dossiers (DCIM, Pictures, WhatsApp) sont **listés en parallèle** : 5 s au lieu de
  9,5 s (cache chaud) pour ~5 000 photos sur un Pixel 7a. Pendant ce temps, l'accueil
  dit déjà « Le téléphone est branché » et « Je regarde les photos du téléphone… ».
- Photos (jpg, jpeg, png, heic, heif, webp) **et vidéos** (mp4, 3gp, mov, m4v, webm,
  17/12/2026), y compris les dossiers « WhatsApp Video » (sans `Sent`). Une vidéo n'est
  **jamais lue entière en mémoire** : `Telephone::lire_par_morceaux` donne des morceaux
  de 1 Mo, utilisés pour copier (`copie`), comparer avant d'enlever (`menage`), mettre
  dans la poubelle (`poubelle`, vérifiée par empreinte) et chercher les doubles.
  `lire_photo` (tout en mémoire) ne sert plus qu'à montrer une photo.
  Un raté au milieu d'une copie : la photo est recommencée depuis le début (3 essais).
- **Image d'une vidéo** (`vignettes::image_d_une_video`) : `ffmpegthumbnailer` (installé
  avec Linux Mint pour les vignettes de Nemo), sinon `totem-video-thumbnailer` (lecteur
  « Vidéos » d'Ubuntu et de GNOME), sinon `ffmpeg`, dans un fichier PNG
  temporaire, 20 s au plus. Sur le téléphone, le chemin gvfs est donné tel quel : seul le
  début de la vidéo passe par le câble. Sans ces programmes : pas d'image, un dessin.
  « Regarder la vidéo » ouvre le fichier avec `xdg-open`.
- **Doublons** (`doublons.rs`, 17/12/2026) : dans `actualiser()`, avant d'envoyer la liste.
  Tailles égales (gratuit) → empreinte des 64 premiers Ko → empreinte complète, seulement
  pour les photos dont le début est identique. Les empreintes sont gardées dans
  `Boite::empreintes` (clé : chemin + taille) : la première lecture est un peu plus longue
  (l'accueil dit déjà « Je regarde quelles photos sont nouvelles »), les suivantes sont
  immédiates. Photo illisible = unique (jamais cachée par erreur). Dans le choix, la liste
  `a-choisir` ne contient pas les doubles, sauf si la personne a touché « Montrer les
  doubles » ; `changer_choix` ne choisit jamais une photo qui n'y est pas.
- Date : écrite dans le nom (`IMG_20261105_…`, `IMG-20261105-WA…`,
  `Screenshot_2026-11-05-…`), sinon date du fichier.
- Une lecture qui échoue alors que le téléphone est toujours monté est réessayée
  (3 essais), puis signalée comme `LectureImpossible` (et non « débranché »).
- **iPhone** (12/11/2026) : gvfs le monte sous `afc:host=<numéro>` (paquets `gvfs-backends`
  et `libimobiledevice`, service `usbmuxd`) dès que la personne a touché « Se fier » et
  tapé son code ; ses photos sont dans `DCIM/100APPLE/…`. Limites connues : les photos
  **HEIC** sont copiées telles quelles mais n'ont pas de vignette (la crate `image` ne lit
  que JPEG et PNG, et un HEIC n'a pas de petite image EXIF au début du fichier) ; sur
  l'iPhone, « Réglages › Appareil photo › Formats › Le plus compatible » donne du JPEG.
  **Pas encore essayé sur un vrai iPhone.**

Notes de départ (toujours valables) :

- Le téléphone doit être **déverrouillé** et en mode **« Transfert de fichiers »**
  (beaucoup de téléphones sont en « Recharge seule » par défaut). Android affiche
  « Autoriser l'accès aux données du téléphone ? » : l'interface doit guider la personne.
- Deux approches :
  1. **Passer par gvfs/GIO** (recommandé pour commencer) : sur la plupart des bureaux Linux,
     gvfs monte déjà le téléphone (`mtp://…`, visible aussi sous
     `/run/user/<uid>/gvfs/`). On détecte le branchement avec `GVolumeMonitor` et on lit les
     fichiers avec GIO (crate `gio`). Paquets : `gvfs-backends`, `gvfs-fuse`.
  2. **libmtp directement** : plus de contrôle, mais entre en conflit avec gvfs (qui garde le
     téléphone « occupé »). Paquet : `libmtp-dev`.
- Emplacements des photos sur Android : `DCIM/Camera` (appareil photo), `Pictures/`
  (captures, autres applis), `Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Images`
  (WhatsApp récent), `WhatsApp/Media/WhatsApp Images` (ancien).
- La date de prise de vue vient des données EXIF (crate `kamadak-exif`), à défaut du nom
  (`IMG_20261105_…`), à défaut de la date du fichier.
- MTP est lent : lister une fois, mettre en cache, afficher une progression.

## Le bureau et la fenêtre (`bureau.rs`, 17/12/2026)

À l'essai, le gestionnaire de fichiers (Nemo) s'ouvrait par-dessus la Boîte dès que le
téléphone était monté. Au démarrage, un fil met (par `gsettings`) `automount-open` à
`false` et `autorun-never` à `true` pour Cinnamon, GNOME et MATE (`media-handling`),
seulement si la valeur est différente, et note les valeurs d'avant dans
`~/.config/boite-a-photos/bureau.txt`. À la fermeture de la fenêtre, elles sont remises et
le fichier est effacé ; après un arrêt brutal, elles sont remises au démarrage suivant.
En plus, quand le téléphone apparaît, `wmctrl -a "La Boîte à Photos"` (1,5 s puis 4 s
plus tard) ramène la fenêtre devant, si `wmctrl` est installé (X11 seulement).

## Dépendances

Garder la liste courte.

- `slint` : l'interface.
- `image` (JPEG et PNG seulement) : vignettes, et plus tard tourner / recadrer. Slint
  l'utilise déjà : elle ne coûte presque rien de plus à compiler.

En développement, les bibliothèques sont compilées optimisées (`[profile.dev.package."*"]`),
sinon le décodage des photos est très lent avec `cargo run`.

Envisagées plus tard (à ajouter seulement quand on en a besoin) : `kamadak-exif` (dates),
`gio` (MTP via gvfs), `log` + `env_logger` (journal).

Programmes du bureau utilisés s'ils sont là (aucun n'est obligatoire) : `ffmpegthumbnailer`,
`totem-video-thumbnailer` ou `ffmpeg` (images des vidéos), `wmctrl` (ramener la fenêtre
devant), `xdg-open` (regarder une vidéo), `gsettings` (fourni avec GLib).

Ce que l'AppImage ne peut pas emporter (17/12/2026) : les services gvfs du bureau
(`gvfsd-mtp`, `gvfsd-afc`, `gvfsd-fuse`), `gio` et, pour un iPhone, `usbmuxd`. Ils sont
livrés avec Cinnamon, GNOME, MATE et Xfce. `installation::chercher()` regarde au démarrage
s'ils sont là (dans `/usr/libexec`, `/usr/lib/gvfs`… ; le dossier `$XDG_RUNTIME_DIR/gvfs`
prouve que gvfs-fuse marche) et l'accueil dit ce qui manque. Le lanceur de l'AppImage
(appimagetool actuel) est statique : pas de `libfuse2`, seulement `fusermount`. Le
programme ne demande que libc, libm et libgcc_s (vérifié avec `ldd` sur la v0.1.0).
Lire le téléphone sans gvfs (MTP et AFC réécrits en Rust) serait possible, mais long, et
gvfs prend le téléphone dès qu'il est branché : non retenu.

## Paquets système (Debian / Ubuntu)

```
sudo apt install build-essential pkg-config libfontconfig1-dev libxkbcommon-dev \
                 gvfs-backends gvfs-fuse
# conseillés : images des vidéos, et fenêtre ramenée devant
sudo apt install ffmpegthumbnailer wmctrl
```
