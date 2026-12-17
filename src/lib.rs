//! La Boîte à Photos — logique métier, indépendante de l'interface.
//!
//! Tout ce qui est ici doit pouvoir être testé **sans téléphone branché**
//! et **sans fenêtre** (voir `telephone::faux::FauxTelephone`).
//! L'interface Slint et le câblage vivent dans `main.rs` et `ui/`.

#![forbid(unsafe_code)]

pub mod bibliotheque;
pub mod bureau;
pub mod copie;
pub mod doublons;
pub mod empreinte;
pub mod endroits;
pub mod installation;
pub mod menage;
pub mod poubelle;
pub mod rangement;
pub mod reglages;
pub mod telephone;
pub mod vignettes;
