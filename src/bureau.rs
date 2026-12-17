//! Le bureau Linux ouvre tout seul une fenêtre du gestionnaire de fichiers (Nemo sur
//! Linux Mint, Fichiers sur Ubuntu, Caja…) quand le téléphone est branché ou autorisé :
//! elle passe devant la Boîte à Photos, et la personne ne la retrouve plus (constaté
//! lors d'un essai, le 17/12/2026 : il fallait la chercher dans la barre des tâches).
//!
//! Pendant que la Boîte à Photos est ouverte, on demande au bureau de ne pas le faire
//! (réglages `automount-open` et `autorun-never` de Cinnamon, GNOME et MATE), et on remet
//! les réglages comme avant en la fermant. Les valeurs d'avant sont aussi écrites dans
//! `~/.config/boite-a-photos/bureau.txt` : si la Boîte s'arrête brutalement, elles sont
//! remises au démarrage suivant.
//!
//! En plus, quand le téléphone apparaît, on ramène la fenêtre devant avec `wmctrl` s'il
//! est installé (sans lui, rien ne se passe : ce n'est qu'une aide).

use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

/// `(schéma, clé, valeur voulue pendant que la Boîte à Photos est ouverte)`.
/// `automount-open` : ouvrir une fenêtre quand un appareil est monté.
/// `autorun-never` : ne jamais demander « Que faire de ce support ? ».
const REGLAGES: [(&str, &str, &str); 6] = [
    (CINNAMON, "automount-open", "false"),
    (CINNAMON, "autorun-never", "true"),
    (GNOME, "automount-open", "false"),
    (GNOME, "autorun-never", "true"),
    (MATE, "automount-open", "false"),
    (MATE, "autorun-never", "true"),
];
const CINNAMON: &str = "org.cinnamon.desktop.media-handling";
const GNOME: &str = "org.gnome.desktop.media-handling";
const MATE: &str = "org.mate.media-handling";

const NOM_DU_FICHIER: &str = "bureau.txt";

/// Après l'apparition du téléphone, quand ramener la fenêtre devant : le gestionnaire de
/// fichiers met un moment à s'ouvrir, on essaie donc deux fois.
const RAMENER_DEVANT: [Duration; 2] = [Duration::from_millis(1500), Duration::from_millis(2500)];

/// Lire et changer un réglage du bureau.
pub trait Gsettings {
    /// La valeur actuelle ; `None` si ce réglage n'existe pas sur ce bureau.
    fn lire(&self, schema: &str, cle: &str) -> Option<String>;
    /// Vrai si la valeur a été changée.
    fn ecrire(&self, schema: &str, cle: &str, valeur: &str) -> bool;
}

/// Le vrai bureau, par la commande `gsettings` (fournie avec GLib, toujours présente).
pub struct GsettingsDuBureau;

impl Gsettings for GsettingsDuBureau {
    fn lire(&self, schema: &str, cle: &str) -> Option<String> {
        let sortie = Command::new("gsettings")
            .args(["get", schema, cle])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        sortie
            .status
            .success()
            .then(|| String::from_utf8_lossy(&sortie.stdout).trim().to_owned())
    }

    fn ecrire(&self, schema: &str, cle: &str, valeur: &str) -> bool {
        Command::new("gsettings")
            .args(["set", schema, cle, valeur])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|statut| statut.success())
    }
}

/// Un réglage changé, et sa valeur d'avant (à remettre).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReglageModifie {
    pub schema: String,
    pub cle: String,
    pub avant: String,
}

/// Empêche le bureau d'ouvrir le gestionnaire de fichiers quand le téléphone est branché.
/// Renvoie ce qui a été changé (à donner à [`remettre`] en fermant). `dossier` : le
/// dossier des réglages de la Boîte à Photos, où les valeurs d'avant sont notées.
pub fn calmer(gsettings: &dyn Gsettings, dossier: Option<&Path>) -> Vec<ReglageModifie> {
    // Arrêt brutal la dernière fois : d'abord remettre les valeurs d'avant.
    if let Some(dossier) = dossier {
        let anciens = lire_le_fichier(dossier);
        if !anciens.is_empty() {
            remettre(gsettings, Some(dossier), &anciens);
        }
    }
    let mut modifies = Vec::new();
    for (schema, cle, voulue) in REGLAGES {
        let Some(avant) = gsettings.lire(schema, cle) else {
            continue; // Pas ce bureau-là.
        };
        if avant != voulue && gsettings.ecrire(schema, cle, voulue) {
            modifies.push(ReglageModifie {
                schema: schema.to_owned(),
                cle: cle.to_owned(),
                avant,
            });
        }
    }
    match dossier {
        Some(dossier) if !modifies.is_empty() => {
            if let Err(erreur) = ecrire_le_fichier(dossier, &modifies) {
                eprintln!("Réglages du bureau non notés : {erreur}");
            }
        }
        _ => {}
    }
    modifies
}

/// Remet les réglages du bureau comme avant [`calmer`].
pub fn remettre(gsettings: &dyn Gsettings, dossier: Option<&Path>, modifies: &[ReglageModifie]) {
    for reglage in modifies {
        if !gsettings.ecrire(&reglage.schema, &reglage.cle, &reglage.avant) {
            eprintln!(
                "Réglage du bureau non remis : {} {} {}",
                reglage.schema, reglage.cle, reglage.avant
            );
        }
    }
    if let Some(dossier) = dossier {
        let _ = fs::remove_file(dossier.join(NOM_DU_FICHIER));
    }
}

/// Ramène devant la fenêtre dont le titre contient `titre`, un peu plus tard (le temps
/// qu'une éventuelle fenêtre du gestionnaire de fichiers s'ouvre). Sans `wmctrl`, rien.
pub fn ramener_devant(titre: &str) {
    let titre = titre.to_owned();
    thread::spawn(move || {
        for attente in RAMENER_DEVANT {
            thread::sleep(attente);
            let _ = Command::new("wmctrl")
                .args(["-a", &titre])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    });
}

/// Lignes `schéma clé valeur`.
fn lire_le_fichier(dossier: &Path) -> Vec<ReglageModifie> {
    let Ok(contenu) = fs::read_to_string(dossier.join(NOM_DU_FICHIER)) else {
        return Vec::new();
    };
    contenu
        .lines()
        .filter_map(|ligne| {
            let mut mots = ligne.split_whitespace();
            let (schema, cle, avant) = (mots.next()?, mots.next()?, mots.next()?);
            // Seulement les réglages que la Boîte change elle-même.
            REGLAGES
                .iter()
                .any(|(s, c, _)| *s == schema && *c == cle)
                .then(|| ReglageModifie {
                    schema: schema.to_owned(),
                    cle: cle.to_owned(),
                    avant: avant.to_owned(),
                })
        })
        .collect()
}

fn ecrire_le_fichier(dossier: &Path, modifies: &[ReglageModifie]) -> io::Result<()> {
    fs::create_dir_all(dossier)?;
    let mut contenu = String::new();
    for reglage in modifies {
        contenu.push_str(&format!(
            "{} {} {}\n",
            reglage.schema, reglage.cle, reglage.avant
        ));
    }
    let temporaire = dossier.join(format!(".{NOM_DU_FICHIER}.en-cours"));
    fs::write(&temporaire, contenu)?;
    fs::rename(temporaire, dossier.join(NOM_DU_FICHIER))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;

    /// Un bureau Cinnamon simulé (les réglages GNOME et MATE n'y existent pas).
    struct FauxBureau(RefCell<HashMap<(String, String), String>>);

    impl FauxBureau {
        fn cinnamon() -> Self {
            let mut reglages = HashMap::new();
            let schema = "org.cinnamon.desktop.media-handling";
            reglages.insert((schema.into(), "automount-open".into()), "true".into());
            reglages.insert((schema.into(), "autorun-never".into()), "true".into());
            Self(RefCell::new(reglages))
        }

        fn valeur(&self, cle: &str) -> String {
            self.0.borrow()[&("org.cinnamon.desktop.media-handling".into(), cle.into())].clone()
        }
    }

    impl Gsettings for FauxBureau {
        fn lire(&self, schema: &str, cle: &str) -> Option<String> {
            self.0.borrow().get(&(schema.into(), cle.into())).cloned()
        }

        fn ecrire(&self, schema: &str, cle: &str, valeur: &str) -> bool {
            let mut reglages = self.0.borrow_mut();
            match reglages.get_mut(&(schema.into(), cle.into())) {
                Some(ancienne) => {
                    *ancienne = valeur.into();
                    true
                }
                None => false,
            }
        }
    }

    struct DossierTemporaire(PathBuf);

    impl DossierTemporaire {
        fn nouveau(nom: &str) -> Self {
            let chemin = std::env::temp_dir().join(format!(
                "boite-a-photos-test-bureau-{nom}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&chemin);
            Self(chemin)
        }
    }

    impl Drop for DossierTemporaire {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn calmer_puis_remettre() {
        let dossier = DossierTemporaire::nouveau("normal");
        let bureau = FauxBureau::cinnamon();
        let modifies = calmer(&bureau, Some(&dossier.0));
        // Seul `automount-open` avait besoin d'être changé.
        assert_eq!(
            modifies,
            [ReglageModifie {
                schema: "org.cinnamon.desktop.media-handling".into(),
                cle: "automount-open".into(),
                avant: "true".into(),
            }]
        );
        assert_eq!(bureau.valeur("automount-open"), "false");
        assert!(dossier.0.join(NOM_DU_FICHIER).is_file());

        remettre(&bureau, Some(&dossier.0), &modifies);
        assert_eq!(bureau.valeur("automount-open"), "true");
        assert_eq!(bureau.valeur("autorun-never"), "true");
        assert!(!dossier.0.join(NOM_DU_FICHIER).exists());
    }

    #[test]
    fn apres_un_arret_brutal_les_valeurs_d_avant_sont_retrouvees() {
        let dossier = DossierTemporaire::nouveau("arret");
        let bureau = FauxBureau::cinnamon();
        // Première fois : la Boîte s'arrête sans rien remettre.
        let _ = calmer(&bureau, Some(&dossier.0));
        assert_eq!(bureau.valeur("automount-open"), "false");

        // Fois suivante : la valeur d'avant (« true ») est retrouvée, pas « false ».
        let modifies = calmer(&bureau, Some(&dossier.0));
        assert_eq!(modifies.len(), 1);
        assert_eq!(modifies[0].avant, "true");
        remettre(&bureau, Some(&dossier.0), &modifies);
        assert_eq!(bureau.valeur("automount-open"), "true");
    }

    #[test]
    fn rien_a_changer() {
        let dossier = DossierTemporaire::nouveau("rien");
        let bureau = FauxBureau::cinnamon();
        bureau.ecrire(
            "org.cinnamon.desktop.media-handling",
            "automount-open",
            "false",
        );
        assert!(calmer(&bureau, Some(&dossier.0)).is_empty());
        assert!(!dossier.0.join(NOM_DU_FICHIER).exists());
    }
}
