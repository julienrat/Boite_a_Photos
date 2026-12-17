# Règles de l'interface

Référence visuelle : la maquette interactive « La Boîte à Photos »
(https://claude.ai/artifact/7chAXLZQNecwEPkDdbZKL1).

## Les 7 règles d'or

1. **Un écran, une seule question.**
2. **Chaque bouton = un dessin + des mots.** Le bouton Retour dit où il ramène
   (« ← Revenir à l'accueil », jamais « Retour » seul).
3. **Les couleurs ont un sens fixe** : jaune = action conseillée ; rouge = jeter ;
   vert = à l'abri. Ne jamais utiliser ces couleurs pour autre chose.
4. **Rien ne disparaît d'un coup** : corbeille de 30 jours et « Annuler » après chaque action.
5. **On sait toujours où est une photo** : pastille **ordinateur** (carré vert, écran blanc :
   à l'abri) et/ou pastille **téléphone** (carré bleu nuit `#2E3B55`, téléphone blanc) sur chaque photo ; dans la visionneuse, en toutes
   lettres (« Sur l'ordinateur et sur le téléphone », « Seulement sur le téléphone »…).
6. **Un album = un dossier** sur l'ordinateur (visible tel quel dans le gestionnaire de fichiers).
7. **Bouton « Agrandir le texte »** (3 tailles) sur chaque écran, en haut à droite. Il dit
   ce qu'il va faire : « Agrandir le texte », puis « Encore plus grand », puis « Texte
   normal ». La taille choisie est **gardée** d'une fois sur l'autre (réglages) : Simone
   n'a pas à la refaire à chaque ouverture. (Le bouton « Écouter », lecture à voix haute,
   a été retiré le 11/11/2026 à la demande du développeur.)

## Écrans prévus

État au 11/11/2026 : **faits** = Accueil, Téléphone débranché, Choix des photos à
copier, Copie, Mes photos,
Visionneuse (précédente / suivante / diaporama), bouton Texte.
**À faire** = Tourner, Recadrer, Albums, Jeter et corbeille, « Faire de la place sur le
téléphone », place restante sur le téléphone. Les boutons de ces actions ne sont pas
affichés tant qu'elles n'existent pas (jamais de bouton qui ne fait rien).

Choix faits en construisant (à valider avec de vraies personnes) :
- Le bouton jaune de l'accueil ouvre **« Les photos du téléphone »** : toutes les photos
  du téléphone, **mois par mois** ; un clic sur le nom d'un mois le **replie** ou le
  déplie, avec un bilan (« 76 photos, dont 3 sur l'ordinateur »). **Au départ, rien
  n'est choisi** (essai du 17/12/2026 : tout cocher d'office gênait) ; « Tout choisir »
  et « Ne rien choisir » sont **toujours visibles** dans la barre du bas, à droite du
  compte. Tant que rien n'est choisi, « Tout choisir » est jaune (c'est l'action
  conseillée, et « Copier » est alors gris : un seul bouton jaune actif à la fois) et le
  compte dit « Aucune photo choisie sur 115. Touchez les photos à copier, ou « Tout
  choisir ». » Choisie = cadre noir épais + coche noire + « Choisie » (ni jaune, ni vert,
  ni rouge).
  En bas : « Copier les N photos sur l'ordinateur » (jaune, le plus large) et « Enlever du
  téléphone » (rouge, à la largeur de ses mots). La ligne du compte dit toujours pourquoi
  le bouton jaune est disponible ou non (« 2 photos choisies sur 115. Elles sont déjà
  toutes à l'abri sur l'ordinateur. », et le bouton grisé dit « Déjà à l'abri sur
  l'ordinateur »). « Enlever du téléphone »
  ouvre d'abord **« Vérifier avant d'enlever »** : toutes les photos choisies,
  revues une à une (cadre rouge + « À l'abri sur l'ordinateur » / « **Pas sur
  l'ordinateur** » écrit dessous) ; un clic sur une photo la garde sur le téléphone.
  Puis « Continuer » → confirmation (`ui/confirmation.slint`) :
  - tout est sur l'ordinateur → « Oui, enlever du téléphone » / « Non, les garder » ;
  - sinon → « Les copier d'abord, puis les enlever » (jaune, conseillé) / « Les enlever
    sans les ranger (elles iront dans la poubelle) » (rouge) / « Non, les garder » ;
  - « sans les ranger » mène à une **dernière vérification** : « Elles attendront 30 jours
    dans la poubelle : vous pourrez les remettre » → « Non, les ranger d'abord » (jaune) /
    « Oui, les mettre à la poubelle » (rouge) / « Non, ne rien enlever ».
- **Photos en double** (17/12/2026) : une photo dont le contenu est **identique** à une
  autre du téléphone (reçue deux fois par WhatsApp, enregistrée deux fois…) n'est montrée
  qu'une fois dans le choix, et n'est pas comptée dans « N photos ne sont pas encore à
  l'abri ». Un encadré le dit (« 12 photos sont en double sur le téléphone : je ne les
  montre qu'une fois. ») avec un bouton « Montrer les doubles » / « Cacher les doubles ».
  On garde de préférence celle déjà à l'abri, sinon celle de l'appareil photo (`DCIM`).
  Les doubles restent sur le téléphone ; « Mes photos » les montre toujours. Seuls les
  doubles **exacts** sont reconnus (une photo recompressée par WhatsApp n'en est pas un).
- **Vidéos** (17/12/2026) : copiées et montrées avec les photos. Sur la vignette, un
  bandeau noir « ▶ Vidéo » en bas à gauche (dessin + mot) ; la vignette est une image du
  début de la vidéo (s'il n'y a ni `ffmpegthumbnailer` ni `ffmpeg` sur l'ordinateur : le
  dessin « lecture » à la place). Dans la visionneuse, un gros bouton jaune « Regarder la
  vidéo » au milieu de l'image l'ouvre dans le lecteur de vidéos de l'ordinateur. Pendant
  la copie, l'encadré ajoute : « Les vidéos sont longues à copier : c'est normal si
  l'avancement s'arrête un moment. »
- **Faire de la place sur le téléphone** (écran « C'est fait ! », après une copie) : sous
  les deux boutons habituels, une phrase explique que les photos qui viennent d'être
  copiées sont à l'abri et peuvent maintenant être enlevées du téléphone, puis un bouton
  rouge « Faire de la place : enlever ces N photos du téléphone ». Il choisit **exactement
  ces photos** (et rien d'autre) et ouvre « Vérifier avant d'enlever », puis la
  confirmation habituelle. La copie de chacune est revérifiée sur le disque avant de la
  dire à l'abri, et comparée octet par octet avant d'enlever quoi que ce soit. C'est le
  chemin direct pour le besoin n° 3 des personas (« faire de la place sur mon téléphone »).
- **La poubelle** (tuile sur l'accueil, écran « La poubelle ») : les photos enlevées du
  téléphone sans être rangées, gardées **30 jours** sur l'ordinateur
  (`~/.local/share/boite-a-photos/poubelle`). Chaque photo : « Encore N jours » et un
  bouton vert « Remettre » (elle est rangée à l'abri dans année › mois ; le message dit
  où). Après 30 jours, elles sont enlevées pour de bon au démarrage du logiciel.
- La **visionneuse** propose « Enlever du téléphone » pour toute photo du téléphone, avec
  la même confirmation (et la même dernière vérification si elle n'est pas copiée).
- **Les boutons ne bougent jamais** d'une photo à l'autre dans la visionneuse : la rangée
  d'actions garde sa place même vide, et les messages s'affichent par-dessus la photo.
  (Constaté en test : sinon, un clic répété sur « Photo suivante » tombait sur « Enlever
  du téléphone ».)
- **Le téléphone est détecté tout seul** (demande du développeur) : dès qu'il est branché
  en mode « Transfert de fichiers » et autorisé, l'accueil se met à jour sans clic. C'est
  la seule exception à « l'écran ne change jamais tout seul » : il change parce que la
  personne vient de brancher ou de débrancher le téléphone.
- **Aucune autre fenêtre ne passe devant** (essai du 17/12/2026 : le gestionnaire de
  fichiers s'ouvrait par-dessus dès que le téléphone était reconnu, et il fallait
  retrouver la Boîte dans la barre des tâches). Pendant que la Boîte est ouverte, le
  bureau n'ouvre plus de fenêtre quand un téléphone est branché (`bureau.rs`, remis comme
  avant à la fermeture) ; et si une fenêtre s'ouvre quand même, la Boîte revient devant
  (avec `wmctrl`, s'il est installé).
- Une photo non choisie n'est **pas éclaircie** (demande du développeur) : on la reconnaît
  au rond vide, à l'absence de cadre épais et à « Ne sera pas copiée ».
- **Visionneuse** : si la photo est seulement sur le téléphone, bouton jaune « Copier
  cette photo sur l'ordinateur ». Si elle est sur les deux, bouton rouge « Enlever du
  téléphone » → confirmation (« Oui, enlever du téléphone » / « Non, la garder ») → la
  copie est comparée **octet par octet** avant d'enlever quoi que ce soit (`menage.rs`).
  Le mot « Enlever » est choisi parce que le lexique interdit « supprimer » et « effacer ».
- **Choisir l'endroit** (accueil, en bas) : « Les photos copiées sont rangées ici : Images ›
  Photos du téléphone » + « Choisir un autre endroit ». Depuis le 17/12/2026, ce bouton
  ouvre l'écran **« Où ranger les photos ? »** de la Boîte elle-même (avant : une fenêtre
  de dossiers du bureau, `zenity`, que le public ne connaît pas, et un programme de plus).
  Une liste de grands choix : Images (« C'est le plus simple »), Documents, Bureau, puis
  chaque disque ou clé branché (« Il faudra le brancher à chaque copie »), et « L'endroit
  actuel » s'il n'est aucun de ceux-là. Chacun : un dessin (dossier ou disque), son nom,
  une phrase, et le chemin (« Documents › Photos du téléphone »). L'endroit retenu a un
  cadre noir épais et une coche, comme le choix du téléphone (ni jaune, ni vert, ni
  rouge). Un clic choisit et ramène à l'accueil, qui dit « C'est fait : les prochaines
  photos copiées seront rangées dans … ». Les photos vont toujours dans un dossier
  « Photos du téléphone » à cet endroit. Le choix est gardé dans
  `~/.config/boite-a-photos/reglages.txt`. Les photos déjà copiées ne bougent pas (et
  « Mes photos » montre celles du nouvel endroit).
- **Il manque quelque chose à l'ordinateur** (17/12/2026) : si gvfs (ou `usbmuxd` pour un
  iPhone) n'est pas installé, le téléphone ne sera jamais vu. La carte « Branchez le
  téléphone » le dit en premier, dans un encadré : « Il manque quelque chose à
  l'ordinateur pour lire le téléphone. Montrez ce message à un proche. Pour lui : sudo apt
  install gvfs-backends gvfs-fuse ». C'est la **seule exception au lexique** : la fin du
  message est pour le proche, pas pour la personne.
- Le téléphone branché est montré sur fond blanc, pas vert : le vert est réservé à
  « à l'abri ».
- « Ne débranchez pas le téléphone » est un encadré blanc : le jaune est réservé à
  l'action conseillée.

- **Accueil** : « Bonjour ! » (dans la barre du haut, à côté du nom du logiciel), état du
  téléphone (branché, nombre de photos, ou la carte « Branchez le téléphone »), la question
  « Que voulez-vous faire ? », le gros bouton jaune « Copier les nouvelles photos » (avec
  trois des nouvelles photos en éventail, comme des tirages posés sur une table), puis
  « Regarder mes photos » et « La poubelle » côte à côte, et en bas l'endroit où sont
  rangées les photos. **Tout tient sans défilement** sur l'écran d'un portable
  (1366 × 768, et jusqu'à 740 px de haut avec une barre de bureau) en taille de texte
  normale, téléphone branché ou non (demande du développeur, 12/11/2026). Pour cela,
  téléphone débranché, la tuile grise « Copier… Branchez d'abord le téléphone » n'est pas
  affichée : la carte au-dessus dit déjà quoi faire, et le bouton jaune apparaît tout seul
  dès que le téléphone est là. Texte agrandi (×1,25, ×1,5) ou fenêtre étroite : l'accueil
  se fait défiler, rien n'est coupé.
- **Téléphone débranché** (carte « Branchez le téléphone », 12/11/2026) : sur la ligne
  du titre, deux gros choix, « Téléphone Android » (Samsung, Xiaomi, Google…) et
  « iPhone » (Apple). Le choix retenu a un cadre noir épais et une coche, l'autre est sur
  fond gris doux ; il est **gardé** d'une fois sur l'autre (`telephone=` dans les
  réglages), Android par défaut.
  Ce sont les « deux onglets » demandés par le développeur, rendus comme deux boutons
  (dessin + mots, un clic) et non comme des onglets classiques, que le public ne connaît
  pas. Dessous, **les consignes numérotées** et **deux dessins du téléphone** qui portent
  les numéros 3 et 4 : la personne voit exactement l'écran de son téléphone et l'endroit
  à toucher (entouré de jaune).
  - Android (revu le 17/12/2026, après un essai : la fenêtre « Autoriser l'accès aux
    données du téléphone ? » n'apparaît pas sur tous les téléphones, il fallait aller la
    chercher dans le volet du haut) : 1 brancher le câble ; 2 déverrouiller ; 3 tirer le
    volet du haut et toucher la ligne qui parle d'« USB » (souvent « Recharge de cet
    appareil via USB ») ; 4 sur la page qui s'ouvre, sous « Utiliser la connexion USB
    pour », toucher « Transfert de fichiers » ; 5 **si** le téléphone demande « Autoriser
    l'accès aux données du téléphone ? », toucher « Autoriser ». Dessins : 3 = le volet
    avec la ligne « USB » entourée de jaune, 4 = la page avec « Transfert de fichiers »
    entouré de jaune.
  - iPhone : 1 brancher le câble ; 2 déverrouiller avec le code ; 3 « Faire confiance à cet
    ordinateur ? » → « Se fier », puis le code ; 4 si « Autoriser l'accès aux photos et
    vidéos ? », toucher « Autoriser ».
  Les mots entre guillemets sont ceux du téléphone, recopiés tels quels (même « USB ») :
  la personne doit pouvoir les retrouver sur son écran.
- **Copie** : animation téléphone → ordinateur, puis « C'est fait ! » avec l'endroit où
  sont les photos (Images › Photos du téléphone › année › mois) et l'option
  « Faire de la place sur le téléphone » (seulement pour les photos copiées et vérifiées).
- **Mes photos** : classées par mois, icônes ordinateur / téléphone, diaporama.
- **Visionneuse** : précédente / suivante, Tourner, Recadrer (Libre, Carré, En largeur,
  En hauteur), Ranger dans un album, Jeter, Revenir à l'original.
- **Albums** : créer (avec idées de noms), renommer, supprimer un album sans jeter les photos.
- **Jeter** : sélection en rouge, confirmation (alerte si une photo n'est pas encore copiée),
  corbeille 30 jours avec « Remettre ».

## Valeurs concrètes

Définies dans `ui/app.slint` (`global Theme`) — ne pas coder de couleur ou de taille en dur
ailleurs.

| Élément | Valeur |
|---|---|
| Texte courant | 20 px × zoom (zoom = 1 ; 1,25 ; 1,5) |
| Texte des boutons | 23 px × zoom, gras |
| Titre | 34 px × zoom |
| Hauteur d'un bouton | ≥ 76 px **et** au moins la hauteur de son texte ; espacement ≥ 18 px |
| Largeur du contenu | 1180 px au plus, centré (grand écran) |

Tailles réduites le 11/11/2026 à la demande du développeur (les premières valeurs,
26 / 32 / 44 px et boutons de 112 px, rendaient l'écran trop chargé). À revoir lors d'un
essai avec une vraie personne âgée : le bouton « Texte » reste le moyen d'agrandir.
| Contraste texte | ≥ 7:1 (WCAG AAA) |
| Fond de page | `#F3F1EB` (beige très clair, peu éblouissant ; les cartes blanches ressortent) |
| Boutons | contour coloré 2 px + « socle » de 4 px dessous (le bouton s'enfonce au clic) ; neutre : contour `#6E7A8F` |
| Cartes | blanches, contour fin `#D5DAE2`, ombre douce ; tuile cliquable = flèche « › » à droite |
| Dessins | trait épais (largeur ÷ 9) à bouts ronds : un trait fin disparaît pour une vue fatiguée ; dans un rond de 64 px (80 px pour l'action principale) |
| Texte | `#1A1A1A` |
| Jaune (conseillé) | `#FFD23F`, texte noir |
| Rouge (jeter) | `#B71C1C`, texte blanc |
| Vert (à l'abri) | `#1B5E20`, texte blanc |

## Interactions interdites

- double-clic, glisser-déposer, clic droit, molette obligatoire ;
- information visible seulement au survol (info-bulle) ;
- menus déroulants, onglets, menus « hamburger » (le choix Android / iPhone de l'accueil
  est fait de deux gros boutons, pas d'onglets) ;
- fenêtres qui s'ouvrent par-dessus sans qu'on l'ait demandé ;
- écran qui change ou se ferme tout seul, compte à rebours, délai d'expiration ;
- barre de défilement nécessaire pour trouver le bouton principal ;
- icône seule sans texte.

## Lexique : les mots à utiliser

| Ne pas écrire | Écrire |
|---|---|
| fichier, image, média | photo (ou « photo et vidéo ») |
| dossier, répertoire | album (choisi par la personne) ou « l'endroit où sont rangées vos photos » |
| synchroniser, importer, transférer, sauvegarder | copier sur l'ordinateur |
| supprimer, effacer | jeter |
| corbeille | la poubelle (on peut « remettre » une photo) |
| restaurer | remettre |
| périphérique, appareil, MTP, USB | le téléphone, le câble |
| stockage, mémoire saturée, Go | « Il reste de la place pour environ 300 photos » |
| erreur, échec, exception | « Je n'arrive pas à… » + ce qu'il faut faire |
| OK, Valider, Annuler (seuls) | verbe + objet : « Oui, jeter ces 3 photos », « Non, garder les photos » |
| paramètres, préférences | (éviter ; si nécessaire : « Réglages ») |

Ton : vouvoiement, phrases courtes et complètes, au présent, positives.
Le logiciel parle à la première personne (« Je copie vos photos… »).

## Messages d'erreur

Un message d'erreur dit toujours, dans cet ordre :

1. ce qui se passe, sans accuser (« Je ne vois pas votre téléphone. ») ;
2. que les photos sont à l'abri, si c'est le cas ;
3. **quoi faire**, en une action (« Branchez-le à l'ordinateur avec son câble. »).

Jamais de code d'erreur, de chemin de fichier ou de texte en anglais à l'écran
(ils vont dans le journal technique).
