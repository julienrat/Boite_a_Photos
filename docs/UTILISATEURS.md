# Les utilisateurs de la Boîte à Photos

> À lire **avant toute modification de l'interface**. Chaque écran, chaque mot et chaque
> bouton doit pouvoir être utilisé par les personnes décrites ici, seules, sans aide.

## Qui sont-ils ?

Des personnes âgées (en général 70 à 90 ans et plus) qui :

- ont un téléphone Android (le plus souvent) ou un iPhone, souvent offert ou configuré par
  un enfant ou un petit-enfant ; elles ne savent pas toujours lequel des deux c'est ;
- y accumulent des photos précieuses (petits-enfants, famille, voyages, jardin, animaux) et
  des photos reçues par messagerie (WhatsApp, SMS) ;
- ont un ordinateur sous Linux, souvent installé par un proche, qu'elles utilisent peu ;
- ne sont **pas à l'aise** avec l'informatique : elles ne connaissent pas la notion de fichier,
  de dossier ou de « synchronisation », et n'ont pas envie de l'apprendre ;
- ont **peur de faire une bêtise** : perdre les photos, « casser » l'ordinateur ou le téléphone.

Leur besoin, dans leurs mots : *« Je veux mettre mes photos sur l'ordinateur pour ne pas les
perdre, les regarder en grand, et faire de la place sur mon téléphone. »*

## Personas

### Jeannine, 82 ans — « Je ne veux rien abîmer »

- Veuve, vit seule. Sa fille a installé l'ordinateur et vient une fois par mois.
- Téléphone plein (« mémoire saturée ») : elle ne peut plus prendre de photos de ses
  arrière-petits-enfants.
- Presbytie, cataracte opérée : lit avec des lunettes, a du mal avec les petits textes
  gris sur fond blanc.
- Utilise la souris lentement ; le double-clic est un échec une fois sur deux.
- Dit : *« Si ça me demande quelque chose que je ne comprends pas, je ferme tout. »*
- **Ce qu'il lui faut** : un seul gros bouton évident, une confirmation rassurante
  (« Vos photos sont à l'abri »), aucune question technique.

### Robert, 76 ans — « Je veux comprendre où sont mes photos »

- Ancien artisan, curieux mais méfiant envers l'informatique.
- Prend beaucoup de photos du jardin et de ses travaux ; veut les trier par saison.
- Arthrose des mains : clics imprécis, tremblement léger. Ne fait jamais de glisser-déposer.
- Dit : *« Où elle est passée, ma photo ? »* — il veut toujours savoir **où** est une photo
  (sur le téléphone, sur l'ordinateur, ou les deux).
- **Ce qu'il lui faut** : des albums simples (« Jardin 2026 »), les icônes ordinateur / téléphone qui disent où
  est chaque photo, la possibilité de recadrer et de tourner sans crainte de perdre l'original.

### Simone, 88 ans, et sa fille Catherine — « On le fait ensemble »

- Simone a une vue basse (DMLA) et entend mal ; elle s'appuie sur la lecture à voix haute
  et sur le texte en très grande taille.
- Catherine, 58 ans, l'aide par téléphone ou en visite. Elle doit pouvoir guider sa mère
  oralement : *« Appuie sur le gros bouton jaune qui dit Copier. »*
- **Ce qu'il leur faut** : des boutons qu'on peut nommer au téléphone (couleur + mot +
  dessin), un écran qui ne change pas tout seul, le texte très agrandi (bouton « Agrandir
  le texte », en haut à droite ; la taille choisie est gardée d'une fois sur l'autre).
  La lecture à voix haute a été retirée (11/11/2026) : à reconsidérer pour Simone.

## Ce qui les gêne (et ce que l'on en déduit)

| Difficulté | Conséquence pour le logiciel |
|---|---|
| **Vue** : presbytie, cataracte, DMLA, sensibilité à l'éblouissement, couleurs moins distinctes | Texte courant 20 px au départ, jusqu'à 30 px avec le bouton « Texte » (voir `INTERFACE.md`), contraste ≥ 7:1 ; jamais de gris clair ; la couleur n'est **jamais** le seul indice (toujours un mot + un dessin) ; bouton « Texte » pour agrandir |
| **Mains** : tremblements, arthrose, gestes lents | Cibles de clic grandes (≥ 76 px de haut), bien espacées ; **un seul clic** partout : pas de double-clic, pas de glisser-déposer, pas de clic droit, pas de survol nécessaire, pas de raccourci clavier obligatoire |
| **Mémoire de travail**, attention, fatigue | Un écran = une seule question ; peu de boutons par écran ; pas de menus cachés ; l'écran ne change jamais tout seul ; pas de délai imposé (aucune action ne « expire ») |
| **Audition** | Aucune information uniquement sonore ; les sons sont des compléments |
| **Peur de l'erreur** et de la perte | Rien ne disparaît d'un coup : corbeille 30 jours, « Annuler » après chaque action, confirmation claire avant de jeter ; l'original est toujours conservé |
| **Vocabulaire informatique inconnu** | Mots de tous les jours, phrases complètes, vouvoiement ; voir le lexique dans `INTERFACE.md` |
| **Manque de confiance** | Félicitations et réassurance après chaque étape (« C'est fait ! Vos photos sont à l'abri. ») ; jamais de message culpabilisant |
| **Le téléphone lui-même** est une source de confusion (autorisation USB, écran verrouillé, mode « Recharge seule », « Se fier » sur iPhone) | Le logiciel demande d'abord quel téléphone c'est (Android ou iPhone), puis explique, avec des images de ce téléphone numérotées comme les consignes, ce qu'il faut toucher **sur le téléphone** |

## Leurs mots, leurs gestes

- Ils disent « mes photos », « l'ordinateur », « le téléphone », « le câble », « la poubelle »,
  « un album ». Ils ne disent pas « fichier », « dossier », « répertoire », « synchroniser »,
  « importer », « MTP », « USB », « stockage ».
- Ils lisent tout ce qui est écrit, lentement, et le prennent au pied de la lettre :
  un bouton « OK » ne veut rien dire, un bouton « Oui, jeter ces 3 photos » est clair.
- Ils hésitent avant de cliquer : l'interface doit accepter qu'on ne fasse rien pendant
  plusieurs minutes.
- Ils cliquent parfois deux fois par réflexe : une action ne doit **jamais** être lancée deux
  fois (bouton désactivé pendant le travail, et message explicite).
- Quand quelque chose bloque, ils appellent un proche : chaque écran doit pouvoir être
  décrit au téléphone en une phrase.

## Ce qui leur fait plaisir

- Revoir les photos **en grand**, une par une, ou en diaporama.
- Retrouver les photos d'un mois ou d'un événement (« Noël 2025 »).
- Sentir que c'est **fait et sûr** : l'icône ordinateur verte, le message « à l'abri ».
- Pouvoir le faire **seuls**, sans déranger les enfants.

## Comment vérifier qu'un écran est bon

Avant de considérer un écran comme terminé, se poser ces questions en pensant à Jeannine :

1. Peut-elle dire, en une phrase, ce que fait cet écran ?
2. Le bouton à utiliser est-il le plus gros et le plus visible ?
3. Peut-elle se tromper de manière grave ? Si oui, peut-elle annuler ?
4. Y a-t-il un seul mot qu'elle ne comprendrait pas ?
5. Peut-on l'utiliser avec le texte agrandi au maximum (×1,5) sans que rien ne soit coupé ?
6. Sa fille peut-elle la guider au téléphone (« le bouton jaune qui dit… ») ?

Rien ne remplace un **essai avec une vraie personne âgée** : la regarder faire sans l'aider,
noter où elle hésite, et corriger l'écran (pas la personne).
