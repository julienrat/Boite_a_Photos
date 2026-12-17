# Instructions pour les agents (IA) qui travaillent sur ce projet

## Le projet en bref

**La Boîte à Photos** : un logiciel de bureau Linux, écrit en **Rust** avec une interface
**Slint**, qui permet à des **personnes âgées peu à l'aise avec l'informatique** de copier les
photos de leur téléphone (Android via MTP, ou iPhone) sur l'ordinateur, puis de les regarder, les
recadrer, les ranger dans des albums et les jeter — **sans aucun doute possible sur ce qui
va se passer**.

## À lire avant de coder

1. `docs/UTILISATEURS.md` — **qui** utilise le logiciel (obligatoire avant toute
   modification de l'interface ou d'un texte affiché).
2. `docs/INTERFACE.md` — les 7 règles d'or, les valeurs (tailles, couleurs) et le lexique.
3. `docs/ARCHITECTURE.md` — l'organisation du code et les notes sur MTP.

## Commandes

```bash
cargo run                                   # lancer l'application (téléphone simulé)
cargo test                                  # tests (aucun téléphone requis)
cargo fmt                                   # formater
cargo clippy --all-targets -- -D warnings   # analyse, doit être propre
```

Avant de dire qu'un travail est terminé : `cargo fmt --check`, `cargo clippy --all-targets
-- -D warnings` et `cargo test` doivent passer. Dans VS Code : tâche
« Vérification complète (fmt + clippy + test) ».

## Organisation

- `ui/*.slint` : interface uniquement. Couleurs et tailles via `Theme`, jamais en dur.
- `src/main.rs` : câblage Slint ↔ logique, fils d'exécution. Le moins de logique possible.
- `src/lib.rs` et ses modules : toute la logique, **sans dépendance à Slint**, testée avec
  `FauxTelephone`.

## Règles non négociables

### Pour les photos de la personne
- Ne **jamais** enlever ou modifier une photo sur le téléphone sans que la personne l'ait
  **demandé explicitement** (bouton + confirmation).
- Une photo qui a une copie sur l'ordinateur n'est enlevée qu'après avoir vérifié que la
  copie est **identique octet par octet** (`menage::enlever_du_telephone`).
- Une photo **sans copie** : le choix conseillé (jaune) est de la ranger sur l'ordinateur
  et vérifier d'abord. Sinon (choix rouge explicite, confirmé deux fois), elle est mise
  dans la **poubelle de l'ordinateur** (vérifiée), où on peut la remettre pendant 30 jours :
  une photo n'est jamais perdue d'un coup (`poubelle.rs`).
- Ne jamais écraser un fichier existant (voir `copie::emplacement`).
- Jeter = mettre à la corbeille interne (30 jours), jamais suppression directe.
- Retouche = l'original est toujours conservé.
- Écriture des fichiers : temporaire → vérification → renommage.

### Pour l'interface (résumé de `docs/INTERFACE.md`)
- Un écran = une question ; chaque bouton = un dessin + des mots ; un seul clic partout.
- Jaune = conseillé, rouge = jeter, vert = à l'abri. Rien d'autre avec ces couleurs.
- Aucun mot technique à l'écran (respecter le lexique). Vouvoiement, phrases complètes.
- Toute action longue : bouton désactivé + message de progression ; l'interface ne fige jamais.
- Tout doit rester lisible et cliquable avec le texte agrandi ×1,5.

### Pour le code
- Rust édition 2024, `unsafe` interdit.
- Pas de `unwrap()` / `expect()` hors des tests : chaque erreur devient un type d'erreur
  avec `message_pour_utilisateur()`.
- Le fil de l'interface n'est jamais bloqué (`thread::spawn` + `upgrade_in_event_loop`).
- Noms (types, fonctions, variables) et commentaires **en français**, comme le code existant.
- Tout texte affiché à l'utilisateur est en français et passe par la logique Rust ou par
  le `.slint` — jamais de texte anglais venant d'une bibliothèque ou d'une erreur système.
- Toute nouvelle logique a des tests, utilisables sans téléphone (`FauxTelephone`, dossiers
  temporaires).
- Demander avant d'ajouter une dépendance lourde ; garder `Cargo.toml` court.

## Manière de travailler

- Faire de petits changements cohérents, un sujet à la fois.
- Quand une décision change l'interface ou le comportement, mettre à jour le document
  concerné dans `docs/`.
- En cas de doute sur ce qu'une personne âgée comprendrait : choisir l'option la plus
  simple et la plus prudente, et le signaler.
- Messages de commit en français, à l'impératif : « Ajoute l'écran de copie ».
- Ne jamais tester la copie ou la suppression sur un vrai téléphone contenant des photos
  personnelles sans l'accord explicite du développeur.
