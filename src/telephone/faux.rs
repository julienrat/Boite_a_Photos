//! Téléphone simulé : sert **seulement aux tests**, pour tester la copie et
//! l'affichage sans aucun téléphone branché. L'application utilise `mtp`.

use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{ErreurTelephone, PhotoDuTelephone, Telephone};

/// Téléphone en mémoire.
#[derive(Debug, Default)]
pub struct FauxTelephone {
    branche: bool,
    photos: Mutex<Vec<(PhotoDuTelephone, Vec<u8>)>>,
}

impl FauxTelephone {
    /// Un téléphone branché avec des photos d'exemple (de vrais paysages dessinés)
    /// sur trois mois.
    pub fn exemple() -> Self {
        let dates = [
            (2026, 9, 6),
            (2026, 9, 14),
            (2026, 9, 27),
            (2026, 10, 3),
            (2026, 10, 12),
            (2026, 10, 30),
            (2026, 11, 2),
            (2026, 11, 5),
            (2026, 11, 8),
            (2026, 11, 10),
        ];
        let photos = dates
            .iter()
            .enumerate()
            .map(|(i, &(annee, mois, jour))| {
                let nom = format!("IMG_{annee}{mois:02}{jour:02}_1{i:01}3015.jpg");
                let contenu = dessins::paysage(i);
                let photo = PhotoDuTelephone {
                    chemin: format!("DCIM/Camera/{nom}"),
                    nom,
                    taille_octets: contenu.len() as u64,
                    annee,
                    mois,
                };
                (photo, contenu)
            })
            .collect();
        Self::avec_photos(photos)
    }

    /// Un téléphone avec les photos fournies.
    pub fn avec_photos(photos: Vec<(PhotoDuTelephone, Vec<u8>)>) -> Self {
        Self {
            branche: true,
            photos: Mutex::new(photos),
        }
    }

    fn photos(&self) -> MutexGuard<'_, Vec<(PhotoDuTelephone, Vec<u8>)>> {
        self.photos.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Aucun téléphone branché.
    pub fn debranche() -> Self {
        Self::default()
    }
}

impl Telephone for FauxTelephone {
    fn nom(&self) -> String {
        "Téléphone d'exemple".into()
    }

    fn lister_photos(&self) -> Result<Vec<PhotoDuTelephone>, ErreurTelephone> {
        if !self.branche {
            return Err(ErreurTelephone::PasBranche);
        }
        Ok(self.photos().iter().map(|(p, _)| p.clone()).collect())
    }

    fn lire_photo(&self, photo: &PhotoDuTelephone) -> Result<Vec<u8>, ErreurTelephone> {
        if !self.branche {
            return Err(ErreurTelephone::Debranche);
        }
        self.photos()
            .iter()
            .find(|(p, _)| p.chemin == photo.chemin)
            .map(|(_, contenu)| contenu.clone())
            .ok_or_else(|| ErreurTelephone::PhotoIntrouvable(photo.nom.clone()))
    }

    fn enlever_photo(&self, photo: &PhotoDuTelephone) -> Result<(), ErreurTelephone> {
        if !self.branche {
            return Err(ErreurTelephone::Debranche);
        }
        let mut photos = self.photos();
        let avant = photos.len();
        photos.retain(|(p, _)| p.chemin != photo.chemin);
        if photos.len() == avant {
            return Err(ErreurTelephone::PhotoIntrouvable(photo.nom.clone()));
        }
        Ok(())
    }
}

/// Paysages dessinés pixel par pixel, enregistrés en JPEG.
/// Sans hasard : le même numéro donne toujours exactement la même photo.
mod dessins {
    use std::io::Cursor;

    use image::codecs::jpeg::JpegEncoder;
    use image::{Rgb, RgbImage};

    const LARGEUR: u32 = 960;
    const HAUTEUR: u32 = 720;

    type Couleur = [f32; 3];

    pub fn paysage(numero: usize) -> Vec<u8> {
        let variante = numero as f32 * 1.7;
        let dessin: fn(f32, f32, f32) -> Couleur = match numero % 5 {
            0 => coucher_de_soleil,
            1 => prairie,
            2 => montagnes,
            3 => nuit,
            _ => plage,
        };
        let photo = RgbImage::from_fn(LARGEUR, HAUTEUR, |x, y| {
            let fx = x as f32 / LARGEUR as f32;
            let fy = y as f32 / HAUTEUR as f32;
            let [r, v, b] = dessin(fx, fy, variante);
            Rgb([r as u8, v as u8, b as u8])
        });
        let mut octets = Vec::new();
        // Un téléphone écrit toujours une photo lisible : ceci ne peut pas échouer
        // en mémoire ; si c'était le cas, la photo serait vide et le test le dirait.
        let _ =
            JpegEncoder::new_with_quality(&mut Cursor::new(&mut octets), 85).encode_image(&photo);
        octets
    }

    fn melange(a: Couleur, b: Couleur, t: f32) -> Couleur {
        let t = t.clamp(0.0, 1.0);
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    }

    /// Petit bruit déterministe entre 0 et 1.
    fn bruit(x: f32, y: f32) -> f32 {
        let n = (x * 12.9898 + y * 78.233).sin() * 43_758.547;
        n - n.floor()
    }

    fn disque(fx: f32, fy: f32, cx: f32, cy: f32, rayon: f32) -> f32 {
        let dx = (fx - cx) * 4.0 / 3.0;
        let dy = fy - cy;
        (dx * dx + dy * dy).sqrt() / rayon
    }

    fn coucher_de_soleil(fx: f32, fy: f32, v: f32) -> Couleur {
        let horizon = 0.6;
        let soleil_x = 0.35 + (v * 0.37).sin().abs() * 0.3;
        if fy < horizon {
            let ciel = melange(
                melange(
                    [40.0, 30.0, 90.0],
                    [210.0, 100.0, 120.0],
                    fy / horizon * 1.4,
                ),
                [255.0, 190.0, 110.0],
                (fy / horizon - 0.6) * 2.5,
            );
            let d = disque(fx, fy, soleil_x, horizon - 0.08, 0.08);
            if d < 1.0 {
                return [255.0, 240.0, 200.0];
            }
            melange([255.0, 210.0, 150.0], ciel, (d - 1.0) / 3.0)
        } else {
            let profondeur = (fy - horizon) / (1.0 - horizon);
            let mer = melange([90.0, 60.0, 100.0], [20.0, 15.0, 40.0], profondeur);
            let reflet = (fx - soleil_x).abs() < 0.03 + profondeur * 0.12
                && (fy * 220.0).sin() > 0.3 - profondeur;
            if reflet { [255.0, 210.0, 150.0] } else { mer }
        }
    }

    fn prairie(fx: f32, fy: f32, v: f32) -> Couleur {
        let colline1 = 0.5 + (fx * 5.0 + v).sin() * 0.04;
        let colline2 = 0.65 + (fx * 3.0 + v * 2.0).sin() * 0.05;
        if fy < colline1 {
            let ciel = melange([70.0, 140.0, 215.0], [225.0, 240.0, 250.0], fy / colline1);
            let nuage = ((fx * 9.0 + v).sin() * (fy * 25.0).sin()).max(0.0);
            return melange(ciel, [255.0, 255.0, 255.0], (nuage - 0.6) * 3.0);
        }
        let herbe = if fy < colline2 {
            [150.0, 195.0, 100.0]
        } else {
            melange(
                [110.0, 165.0, 70.0],
                [60.0, 120.0, 40.0],
                (fy - colline2) * 3.0,
            )
        };
        if fy > colline2 + 0.05 && bruit(fx, fy) > 0.985 {
            return [255.0, 230.0, 90.0]; // fleurs
        }
        herbe
    }

    fn montagnes(fx: f32, fy: f32, v: f32) -> Couleur {
        let triangle = |x: f32| 1.0 - ((x % 1.0) - 0.5).abs() * 2.0;
        let crete = 0.62 - triangle(fx * 2.2 + v * 0.1) * 0.33 - (fx * 17.0).sin() * 0.015;
        let crete_proche = 0.8 - triangle(fx * 3.1 + 0.3 + v * 0.2) * 0.15;
        if fy > crete_proche {
            return melange(
                [70.0, 120.0, 60.0],
                [30.0, 70.0, 40.0],
                (fy - crete_proche) * 4.0,
            );
        }
        if fy > crete {
            if fy < crete + 0.06 {
                return [245.0, 248.0, 255.0]; // neige
            }
            return melange(
                [120.0, 135.0, 170.0],
                [80.0, 95.0, 130.0],
                (fy - crete) * 3.0,
            );
        }
        melange([60.0, 120.0, 195.0], [210.0, 230.0, 245.0], fy / 0.6)
    }

    fn nuit(fx: f32, fy: f32, v: f32) -> Couleur {
        let colline = 0.72 + (fx * 4.0 + v).sin() * 0.04;
        if fy > colline {
            let fenetre = (fx - 0.3).abs() < 0.015 && (fy - colline - 0.04).abs() < 0.02;
            return if fenetre {
                [255.0, 205.0, 110.0]
            } else {
                [8.0, 10.0, 25.0]
            };
        }
        let d = disque(fx, fy, 0.72, 0.22, 0.07);
        if d < 1.0 {
            return [245.0, 240.0, 220.0];
        }
        let ciel = melange([4.0, 7.0, 28.0], [40.0, 55.0, 110.0], fy / colline);
        if bruit(fx, fy) > 0.996 {
            return [255.0, 255.0, 255.0]; // étoiles
        }
        melange([120.0, 135.0, 190.0], ciel, (d - 1.0) / 2.5)
    }

    fn plage(fx: f32, fy: f32, v: f32) -> Couleur {
        let horizon = 0.45;
        let rivage = 0.66 + (fx * 6.0 + v).sin() * 0.015;
        if fy < horizon {
            return melange([45.0, 140.0, 225.0], [210.0, 235.0, 255.0], fy / horizon);
        }
        if fy < rivage {
            let mer = melange(
                [25.0, 95.0, 155.0],
                [120.0, 215.0, 205.0],
                (fy - horizon) / (rivage - horizon),
            );
            let vague = ((fy * 300.0 + fx * 20.0).sin() > 0.97) as u8 as f32;
            return melange(mer, [255.0, 255.0, 255.0], vague * 0.6);
        }
        if fy < rivage + 0.012 {
            return [250.0, 250.0, 245.0]; // écume
        }
        let sable = melange(
            [235.0, 215.0, 165.0],
            [215.0, 190.0, 135.0],
            (fy - rivage) * 3.0,
        );
        melange(sable, [180.0, 150.0, 100.0], bruit(fx, fy) * 0.15)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exemple_contient_des_photos() {
        let tel = FauxTelephone::exemple();
        let photos = tel.lister_photos().unwrap();
        assert_eq!(photos.len(), 10);
        let contenu = tel.lire_photo(&photos[0]).unwrap();
        assert_eq!(contenu.len() as u64, photos[0].taille_octets);
        // C'est une vraie photo, que l'on sait afficher.
        assert!(
            crate::vignettes::depuis_octets(&contenu, crate::vignettes::Format::Carree(100))
                .is_ok()
        );
    }

    #[test]
    fn debranche_renvoie_une_erreur_claire() {
        let tel = FauxTelephone::debranche();
        assert_eq!(tel.lister_photos(), Err(ErreurTelephone::PasBranche));
        assert_eq!(tel.presence(), super::super::Presence::Absent);
        assert_eq!(
            FauxTelephone::exemple().presence(),
            super::super::Presence::Pret
        );
    }
}
