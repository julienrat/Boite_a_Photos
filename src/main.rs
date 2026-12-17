//! Point d'entrée : crée la fenêtre Slint et la relie à la logique (`boite_a_photos`).
//!
//! Règle : le fil de l'interface ne doit **jamais** être bloqué.
//! Tout travail long (lister, copier, lire une photo) part dans un fil séparé, et
//! l'interface est mise à jour avec `upgrade_in_event_loop`.
//!
//! Trois fils tournent en permanence :
//! - l'interface ;
//! - la **surveillance du téléphone** (toutes les 2 s) : branché, autorisé, débranché ;
//! - le **chargeur de vignettes** : il lit les vignettes que l'écran demande, les dernières
//!   demandées d'abord (celles qu'on regarde après avoir fait défiler).

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use boite_a_photos::bibliotheque::{
    GroupeDuMois, LigneDeGrille as Ligne, PhotoDeLaBoite, grouper_par_mois, lignes_de_grille,
    photos_a_copier, photos_sur_ordinateur, rassembler, titre_du_mois,
};
use boite_a_photos::bureau::{self, GsettingsDuBureau};
use boite_a_photos::copie::{
    copie_sur_ordinateur, copier_photos, est_deja_copiee, nouvelles_photos,
};
use boite_a_photos::doublons::{self, MemoireDesEmpreintes};
use boite_a_photos::endroits::{DossiersDeLaPersonne, Endroit, endroits_possibles};
use boite_a_photos::installation::{self, CeQuiManque};
use boite_a_photos::menage::{SansCopie, enlever_plusieurs};
use boite_a_photos::poubelle::{self, PhotoALaPoubelle};
use boite_a_photos::rangement;
use boite_a_photos::reglages::{Reglages, SorteDeTelephone, dossier_des_reglages};
use boite_a_photos::telephone::mtp::TelephoneMtp;
use boite_a_photos::telephone::{ErreurTelephone, Presence, Telephone};
use boite_a_photos::vignettes::{self, Format};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};

/// Code généré par Slint à partir de `ui/app.slint`.
/// Il contient ses propres `unwrap()` : on les autorise ici seulement,
/// la règle reste active pour tout le reste du programme.
mod interface {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    slint::include_modules!();
}

use interface::{
    AppWindow, Appli, Ecran, EndroitAffiche, EtatCopie, EtatTelephone, LigneDeGrille,
    PhotoAffichee, PhotoDeLaPoubelle, Theme,
};

/// Une image prête à envoyer au fil de l'interface.
type Tampon = SharedPixelBuffer<Rgb8Pixel>;

/// Nombre de photos montrées en éventail sur le bouton « Copier » de l'accueil.
const PHOTOS_EN_APERCU: usize = 3;

/// Les vignettes prêtes sont envoyées à l'interface par paquets : dès que plus rien
/// n'est demandé, ou au plus tard toutes les `ATTENTE_PAQUET`.
const ATTENTE_PAQUET: Duration = Duration::from_millis(150);

/// Fréquence de la surveillance du téléphone.
const SURVEILLANCE: Duration = Duration::from_secs(2);

/// Le titre de la fenêtre (celui de `ui/app.slint`) : sert à la ramener devant.
const TITRE_DE_LA_FENETRE: &str = "La Boîte à Photos";

/// Ce que les fils de travail partagent.
struct Boite {
    telephone: Arc<dyn Telephone>,
    /// Où ranger les photos (`…/Photos du téléphone` par défaut ; la personne peut en
    /// choisir un autre).
    racine: Mutex<PathBuf>,
    /// La photo ouverte dans la visionneuse (ses clés) : après une actualisation, on la
    /// retrouve dans la nouvelle liste pour rester dessus.
    photo_ouverte: Mutex<Vec<String>>,
    /// Les photos montrées, dans l'ordre de `Appli.photos`.
    photos: Mutex<Vec<PhotoDeLaBoite>>,
    /// Change à chaque nouvelle liste : les vignettes d'une ancienne liste sont ignorées.
    generation: AtomicU64,
    /// Change à chaque photo ouverte : une grande photo arrivée trop tard est ignorée.
    photo_demandee: AtomicU64,
    /// Les mois de « Mes photos » (positions dans `photos`).
    mois: Mutex<Vec<GroupeDuMois>>,
    /// Les mois du choix (positions dans `Appli.a-choisir`).
    mois_a_choisir: Mutex<Vec<GroupeDuMois>>,
    /// Les mois du choix que la personne a repliés (par leur titre).
    mois_replies: Mutex<HashSet<String>>,
    /// Les photos du téléphone en double (positions dans `photos`) : cachées du choix,
    /// sauf si la personne demande à les voir.
    doubles: Mutex<HashSet<usize>>,
    /// La personne a demandé à voir aussi les photos en double.
    montrer_doubles: AtomicBool,
    /// Empreintes des photos du téléphone (recherche des doubles), gardées d'une
    /// actualisation à l'autre : la recherche n'est longue que la première fois.
    empreintes: Mutex<MemoireDesEmpreintes>,
    /// Les endroits proposés sur l'écran « Où ranger les photos ? », dans l'ordre de
    /// `Appli.endroits`.
    endroits: Mutex<Vec<Endroit>>,
    /// Les photos de la dernière copie (leur chemin sur le téléphone) : « Faire de la
    /// place » propose d'enlever exactement celles-là.
    dernieres_copiees: Mutex<Vec<String>>,
    /// La poubelle de l'ordinateur (photos enlevées sans être rangées, 30 jours).
    dossier_poubelle: PathBuf,
    /// Son contenu, dans l'ordre de `Appli.poubelle`.
    poubelle: Mutex<Vec<PhotoALaPoubelle>>,
    /// Photos par ligne dans les grilles (dépend de la largeur de la fenêtre).
    colonnes: AtomicUsize,
    /// Vignettes demandées par l'écran (la dernière en premier).
    demandes: Mutex<Demandes>,
    /// Réveille le chargeur de vignettes.
    signal: Condvar,
}

/// File des vignettes à charger.
#[derive(Default)]
struct Demandes {
    /// Positions dans `photos` ; on sert la dernière arrivée d'abord.
    a_faire: Vec<usize>,
    /// Déjà chargées ou en cours : jamais deux fois la même.
    deja: HashSet<usize>,
}

fn main() -> Result<(), slint::PlatformError> {
    // Le gestionnaire de fichiers ne doit pas s'ouvrir par-dessus la Boîte quand le
    // téléphone est branché (réglages du bureau remis comme avant à la fermeture).
    let bureau_calme =
        thread::spawn(|| bureau::calmer(&GsettingsDuBureau, dossier_des_reglages().as_deref()));
    let fenetre = AppWindow::new()?;
    let reglages = dossier_des_reglages()
        .map(|dossier| Reglages::lire(&dossier))
        .unwrap_or_default();
    // La taille du texte choisie la dernière fois est reprise tout de suite.
    fenetre.global::<Theme>().set_zoom(reglages.zoom());
    let boite = Arc::new(Boite {
        telephone: Arc::new(TelephoneMtp::nouveau()),
        racine: Mutex::new(dossier_destination(&reglages)),
        photo_ouverte: Mutex::new(Vec::new()),
        photos: Mutex::new(Vec::new()),
        generation: AtomicU64::new(0),
        photo_demandee: AtomicU64::new(0),
        mois: Mutex::new(Vec::new()),
        mois_a_choisir: Mutex::new(Vec::new()),
        mois_replies: Mutex::new(HashSet::new()),
        doubles: Mutex::new(HashSet::new()),
        montrer_doubles: AtomicBool::new(false),
        empreintes: Mutex::new(MemoireDesEmpreintes::default()),
        endroits: Mutex::new(Vec::new()),
        dernieres_copiees: Mutex::new(Vec::new()),
        dossier_poubelle: poubelle::dossier_de_la_poubelle().unwrap_or_else(|| {
            eprintln!("Dossier personnel introuvable : poubelle dans le dossier courant.");
            PathBuf::from(".poubelle-boite-a-photos")
        }),
        poubelle: Mutex::new(Vec::new()),
        colonnes: AtomicUsize::new(6),
        demandes: Mutex::new(Demandes::default()),
        signal: Condvar::new(),
    });
    let appli = fenetre.global::<Appli>();

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_copier(move || copier(&b, f.clone()));

    let f = fenetre.as_weak();
    appli.on_basculer_choix(move |index| {
        if let Some(fenetre) = f.upgrade() {
            changer_choix(&fenetre, |position, choisie| {
                if position == usize::try_from(index).unwrap_or(usize::MAX) {
                    !choisie
                } else {
                    choisie
                }
            });
        }
    });

    let f = fenetre.as_weak();
    appli.on_tout_choisir(move |tout| {
        if let Some(fenetre) = f.upgrade() {
            changer_choix(&fenetre, |_, _| tout);
        }
    });

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_voir_photo(move |index| voir_photo(&b, &f, index));

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_regarder_video(move |index| regarder_la_video(&b, f.clone(), index));

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_basculer_doubles(move || {
        let montrer = !b.montrer_doubles.fetch_xor(true, Ordering::SeqCst);
        if let Some(fenetre) = f.upgrade() {
            fenetre.global::<Appli>().set_montrer_doubles(montrer);
            refaire_le_choix(&b, &fenetre);
        }
    });

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_basculer_mois(move |titre| {
        let titre = titre.to_string();
        {
            let mut replies = verrou(&b.mois_replies);
            if !replies.remove(&titre) {
                replies.insert(titre);
            }
        }
        if let Some(fenetre) = f.upgrade() {
            refaire_les_grilles(&b, &fenetre);
        }
    });

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_enlever_choisies(move |copier_d_abord| {
        let mode = if copier_d_abord {
            SansCopie::CopierDAbord
        } else {
            SansCopie::Poubelle
        };
        enlever_les_choisies(&b, f.clone(), mode);
    });

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_copier_photo(move |index| copier_une_photo(&b, f.clone(), index));

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_enlever_photo(move |index, copier_d_abord| {
        let mode = if copier_d_abord {
            SansCopie::CopierDAbord
        } else {
            SansCopie::Poubelle
        };
        enlever_une_photo(&b, f.clone(), index, mode);
    });

    let f = fenetre.as_weak();
    appli.on_preparer_verification(move || {
        if let Some(fenetre) = f.upgrade() {
            let appli = fenetre.global::<Appli>();
            let a_verifier: Vec<i32> = appli
                .get_photos()
                .iter()
                .enumerate()
                .filter(|(_, ligne)| ligne.sur_telephone && ligne.choisie)
                .map(|(index, _)| entier(index))
                .collect();
            appli.set_a_verifier(ModelRc::from(Rc::new(VecModel::from(a_verifier))));
        }
    });

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_faire_de_la_place(move || {
        if let Some(fenetre) = f.upgrade() {
            choisir_les_dernieres_copiees(&b, &fenetre);
        }
    });

    appli.on_garder_taille_du_texte(|zoom| {
        thread::spawn(move || {
            modifier_les_reglages(|reglages| reglages.taille_du_texte = Some(zoom))
        });
    });

    // Les consignes de branchement du bon téléphone, dès l'ouverture.
    appli.set_sorte_de_telephone(match reglages.telephone {
        SorteDeTelephone::Android => interface::SorteDeTelephone::Android,
        SorteDeTelephone::Iphone => interface::SorteDeTelephone::Iphone,
    });
    appli.on_garder_sorte_de_telephone(|sorte| {
        let sorte = match sorte {
            interface::SorteDeTelephone::Android => SorteDeTelephone::Android,
            interface::SorteDeTelephone::Iphone => SorteDeTelephone::Iphone,
        };
        thread::spawn(move || modifier_les_reglages(|reglages| reglages.telephone = sorte));
    });

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_ouvrir_endroits(move || ouvrir_les_endroits(&b, f.clone()));
    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_choisir_endroit(move |index| choisir_l_endroit(&b, f.clone(), index));
    appli.set_destination(chemin_lisible(&boite.racine()).into());

    // Ce qui manquerait à l'ordinateur pour lire le téléphone (bureau sans gvfs…) : l'accueil
    // le dit, avec la commande à donner à un proche.
    let f = fenetre.as_weak();
    thread::spawn(move || {
        let manque = installation::chercher();
        if manque != CeQuiManque::default() {
            eprintln!("Il manque à l'ordinateur : {manque:?}");
        }
        let android = CeQuiManque::message_pour_un_proche(&manque.android);
        let iphone = CeQuiManque::message_pour_un_proche(&manque.iphone);
        let _ = f.upgrade_in_event_loop(move |fenetre| {
            let appli = fenetre.global::<Appli>();
            appli.set_manque_android(android.into());
            appli.set_manque_iphone(iphone.into());
        });
    });

    let b = Arc::clone(&boite);
    appli.on_vignette_demandee(move |index| {
        if let Ok(index) = usize::try_from(index) {
            demander_vignette(&b, index);
        }
    });

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_colonnes_changees(move |colonnes| {
        let colonnes = usize::try_from(colonnes).unwrap_or(1).max(1);
        if b.colonnes.swap(colonnes, Ordering::SeqCst) != colonnes {
            if let Some(fenetre) = f.upgrade() {
                refaire_les_grilles(&b, &fenetre);
            }
        }
    });

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    thread::spawn(move || charger_les_vignettes(&b, &f));

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    thread::spawn(move || surveiller_le_telephone(&b, &f));

    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    appli.on_remettre(move |index| remettre_de_la_poubelle(&b, f.clone(), index));

    // Au démarrage : les photos jetées il y a plus de 30 jours disparaissent pour de bon.
    let (b, f) = (Arc::clone(&boite), fenetre.as_weak());
    thread::spawn(move || {
        match poubelle::vider_les_anciennes(&b.dossier_poubelle, std::time::SystemTime::now()) {
            Ok(0) => {}
            Ok(n) => eprintln!("Poubelle : {n} photo(s) de plus de 30 jours enlevée(s)."),
            Err(erreur) => eprintln!("Poubelle : {erreur}"),
        }
        actualiser_la_poubelle(&b, f);
    });

    let resultat = fenetre.run();
    // Les réglages du bureau, comme avant.
    if let Ok(modifies) = bureau_calme.join() {
        bureau::remettre(
            &GsettingsDuBureau,
            dossier_des_reglages().as_deref(),
            &modifies,
        );
    }
    resultat
}

impl Boite {
    fn racine(&self) -> PathBuf {
        verrou(&self.racine).clone()
    }
}

/// L'endroit choisi par la personne (gardé dans les réglages), sinon
/// `Images › Photos du téléphone`.
fn dossier_destination(reglages: &Reglages) -> PathBuf {
    if let Some(dossier) = &reglages.destination {
        return dossier.clone();
    }
    rangement::racine_des_photos().unwrap_or_else(|| {
        // Sans dossier personnel (cas très improbable) : à côté du programme.
        eprintln!("Dossier personnel introuvable : les photos iront dans le dossier courant.");
        PathBuf::from(rangement::DOSSIER_PRINCIPAL)
    })
}

/// Change un réglage et l'enregistre ; les autres réglages sont conservés.
fn modifier_les_reglages(changement: impl FnOnce(&mut Reglages)) {
    let Some(dossier) = dossier_des_reglages() else {
        return;
    };
    let mut reglages = Reglages::lire(&dossier);
    changement(&mut reglages);
    if let Err(erreur) = reglages.ecrire(&dossier) {
        eprintln!("Réglages non enregistrés : {erreur}");
    }
}

/// « Faire de la place » (après une copie) : choisit exactement les photos qui viennent
/// d'être copiées, et rien d'autre, puis prépare l'écran « Vérifier avant d'enlever ».
/// La liste à l'écran peut ne pas être encore relue : la copie de chacune est vérifiée
/// sur le disque avant de la dire à l'abri (et `menage` la revérifiera, octet par octet).
fn choisir_les_dernieres_copiees(boite: &Boite, fenetre: &AppWindow) {
    let copiees = verrou(&boite.dernieres_copiees).clone();
    let racine = boite.racine();
    let photos = verrou(&boite.photos);
    let appli = fenetre.global::<Appli>();
    let modele = appli.get_photos();
    let mut a_verifier = Vec::new();
    let mut a_copier = 0;
    for position in 0..modele.row_count() {
        let Some(mut ligne) = modele.row_data(position) else {
            continue;
        };
        let sur_le_telephone = photos
            .get(position)
            .and_then(|photo| photo.telephone.as_ref());
        let choisie = match sur_le_telephone {
            Some(photo) if copiees.contains(&photo.chemin) => {
                if !ligne.a_l_abri && copie_sur_ordinateur(&racine, photo).is_some() {
                    ligne.a_l_abri = true;
                }
                true
            }
            _ => false,
        };
        if choisie {
            a_verifier.push(entier(position));
            a_copier += usize::from(!ligne.a_l_abri);
        }
        if ligne.choisie != choisie || choisie {
            ligne.choisie = choisie;
            modele.set_row_data(position, ligne);
        }
    }
    appli.set_nombre_choisies(entier(a_verifier.len()));
    appli.set_choisies_a_copier(entier(a_copier));
    appli.set_a_verifier(ModelRc::from(Rc::new(VecModel::from(a_verifier))));
}

/// Regarde le téléphone toutes les 2 secondes. Dès qu'il apparaît, est autorisé ou
/// disparaît, tout est actualisé : pas besoin de cliquer sur quoi que ce soit.
fn surveiller_le_telephone(boite: &Arc<Boite>, fenetre: &slint::Weak<AppWindow>) {
    let mut avant: Option<Presence> = None;
    loop {
        let maintenant = boite.telephone.presence();
        if avant != Some(maintenant) {
            // Le téléphone vient d'apparaître : si une fenêtre (gestionnaire de fichiers)
            // s'est ouverte par-dessus, la Boîte revient devant.
            if avant.is_some() && maintenant != Presence::Absent {
                bureau::ramener_devant(TITRE_DE_LA_FENETRE);
            }
            // Le dire tout de suite ; la liste des photos suit (quelques secondes).
            let _ = fenetre.upgrade_in_event_loop(move |f| {
                let appli = f.global::<Appli>();
                match maintenant {
                    Presence::Pret => {
                        appli.set_telephone(EtatTelephone::Branche);
                        appli.set_lecture_en_cours(true);
                    }
                    Presence::Verrouille => appli.set_telephone(EtatTelephone::Recherche),
                    Presence::Absent => {}
                }
            });
            actualiser(boite, fenetre.clone());
            avant = Some(maintenant);
        }
        thread::sleep(SURVEILLANCE);
    }
}

/// Regarde le téléphone et l'ordinateur, puis met à jour l'accueil et les grilles.
/// Les vignettes sont chargées ensuite, à la demande de l'écran.
fn actualiser(boite: &Arc<Boite>, fenetre: slint::Weak<AppWindow>) {
    let boite = Arc::clone(boite);
    thread::spawn(move || {
        let sur_telephone = boite.telephone.lister_photos();
        let racine = boite.racine();
        let sur_ordinateur = photos_sur_ordinateur(&racine).unwrap_or_else(|erreur| {
            eprintln!("Lecture de {} impossible : {erreur}", racine.display());
            Vec::new()
        });
        let (etat, photos_du_telephone, message) = match sur_telephone {
            Ok(photos) => (EtatTelephone::Branche, photos, String::new()),
            // Pas branché : les étapes à l'écran le disent déjà, pas besoin de le répéter.
            Err(ErreurTelephone::PasBranche) => (EtatTelephone::Absent, Vec::new(), String::new()),
            Err(erreur) => (
                EtatTelephone::Absent,
                Vec::new(),
                erreur.message_pour_utilisateur(),
            ),
        };
        // Les photos en double sur le téléphone (la première fois, cela peut prendre un
        // moment : l'accueil dit « Je regarde quelles photos sont nouvelles »).
        let chemins_doubles = {
            let mut memoire = verrou(&boite.empreintes);
            let groupes =
                doublons::chercher(boite.telephone.as_ref(), &photos_du_telephone, &mut memoire);
            doublons::chemins_a_cacher(&groupes, &photos_du_telephone, |photo| {
                est_deja_copiee(&racine, photo)
            })
        };
        let toutes = rassembler(sur_ordinateur, &photos_du_telephone, &racine);
        let groupes = grouper_par_mois(&toutes);
        let doubles: HashSet<usize> = toutes
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.telephone
                    .as_ref()
                    .is_some_and(|photo| chemins_doubles.contains(&photo.chemin))
            })
            .map(|(index, _)| index)
            .collect();
        let nombre_doubles = doubles.len();

        // Données simples (envoyables d'un fil à l'autre) ; les modèles Slint sont créés
        // dans le fil de l'interface.
        let lignes: Vec<(bool, bool, String, bool)> = toutes
            .iter()
            .map(|p| {
                let mois = titre_du_mois(p.annee, p.mois);
                (
                    p.est_a_l_abri(),
                    p.est_sur_le_telephone(),
                    mois,
                    p.est_une_video(),
                )
            })
            .collect();
        // Pas encore copiées (accueil, bouton Copier), sans compter les doubles.
        let nouvelles: Vec<i32> = toutes
            .iter()
            .enumerate()
            .filter(|(index, p)| !p.est_a_l_abri() && !doubles.contains(index))
            .map(|(index, _)| entier(index))
            .collect();
        let nombre_sur_telephone = photos_du_telephone.len();

        let b = Arc::clone(&boite);
        let _ = fenetre.upgrade_in_event_loop(move |fenetre| {
            // Nouvelle liste : les anciennes demandes de vignettes n'ont plus de sens.
            b.generation.fetch_add(1, Ordering::SeqCst);
            *verrou(&b.photos) = toutes;
            *verrou(&b.mois) = groupes;
            *verrou(&b.doubles) = doubles;
            *verrou(&b.demandes) = Demandes::default();

            let appli = fenetre.global::<Appli>();
            let photos: Vec<PhotoAffichee> = lignes
                .into_iter()
                .map(|(a_l_abri, sur_telephone, mois, video)| PhotoAffichee {
                    vignette: Image::default(),
                    a_l_abri,
                    sur_telephone,
                    // Au départ, rien n'est choisi : la personne touche les photos qu'elle
                    // veut, ou « Tout choisir » (retour d'essai du 17/12/2026).
                    choisie: false,
                    mois: mois.into(),
                    video,
                })
                .collect();
            appli.set_photos(ModelRc::from(Rc::new(VecModel::from(photos))));
            appli.set_nouvelles_photos(entier(nouvelles.len()));
            appli.set_nombre_choisies(0);
            appli.set_choisies_a_copier(0);
            let apercu: Vec<i32> = nouvelles.iter().copied().take(PHOTOS_EN_APERCU).collect();
            appli.set_apercu_nouvelles(ModelRc::from(Rc::new(VecModel::from(apercu))));
            appli.set_photos_en_double(entier(nombre_doubles));
            appli.set_photos_sur_telephone(entier(nombre_sur_telephone));
            appli.set_message_telephone(message.into());
            appli.set_telephone(etat);
            appli.set_lecture_en_cours(false);
            refaire_le_choix(&b, &fenetre);
            rester_sur_la_photo_ouverte(&b, &fenetre);
        });
    });
}

/// L'écran montre la case `index` sans vignette : on la met en tête de la file.
fn demander_vignette(boite: &Boite, index: usize) {
    let mut demandes = verrou(&boite.demandes);
    if !demandes.deja.contains(&index) {
        demandes.a_faire.retain(|&deja| deja != index);
        demandes.a_faire.push(index);
        boite.signal.notify_one();
    }
}

/// Fil du chargeur : sert les demandes de vignettes, la plus récente d'abord, et envoie
/// les vignettes prêtes à l'interface par paquets.
fn charger_les_vignettes(boite: &Arc<Boite>, fenetre: &slint::Weak<AppWindow>) {
    let mut paquet: Vec<(usize, Tampon)> = Vec::new();
    let mut generation_du_paquet = boite.generation.load(Ordering::SeqCst);
    let mut dernier_envoi = Instant::now();
    loop {
        // Prochaine demande (on attend s'il n'y en a pas, en envoyant ce qui est prêt).
        let index = {
            let mut demandes = verrou(&boite.demandes);
            loop {
                if let Some(index) = demandes.a_faire.pop() {
                    demandes.deja.insert(index);
                    break index;
                }
                if !paquet.is_empty() {
                    drop(demandes);
                    envoyer_les_vignettes(
                        boite,
                        std::mem::take(&mut paquet),
                        generation_du_paquet,
                        fenetre,
                    );
                    dernier_envoi = Instant::now();
                    demandes = verrou(&boite.demandes);
                    continue;
                }
                demandes = boite
                    .signal
                    .wait(demandes)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };

        let generation = boite.generation.load(Ordering::SeqCst);
        if generation != generation_du_paquet {
            paquet.clear(); // Vignettes d'une ancienne liste : inutiles.
            generation_du_paquet = generation;
        }
        let Some(photo) = verrou(&boite.photos).get(index).cloned() else {
            continue;
        };
        match lire_la_vignette(boite, &photo) {
            Ok(tampon) => paquet.push((index, tampon)),
            Err(detail) => eprintln!("Vignette de « {} » impossible : {detail}", photo.nom),
        }
        if dernier_envoi.elapsed() >= ATTENTE_PAQUET {
            envoyer_les_vignettes(
                boite,
                std::mem::take(&mut paquet),
                generation_du_paquet,
                fenetre,
            );
            dernier_envoi = Instant::now();
        }
    }
}

/// Vignette d'une photo : sa petite image EXIF si possible (rapide), sinon toute la photo.
fn lire_la_vignette(boite: &Boite, photo: &PhotoDeLaBoite) -> Result<Tampon, String> {
    // Une vidéo : une image tirée de son début.
    if photo.est_une_video() {
        return lire_la_photo(boite, photo, Format::Carree(vignettes::COTE_VIGNETTE));
    }
    // La copie de l'ordinateur d'abord : bien plus rapide que le câble.
    if let Some(chemin) = &photo.ordinateur {
        return vignettes::vignette_de_fichier(chemin, vignettes::COTE_VIGNETTE)
            .map(|image| vers_tampon(&image))
            .map_err(|erreur| erreur.detail);
    }
    let Some(sur_le_telephone) = &photo.telephone else {
        return Err("photo sans emplacement".into());
    };
    match petite_image_du_telephone(boite, sur_le_telephone) {
        Some(tampon) => Ok(tampon),
        None => lire_la_photo(boite, photo, Format::Carree(vignettes::COTE_VIGNETTE)),
    }
}

/// Pose un paquet de vignettes dans `Appli.photos`, en une seule fois.
fn envoyer_les_vignettes(
    boite: &Arc<Boite>,
    paquet: Vec<(usize, Tampon)>,
    generation: u64,
    fenetre: &slint::Weak<AppWindow>,
) {
    if paquet.is_empty() {
        return;
    }
    let boite = Arc::clone(boite);
    let _ = fenetre.upgrade_in_event_loop(move |fenetre| {
        if boite.generation.load(Ordering::SeqCst) != generation {
            return;
        }
        let modele = fenetre.global::<Appli>().get_photos();
        for (index, tampon) in paquet {
            if let Some(mut ligne) = modele.row_data(index) {
                ligne.vignette = Image::from_rgb8(tampon);
                modele.set_row_data(index, ligne);
            }
        }
    });
}

/// Remplit le choix (`Appli.a-choisir` et ses mois) : toutes les photos du téléphone,
/// copiées ou non, sauf les doubles (à moins que la personne ait demandé à les voir).
/// Un double qui vient d'être caché n'est plus choisi.
fn refaire_le_choix(boite: &Boite, fenetre: &AppWindow) {
    let montrer_doubles = boite.montrer_doubles.load(Ordering::SeqCst);
    let (a_choisir, mois) = {
        let photos = verrou(&boite.photos);
        let doubles = verrou(&boite.doubles);
        photos_a_choisir(&photos, &doubles, montrer_doubles)
    };
    *verrou(&boite.mois_a_choisir) = mois;
    let appli = fenetre.global::<Appli>();
    appli.set_montrer_doubles(montrer_doubles);
    appli.set_a_choisir(ModelRc::from(Rc::new(VecModel::from(a_choisir))));
    changer_choix(fenetre, |_, choisie| choisie);
    refaire_les_grilles(boite, fenetre);
}

/// Les photos du téléphone montrées dans le choix (positions dans `photos`), et leurs mois
/// (positions dans cette liste-là).
fn photos_a_choisir(
    photos: &[PhotoDeLaBoite],
    doubles: &HashSet<usize>,
    montrer_doubles: bool,
) -> (Vec<i32>, Vec<GroupeDuMois>) {
    let positions: Vec<usize> = photos
        .iter()
        .enumerate()
        .filter(|(index, p)| {
            p.est_sur_le_telephone() && (montrer_doubles || !doubles.contains(index))
        })
        .map(|(index, _)| index)
        .collect();
    let montrees: Vec<PhotoDeLaBoite> = positions
        .iter()
        .map(|&index| photos[index].clone())
        .collect();
    (
        positions.into_iter().map(entier).collect(),
        grouper_par_mois(&montrees),
    )
}

/// Redécoupe les grilles de « Mes photos » et du choix selon le nombre de colonnes.
fn refaire_les_grilles(boite: &Boite, fenetre: &AppWindow) {
    let colonnes = boite.colonnes.load(Ordering::SeqCst);
    let vers_slint = |lignes: Vec<Ligne>| -> ModelRc<LigneDeGrille> {
        let lignes: Vec<LigneDeGrille> = lignes
            .into_iter()
            .map(|ligne| match ligne {
                Ligne::Mois {
                    titre,
                    resume,
                    replie,
                } => LigneDeGrille {
                    titre: titre.into(),
                    resume: resume.into(),
                    replie,
                    debut: 0,
                    nombre: 0,
                },
                Ligne::Photos { debut, nombre } => LigneDeGrille {
                    titre: "".into(),
                    resume: "".into(),
                    replie: false,
                    debut: entier(debut),
                    nombre: entier(nombre),
                },
            })
            .collect();
        ModelRc::from(Rc::new(VecModel::from(lignes)))
    };
    let appli = fenetre.global::<Appli>();
    let aucun = HashSet::new();
    appli.set_lignes_photos(vers_slint(lignes_de_grille(
        &verrou(&boite.mois),
        colonnes,
        &aucun,
        false,
    )));
    appli.set_lignes_choix(vers_slint(lignes_de_grille(
        &verrou(&boite.mois_a_choisir),
        colonnes,
        &verrou(&boite.mois_replies),
        true,
    )));
}

/// Image du module `vignettes` → tampon pour Slint.
fn vers_tampon(image: &image::RgbImage) -> Tampon {
    SharedPixelBuffer::clone_from_slice(image.as_raw(), image.width(), image.height())
}

/// La petite image EXIF d'une photo du téléphone, en ne lisant que son début.
fn petite_image_du_telephone(
    boite: &Boite,
    photo: &boite_a_photos::telephone::PhotoDuTelephone,
) -> Option<Tampon> {
    let debut = boite
        .telephone
        .lire_debut(photo, vignettes::DEBUT_A_LIRE)
        .ok()?;
    let image =
        vignettes::depuis_petite_image_exif(&debut, Format::Carree(vignettes::COTE_VIGNETTE))?;
    Some(vers_tampon(&image))
}

/// Change le choix de chaque photo du téléphone : `regle(position, choisie_avant)`.
/// Puis recompte les photos choisies.
fn changer_choix(fenetre: &AppWindow, regle: impl Fn(usize, bool) -> bool) {
    let appli = fenetre.global::<Appli>();
    let modele = appli.get_photos();
    // Seulement les photos montrées dans le choix : un double caché n'est jamais choisi.
    let montrees: HashSet<usize> = appli
        .get_a_choisir()
        .iter()
        .filter_map(|index| usize::try_from(index).ok())
        .collect();
    let (mut nombre, mut a_copier) = (0, 0);
    for position in 0..modele.row_count() {
        let Some(mut ligne) = modele.row_data(position) else {
            continue;
        };
        if !ligne.sur_telephone {
            continue;
        }
        let choisie = montrees.contains(&position) && regle(position, ligne.choisie);
        if choisie != ligne.choisie {
            ligne.choisie = choisie;
            modele.set_row_data(position, ligne.clone());
        }
        nombre += usize::from(choisie);
        a_copier += usize::from(choisie && !ligne.a_l_abri);
    }
    appli.set_nombre_choisies(entier(nombre));
    appli.set_choisies_a_copier(entier(a_copier));
}

/// Lit une photo entière (sur l'ordinateur ou sur le téléphone), réduite selon `format`.
fn lire_la_photo(boite: &Boite, photo: &PhotoDeLaBoite, format: Format) -> Result<Tampon, String> {
    // Une vidéo n'est jamais lue entière : une image est tirée de son début (sur
    // l'ordinateur, ou sur le téléphone à travers gvfs).
    if photo.est_une_video() {
        let chemin = photo.chemin_a_lire().ok_or("vidéo sans emplacement")?;
        let image =
            vignettes::image_d_une_video(&chemin, format).map_err(|erreur| erreur.detail)?;
        return Ok(vers_tampon(&image));
    }
    let image = match (&photo.ordinateur, &photo.telephone) {
        (Some(chemin), _) => vignettes::depuis_fichier(chemin, format),
        (None, Some(sur_le_telephone)) => {
            let octets = boite
                .telephone
                .lire_photo(sur_le_telephone)
                .map_err(|erreur| format!("{erreur:?}"))?;
            vignettes::depuis_octets(&octets, format)
        }
        (None, None) => return Err("photo sans emplacement".into()),
    }
    .map_err(|erreur| erreur.detail)?;
    Ok(vers_tampon(&image))
}

/// Ouvre la photo `index` dans la visionneuse : la vignette tout de suite,
/// puis la photo en grand dès qu'elle est lue.
fn voir_photo(boite: &Arc<Boite>, fenetre: &slint::Weak<AppWindow>, index: i32) {
    let Some(fenetre_forte) = fenetre.upgrade() else {
        return;
    };
    let appli = fenetre_forte.global::<Appli>();
    let modele = appli.get_photos();
    let Some(position) = usize::try_from(index)
        .ok()
        .filter(|&i| i < modele.row_count())
    else {
        return;
    };
    if appli.get_index_photo() != index {
        appli.set_message_visionneuse("".into());
    }
    appli.set_index_photo(index);
    if let Some(ligne) = modele.row_data(position) {
        appli.set_grande_photo(ligne.vignette);
    }

    let Some(photo) = verrou(&boite.photos).get(position).cloned() else {
        return;
    };
    *verrou(&boite.photo_ouverte) = photo.cles();
    let demande = boite.photo_demandee.fetch_add(1, Ordering::SeqCst) + 1;
    let (boite, fenetre) = (Arc::clone(boite), fenetre.clone());
    thread::spawn(move || {
        match lire_la_photo(&boite, &photo, Format::Entiere(vignettes::COTE_GRANDE)) {
            Ok(tampon) => {
                let _ = fenetre.upgrade_in_event_loop(move |fenetre| {
                    if boite.photo_demandee.load(Ordering::SeqCst) == demande {
                        fenetre
                            .global::<Appli>()
                            .set_grande_photo(Image::from_rgb8(tampon));
                    }
                });
            }
            Err(detail) => eprintln!("Photo « {} » illisible : {detail}", photo.nom),
        }
    });
}

/// Copie les nouvelles photos, en montrant l'avancement, puis actualise tout.
fn copier(boite: &Arc<Boite>, fenetre: slint::Weak<AppWindow>) {
    if let Some(f) = fenetre.upgrade() {
        let appli = f.global::<Appli>();
        // Un deuxième clic pendant la copie ne relance rien.
        if appli.get_etat_copie() == EtatCopie::EnCours && appli.get_copie_total() > 0 {
            return;
        }
        appli.set_etat_copie(EtatCopie::EnCours);
        appli.set_travail_enlevement(false);
        appli.set_copie_faites(0);
        appli.set_copie_total(0);
        appli.set_place_a_faire(0);
    }
    // Les photos choisies par la personne (lues dans le fil de l'interface).
    let choisies: Vec<bool> = fenetre
        .upgrade()
        .map(|f| {
            f.global::<Appli>()
                .get_photos()
                .iter()
                .map(|ligne| ligne.choisie)
                .collect()
        })
        .unwrap_or_default();
    let choix = photos_a_copier(&verrou(&boite.photos), &choisies);
    // Les vidéos sont longues à copier : l'écran de copie le dit.
    if let Some(f) = fenetre.upgrade() {
        f.global::<Appli>()
            .set_copie_avec_videos(choix.iter().any(|photo| photo.est_une_video()));
    }

    let boite = Arc::clone(boite);
    thread::spawn(move || {
        // Par prudence, on ne recopie pas ce qui serait déjà arrivé entre-temps.
        let racine = boite.racine();
        let a_copier = nouvelles_photos(&racine, &choix);
        let total = entier(a_copier.len());
        let _ = fenetre.upgrade_in_event_loop(move |f| {
            f.global::<Appli>().set_copie_total(total);
        });
        let resultat = copier_photos(boite.telephone.as_ref(), &a_copier, &racine, |faites, _| {
            let faites = entier(faites);
            let _ = fenetre.upgrade_in_event_loop(move |f| {
                f.global::<Appli>().set_copie_faites(faites);
            });
        });

        let (etat, message, chemin) = match resultat {
            Ok(bilan) => {
                let chemin = bilan
                    .mois_le_plus_recent
                    .map(|(annee, mois)| {
                        rangement::chemin_a_montrer(&racine, annee, mois).join(" › ")
                    })
                    .unwrap_or_default();
                (
                    EtatCopie::Terminee,
                    bilan.message_pour_utilisateur(),
                    chemin,
                )
            }
            Err(erreur) => {
                eprintln!("Copie interrompue : {erreur:?}");
                (
                    EtatCopie::Probleme,
                    erreur.message_pour_utilisateur(),
                    String::new(),
                )
            }
        };
        // Tout est à l'abri : on pourra proposer de faire de la place sur le téléphone
        // avec exactement ces photos (celles déjà présentes avant comprises).
        let place_a_faire = if etat == EtatCopie::Terminee {
            *verrou(&boite.dernieres_copiees) =
                choix.iter().map(|photo| photo.chemin.clone()).collect();
            entier(choix.len())
        } else {
            0
        };
        let f = fenetre.clone();
        let _ = fenetre.upgrade_in_event_loop(move |fenetre| {
            let appli = fenetre.global::<Appli>();
            appli.set_copie_message(message.into());
            appli.set_copie_chemin(chemin.into());
            appli.set_place_a_faire(place_a_faire);
            appli.set_etat_copie(etat);
        });
        actualiser(&boite, f);
    });
}

/// Enlève du téléphone les photos choisies (après la confirmation de l'écran de choix),
/// en montrant l'avancement sur l'écran de travail.
fn enlever_les_choisies(boite: &Arc<Boite>, fenetre: slint::Weak<AppWindow>, mode: SansCopie) {
    let Some(f) = fenetre.upgrade() else {
        return;
    };
    let appli = f.global::<Appli>();
    if appli.get_etat_copie() == EtatCopie::EnCours && appli.get_copie_total() > 0 {
        return; // Un travail est déjà en cours.
    }
    let choisies: Vec<bool> = appli
        .get_photos()
        .iter()
        .map(|ligne| ligne.choisie)
        .collect();
    let photos: Vec<_> = verrou(&boite.photos)
        .iter()
        .zip(&choisies)
        .filter(|(_, choisie)| **choisie)
        .filter_map(|(photo, _)| photo.telephone.clone())
        .collect();
    appli.set_travail_enlevement(true);
    appli.set_etat_copie(EtatCopie::EnCours);
    appli.set_copie_faites(0);
    appli.set_copie_total(entier(photos.len()));
    appli.set_place_a_faire(0);
    drop(f);

    let boite = Arc::clone(boite);
    thread::spawn(move || {
        let resultat = enlever_plusieurs(
            boite.telephone.as_ref(),
            &boite.racine(),
            &boite.dossier_poubelle,
            &photos,
            mode,
            |faites, _| {
                let faites = entier(faites);
                let _ = fenetre.upgrade_in_event_loop(move |f| {
                    f.global::<Appli>().set_copie_faites(faites);
                });
            },
        );
        let (etat, message) = match resultat {
            Ok(bilan) => (EtatCopie::Terminee, bilan.message_pour_utilisateur()),
            Err(erreur) => {
                eprintln!("Enlèvement interrompu : {erreur:?}");
                (EtatCopie::Probleme, erreur.message_pour_utilisateur())
            }
        };
        let f = fenetre.clone();
        let _ = fenetre.upgrade_in_event_loop(move |fenetre| {
            let appli = fenetre.global::<Appli>();
            appli.set_copie_message(message.into());
            appli.set_copie_chemin("".into());
            appli.set_etat_copie(etat);
        });
        actualiser_la_poubelle(&boite, f.clone());
        actualiser(&boite, f);
    });
}

/// Après une actualisation, la visionneuse reste sur la même photo (elle a pu changer de
/// place dans la liste : copiée, enlevée du téléphone…).
fn rester_sur_la_photo_ouverte(boite: &Boite, fenetre: &AppWindow) {
    let appli = fenetre.global::<Appli>();
    if appli.get_ecran() != Ecran::Visionneuse {
        return;
    }
    let mut cles = verrou(&boite.photo_ouverte);
    let photos = verrou(&boite.photos);
    let trouvee = photos
        .iter()
        .position(|photo| photo.cles().iter().any(|cle| cles.contains(cle)));
    match trouvee {
        Some(index) => {
            // Ses clés ont pu changer (copiée : elle a maintenant un chemin sur l'ordinateur).
            *cles = photos[index].cles();
            appli.set_index_photo(entier(index));
        }
        // Plus là du tout (téléphone débranché) : retour à « Mes photos ».
        None => {
            appli.set_diaporama(false);
            appli.set_ecran(Ecran::MesPhotos);
        }
    }
}

/// Visionneuse : copie la photo `index` (seulement sur le téléphone) sur l'ordinateur.
fn copier_une_photo(boite: &Arc<Boite>, fenetre: slint::Weak<AppWindow>, index: i32) {
    let Some(photo) = usize::try_from(index)
        .ok()
        .and_then(|i| verrou(&boite.photos).get(i).cloned())
    else {
        return;
    };
    let Some(sur_le_telephone) = photo.telephone.clone().filter(|_| !photo.est_a_l_abri()) else {
        return;
    };
    if let Some(f) = fenetre.upgrade() {
        let appli = f.global::<Appli>();
        appli.set_action_en_cours(true);
        appli.set_message_visionneuse("Je copie la photo sur l'ordinateur…".into());
    }
    let boite = Arc::clone(boite);
    thread::spawn(move || {
        let message = match copier_photos(
            boite.telephone.as_ref(),
            std::slice::from_ref(&sur_le_telephone),
            &boite.racine(),
            |_, _| {},
        ) {
            Ok(_) => "C'est fait ! La photo est à l'abri sur l'ordinateur.".to_owned(),
            Err(erreur) => {
                eprintln!("Copie de « {} » : {erreur:?}", photo.nom);
                erreur.message_pour_utilisateur()
            }
        };
        fin_d_action(&boite, fenetre, message);
    });
}

/// Visionneuse, après la confirmation : enlève la photo `index` du téléphone.
/// Avec une copie sur l'ordinateur : seulement si elle est identique. Sans copie : selon
/// `mode`, copiée d'abord (conseillé) ou perdue (choix confirmé deux fois). Voir `menage`.
fn enlever_une_photo(
    boite: &Arc<Boite>,
    fenetre: slint::Weak<AppWindow>,
    index: i32,
    mode: SansCopie,
) {
    let Some(photo) = usize::try_from(index)
        .ok()
        .and_then(|i| verrou(&boite.photos).get(i).cloned())
    else {
        return;
    };
    let Some(sur_le_telephone) = photo.telephone.clone() else {
        return;
    };
    if let Some(f) = fenetre.upgrade() {
        let appli = f.global::<Appli>();
        appli.set_action_en_cours(true);
        appli.set_message_visionneuse(
            if photo.est_a_l_abri() || mode == SansCopie::CopierDAbord {
                "Je vérifie la copie, puis j'enlève la photo du téléphone…"
            } else {
                "J'enlève la photo du téléphone…"
            }
            .into(),
        );
    }
    let boite = Arc::clone(boite);
    thread::spawn(move || {
        let message = match enlever_plusieurs(
            boite.telephone.as_ref(),
            &boite.racine(),
            &boite.dossier_poubelle,
            std::slice::from_ref(&sur_le_telephone),
            mode,
            |_, _| {},
        ) {
            Ok(bilan) if bilan.a_la_poubelle > 0 => format!(
                "C'est fait. La photo est enlevée du téléphone. Elle attend dans la poubelle : \
                 vous pouvez la remettre pendant {} jours.",
                poubelle::DUREE_EN_JOURS
            ),
            Ok(_) => "C'est fait ! La photo est enlevée du téléphone. Elle reste à l'abri sur \
                      l'ordinateur."
                .to_owned(),
            Err(erreur) => {
                eprintln!("Enlèvement de « {} » : {erreur:?}", photo.nom);
                erreur.message_pour_utilisateur()
            }
        };
        actualiser_la_poubelle(&boite, fenetre.clone());
        fin_d_action(&boite, fenetre, message);
    });
}

/// Relit la poubelle et l'envoie à l'interface, puis ses vignettes une à une.
fn actualiser_la_poubelle(boite: &Arc<Boite>, fenetre: slint::Weak<AppWindow>) {
    let boite = Arc::clone(boite);
    thread::spawn(move || {
        let photos = poubelle::lister(&boite.dossier_poubelle).unwrap_or_else(|erreur| {
            eprintln!("Poubelle illisible : {erreur}");
            Vec::new()
        });
        let maintenant = std::time::SystemTime::now();
        let lignes: Vec<(i32, String)> = photos
            .iter()
            .map(|p| {
                let jours = i32::try_from(p.jours_restants(maintenant)).unwrap_or(0);
                (jours, titre_du_mois(p.annee, p.mois))
            })
            .collect();
        let fichiers: Vec<PathBuf> = photos.iter().map(|p| p.fichier.clone()).collect();
        *verrou(&boite.poubelle) = photos;
        let _ = fenetre.upgrade_in_event_loop(move |fenetre| {
            let lignes: Vec<PhotoDeLaPoubelle> = lignes
                .into_iter()
                .map(|(jours, mois)| PhotoDeLaPoubelle {
                    vignette: Image::default(),
                    jours,
                    mois: mois.into(),
                })
                .collect();
            fenetre
                .global::<Appli>()
                .set_poubelle(ModelRc::from(Rc::new(VecModel::from(lignes))));
        });
        // La poubelle est petite : ses vignettes sont lues tout de suite, une à une.
        for (index, fichier) in fichiers.into_iter().enumerate() {
            let Ok(image) = vignettes::vignette_de_fichier(&fichier, vignettes::COTE_VIGNETTE)
            else {
                continue;
            };
            let tampon = vers_tampon(&image);
            let _ = fenetre.upgrade_in_event_loop(move |fenetre| {
                let modele = fenetre.global::<Appli>().get_poubelle();
                if let Some(mut ligne) = modele.row_data(index) {
                    ligne.vignette = Image::from_rgb8(tampon);
                    modele.set_row_data(index, ligne);
                }
            });
        }
    });
}

/// « Remettre » : la photo de la poubelle est rangée à l'abri sur l'ordinateur.
fn remettre_de_la_poubelle(boite: &Arc<Boite>, fenetre: slint::Weak<AppWindow>, index: i32) {
    let Some(photo) = usize::try_from(index)
        .ok()
        .and_then(|i| verrou(&boite.poubelle).get(i).cloned())
    else {
        return;
    };
    if let Some(f) = fenetre.upgrade() {
        f.global::<Appli>().set_action_en_cours(true);
    }
    let boite = Arc::clone(boite);
    thread::spawn(move || {
        let racine = boite.racine();
        let message = match poubelle::remettre(&photo, &racine) {
            Ok(_) => format!(
                "C'est fait ! La photo est remise : elle est à l'abri sur l'ordinateur, dans {}.",
                rangement::chemin_a_montrer(&racine, photo.annee, photo.mois).join(" › ")
            ),
            Err(erreur) => {
                eprintln!("Remise de « {} » : {erreur:?}", photo.nom);
                erreur.message_pour_utilisateur()
            }
        };
        let f = fenetre.clone();
        let _ = fenetre.upgrade_in_event_loop(move |fenetre| {
            let appli = fenetre.global::<Appli>();
            appli.set_action_en_cours(false);
            appli.set_message_poubelle(message.into());
        });
        actualiser_la_poubelle(&boite, f.clone());
        actualiser(&boite, f);
    });
}

/// Visionneuse : ouvre la vidéo `index` avec le lecteur de vidéos du bureau (sur
/// l'ordinateur si elle y est, sinon directement sur le téléphone).
fn regarder_la_video(boite: &Boite, fenetre: slint::Weak<AppWindow>, index: i32) {
    let Some(chemin) = usize::try_from(index).ok().and_then(|i| {
        verrou(&boite.photos)
            .get(i)
            .and_then(PhotoDeLaBoite::chemin_a_lire)
    }) else {
        return;
    };
    thread::spawn(move || {
        let ouverte = std::process::Command::new("xdg-open")
            .arg(&chemin)
            .status()
            .is_ok_and(|statut| statut.success());
        if !ouverte {
            eprintln!("xdg-open {} : la vidéo ne s'ouvre pas", chemin.display());
            let _ = fenetre.upgrade_in_event_loop(|fenetre| {
                fenetre.global::<Appli>().set_message_visionneuse(
                    "Je n'arrive pas à ouvrir la vidéo. Demandez de l'aide à un proche.".into(),
                );
            });
        }
    });
}

/// Fin d'une copie ou d'un enlèvement depuis la visionneuse : message, puis tout est relu.
fn fin_d_action(boite: &Arc<Boite>, fenetre: slint::Weak<AppWindow>, message: String) {
    let f = fenetre.clone();
    let _ = fenetre.upgrade_in_event_loop(move |fenetre| {
        let appli = fenetre.global::<Appli>();
        appli.set_action_en_cours(false);
        appli.set_message_visionneuse(message.into());
    });
    actualiser(boite, f);
}

/// « Où ranger les photos ? » : prépare la liste des endroits (dossiers de la personne,
/// disques branchés), dans un fil : un disque peut être lent à répondre.
fn ouvrir_les_endroits(boite: &Arc<Boite>, fenetre: slint::Weak<AppWindow>) {
    if let Some(f) = fenetre.upgrade() {
        let appli = f.global::<Appli>();
        appli.set_message_destination("".into());
        appli.set_endroits(ModelRc::default());
    }
    let boite = Arc::clone(boite);
    thread::spawn(move || {
        let actuel = boite.racine();
        let maison = std::env::var_os("HOME").map(PathBuf::from);
        let dossiers = DossiersDeLaPersonne {
            images: rangement::dossier_images(),
            documents: rangement::dossier_de_la_personne("XDG_DOCUMENTS_DIR", "Documents"),
            bureau: rangement::dossier_de_la_personne("XDG_DESKTOP_DIR", "Bureau"),
        };
        let disques = maison
            .as_deref()
            .map(rangement::racines_des_disques)
            .unwrap_or_default();
        let endroits = endroits_possibles(&dossiers, &disques, &actuel);
        let lignes: Vec<(String, String, String, bool, bool)> = endroits
            .iter()
            .map(|endroit| {
                (
                    endroit.nom.clone(),
                    endroit.explication.clone(),
                    chemin_lisible(&endroit.dossier),
                    endroit.disque,
                    endroit.dossier == actuel,
                )
            })
            .collect();
        *verrou(&boite.endroits) = endroits;
        let _ = fenetre.upgrade_in_event_loop(move |fenetre| {
            let lignes: Vec<EndroitAffiche> = lignes
                .into_iter()
                .map(
                    |(nom, explication, chemin, disque, choisi)| EndroitAffiche {
                        nom: nom.into(),
                        explication: explication.into(),
                        chemin: chemin.into(),
                        disque,
                        choisi,
                    },
                )
                .collect();
            fenetre
                .global::<Appli>()
                .set_endroits(ModelRc::from(Rc::new(VecModel::from(lignes))));
        });
    });
}

/// La personne a touché un endroit : les prochaines photos copiées y seront rangées
/// (gardé dans les réglages). Les photos déjà copiées ne bougent pas.
fn choisir_l_endroit(boite: &Arc<Boite>, fenetre: slint::Weak<AppWindow>, index: i32) {
    let Some(endroit) = usize::try_from(index)
        .ok()
        .and_then(|i| verrou(&boite.endroits).get(i).cloned())
    else {
        return;
    };
    let dossier = endroit.dossier;
    *verrou(&boite.racine) = dossier.clone();
    let texte = chemin_lisible(&dossier);
    if let Some(f) = fenetre.upgrade() {
        let appli = f.global::<Appli>();
        appli.set_destination(texte.as_str().into());
        appli.set_message_destination(
            format!("C'est fait : les prochaines photos copiées seront rangées dans {texte}.")
                .into(),
        );
    }
    let boite = Arc::clone(boite);
    thread::spawn(move || {
        modifier_les_reglages(|reglages| reglages.destination = Some(dossier));
        actualiser(&boite, fenetre);
    });
}

/// `/home/jeannine/Images/Photos du téléphone` → « Images › Photos du téléphone ».
fn chemin_lisible(dossier: &std::path::Path) -> String {
    let maison = std::env::var_os("HOME").map(PathBuf::from);
    rangement::chemin_lisible(dossier, maison.as_deref())
}

/// Les nombres de l'interface sont des `i32`.
fn entier(nombre: usize) -> i32 {
    i32::try_from(nombre).unwrap_or(i32::MAX)
}

/// Un fil qui a planté en tenant le verrou ne doit pas bloquer les autres.
fn verrou<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
