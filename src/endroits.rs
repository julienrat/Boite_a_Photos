//! Où ranger les photos copiées : quelques endroits simples, montrés dans la Boîte elle-même
//! (écran « Où ranger les photos ? »). Avant, une fenêtre de dossiers du bureau (`zenity`)
//! s'ouvrait : un programme de plus à installer, et une fenêtre que le public ne connaît pas.
//!
//! Les endroits proposés :
//! - les dossiers de la personne : Images (le plus simple), Documents, Bureau ;
//! - les disques et les clés branchés (`/media/<nom>/…`, `/run/media/<nom>/…`) ;
//! - l'endroit actuel, s'il n'est aucun de ceux-là (choisi autrement, ou disque débranché).
//!
//! Dans chacun, les photos vont dans un dossier « Photos du téléphone » (créé à la première
//! copie), rangé ensuite par année et par mois.

use std::fs;
use std::path::{Path, PathBuf};

use crate::rangement::DOSSIER_PRINCIPAL;

/// Un endroit proposé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endroit {
    /// « Images », « Documents », « Bureau », ou le nom du disque (« CLE_JEANNINE »).
    pub nom: String,
    /// Une phrase pour la personne : où c'est, et ce qu'il faut savoir.
    pub explication: String,
    /// Le dossier où iront les photos (`…/Photos du téléphone`).
    pub dossier: PathBuf,
    /// Un disque ou une clé : à brancher pour chaque copie.
    pub disque: bool,
}

/// Les dossiers de la personne, déjà trouvés (voir `rangement::dossier_de_la_personne`).
#[derive(Debug, Clone, Default)]
pub struct DossiersDeLaPersonne {
    pub images: Option<PathBuf>,
    pub documents: Option<PathBuf>,
    pub bureau: Option<PathBuf>,
}

/// Les endroits à proposer, dans cet ordre : Images, Documents, Bureau, puis les disques
/// branchés (trouvés dans `racines_des_disques`). `actuel` (l'endroit où vont les photos
/// aujourd'hui) est ajouté en premier s'il n'est aucun de ceux-là.
pub fn endroits_possibles(
    dossiers: &DossiersDeLaPersonne,
    racines_des_disques: &[PathBuf],
    actuel: &Path,
) -> Vec<Endroit> {
    let mut endroits = Vec::new();
    let dossiers_de_la_personne = [
        (
            &dossiers.images,
            "Images",
            "Dans vos images, sur l'ordinateur. C'est le plus simple.",
        ),
        (
            &dossiers.documents,
            "Documents",
            "Dans vos documents, sur l'ordinateur.",
        ),
        (&dossiers.bureau, "Bureau", "Sur le bureau de l'ordinateur."),
    ];
    for (dossier, nom, explication) in dossiers_de_la_personne {
        // Images est toujours proposé (créé à la première copie) ; les autres s'ils existent.
        let Some(dossier) = dossier.as_ref().filter(|d| nom == "Images" || d.is_dir()) else {
            continue;
        };
        endroits.push(Endroit {
            nom: nom.to_owned(),
            explication: explication.to_owned(),
            dossier: dossier.join(DOSSIER_PRINCIPAL),
            disque: false,
        });
    }
    for disque in disques_branches(racines_des_disques) {
        let nom = disque
            .file_name()
            .map(|nom| nom.to_string_lossy().into_owned())
            .unwrap_or_default();
        endroits.push(Endroit {
            explication: format!(
                "Sur le disque « {nom} », branché à l'ordinateur. Il faudra le brancher \
                 à chaque copie."
            ),
            nom,
            dossier: disque.join(DOSSIER_PRINCIPAL),
            disque: true,
        });
    }
    if !endroits.iter().any(|endroit| endroit.dossier == actuel) {
        endroits.insert(
            0,
            Endroit {
                nom: "L'endroit actuel".to_owned(),
                explication: "C'est là que les photos sont rangées aujourd'hui.".to_owned(),
                dossier: actuel.to_path_buf(),
                disque: false,
            },
        );
    }
    endroits
}

/// Les disques et clés branchés : les dossiers dans `/media/<nom>` (et `/run/media/<nom>`),
/// triés par nom. Les dossiers cachés sont ignorés.
fn disques_branches(racines: &[PathBuf]) -> Vec<PathBuf> {
    let mut disques: Vec<PathBuf> = racines
        .iter()
        .filter_map(|racine| fs::read_dir(racine).ok())
        .flatten()
        .filter_map(Result::ok)
        .filter(|entree| !entree.file_name().to_string_lossy().starts_with('.'))
        .map(|entree| entree.path())
        .filter(|chemin| chemin.is_dir())
        .collect();
    disques.sort();
    disques
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DossierTemporaire(PathBuf);

    impl DossierTemporaire {
        fn nouveau(nom: &str) -> Self {
            let chemin = std::env::temp_dir().join(format!(
                "boite-a-photos-test-endroits-{nom}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&chemin);
            fs::create_dir_all(&chemin).unwrap();
            Self(chemin)
        }
    }

    impl Drop for DossierTemporaire {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn dossiers_puis_disques() {
        let base = DossierTemporaire::nouveau("normal");
        let maison = base.0.join("jeannine");
        let media = base.0.join("media");
        fs::create_dir_all(maison.join("Documents")).unwrap();
        fs::create_dir_all(media.join("CLE_JEANNINE")).unwrap();
        fs::create_dir_all(media.join("DISQUE")).unwrap();
        fs::create_dir_all(media.join(".cache")).unwrap();
        let dossiers = DossiersDeLaPersonne {
            // Images n'existe pas encore : il est quand même proposé.
            images: Some(maison.join("Images")),
            documents: Some(maison.join("Documents")),
            // Pas de dossier Bureau : il n'est pas proposé.
            bureau: Some(maison.join("Bureau")),
        };
        let actuel = maison.join("Images").join(DOSSIER_PRINCIPAL);
        let endroits =
            endroits_possibles(&dossiers, &[media.clone(), base.0.join("absent")], &actuel);
        let noms: Vec<_> = endroits.iter().map(|e| e.nom.as_str()).collect();
        assert_eq!(noms, ["Images", "Documents", "CLE_JEANNINE", "DISQUE"]);
        assert_eq!(endroits[0].dossier, actuel);
        assert!(!endroits[1].disque);
        assert!(endroits[2].disque);
        assert_eq!(
            endroits[2].dossier,
            media.join("CLE_JEANNINE").join(DOSSIER_PRINCIPAL)
        );
        assert!(endroits[2].explication.contains("CLE_JEANNINE"));
    }

    #[test]
    fn l_endroit_actuel_reste_propose() {
        let base = DossierTemporaire::nouveau("actuel");
        let dossiers = DossiersDeLaPersonne {
            images: Some(base.0.join("Images")),
            ..DossiersDeLaPersonne::default()
        };
        // Par exemple un disque débranché, choisi la dernière fois.
        let actuel = PathBuf::from("/media/jeannine/ANCIEN/Photos du téléphone");
        let endroits = endroits_possibles(&dossiers, &[], &actuel);
        assert_eq!(endroits.len(), 2);
        assert_eq!(endroits[0].nom, "L'endroit actuel");
        assert_eq!(endroits[0].dossier, actuel);
        assert_eq!(endroits[1].nom, "Images");
    }
}
