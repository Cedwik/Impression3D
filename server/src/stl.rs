//! Lecture d'un fichier STL (binaire ou texte) : volume, surface et dimensions, en millimètres.
use crate::prix::Params;
use serde::{Deserialize, Serialize};

const MAX_TRIANGLES: usize = 5_000_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Geo {
    pub volume: f64,
    pub aire: f64,
    pub dims: [f64; 3],
}

pub fn analyser(buf: &[u8]) -> Result<Geo, String> {
    let illisible = || "Ce fichier n'est pas un STL lisible.".to_string();
    let tri = lire_binaire(buf).or_else(|| lire_texte(buf)).ok_or_else(illisible)?;
    if tri.len() < 36 {
        return Err(illisible());
    }
    let (mut vol, mut aire) = (0.0f64, 0.0f64);
    let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for t in tri.chunks_exact(9) {
        let (a, b, c) = (&t[0..3], &t[3..6], &t[6..9]);
        vol += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        aire += (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0;
        for (k, x) in t.iter().enumerate() {
            min[k % 3] = min[k % 3].min(*x);
            max[k % 3] = max[k % 3].max(*x);
        }
    }
    let dims = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let volume = vol.abs() / 6.0;
    let finis = volume.is_finite() && aire.is_finite() && dims.iter().all(|d| d.is_finite());
    if !finis || volume <= 0.0 {
        return Err("La pièce de ce fichier n'a pas de volume mesurable.".to_string());
    }
    Ok(Geo { volume, aire, dims })
}

fn lire_binaire(buf: &[u8]) -> Option<Vec<f64>> {
    if buf.len() < 84 {
        return None;
    }
    let n = u32::from_le_bytes(buf[80..84].try_into().ok()?) as usize;
    if n == 0 || n > MAX_TRIANGLES || buf.len() != 84 + n * 50 {
        return None;
    }
    let mut t = Vec::with_capacity(n * 9);
    for face in buf[84..].chunks_exact(50) {
        for k in 0..9 {
            let o = 12 + k * 4;
            t.push(f32::from_le_bytes(face[o..o + 4].try_into().ok()?) as f64);
        }
    }
    Some(t)
}

fn lire_texte(buf: &[u8]) -> Option<Vec<f64>> {
    let txt = String::from_utf8_lossy(buf);
    if !txt.trim_start().starts_with("solid") {
        return None;
    }
    let mut t = Vec::new();
    let mut mots = txt.split_ascii_whitespace();
    while let Some(m) = mots.next() {
        if m == "vertex" {
            for _ in 0..3 {
                t.push(mots.next()?.parse::<f64>().ok()?);
            }
            if t.len() > MAX_TRIANGLES * 9 {
                return None;
            }
        }
    }
    if t.len() % 9 == 0 { Some(t) } else { None }
}

/// Estimation sans trancheur : une coque d'épaisseur fixe + un remplissage partiel de l'intérieur.
/// Renvoie (poids en grammes, durée en minutes).
pub fn estimer(p: &Params, geo: &Geo, renforcee: bool) -> (f64, f64) {
    let remplissage = if renforcee { 0.40 } else { 0.15 };
    let coque = geo.volume.min(geo.aire * p.paroi);
    let plein = coque + (geo.volume - coque) * remplissage;
    let poids = plein / 1000.0 * p.densite;
    let minutes = p.demarrage + poids / p.debit.max(1.0) * 60.0;
    (poids.round().max(1.0), minutes.round().max(1.0))
}

pub fn tient_sur_plateau(dims: &[f64; 3], plateau: &[f64; 3]) -> bool {
    let (mut a, mut b) = (*dims, *plateau);
    a.sort_by(f64::total_cmp);
    b.sort_by(f64::total_cmp);
    a.iter().zip(b.iter()).all(|(d, p)| d <= p)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Cube en STL binaire (12 triangles).
    pub fn cube(c: f32) -> Vec<u8> {
        let s = [[0.0, 0.0, 0.0], [c, 0.0, 0.0], [c, c, 0.0], [0.0, c, 0.0], [0.0, 0.0, c], [c, 0.0, c], [c, c, c], [0.0, c, c]];
        let f = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
        let mut b = vec![0u8; 80];
        b.extend_from_slice(&(f.len() as u32).to_le_bytes());
        for t in f {
            b.extend_from_slice(&[0u8; 12]);
            for v in t {
                for x in s[v] {
                    b.extend_from_slice(&x.to_le_bytes());
                }
            }
            b.extend_from_slice(&[0u8; 2]);
        }
        b
    }

    #[test]
    fn cube_20mm() {
        let g = analyser(&cube(20.0)).unwrap();
        assert!((g.volume - 8000.0).abs() < 0.01);
        assert!((g.aire - 2400.0).abs() < 0.01);
        assert_eq!(g.dims, [20.0, 20.0, 20.0]);
        assert_eq!(estimer(&Params::default(), &g, false), (5.0, 24.0));
        assert!(tient_sur_plateau(&g.dims, &[256.0; 3]));
        assert!(!tient_sur_plateau(&[300.0, 10.0, 10.0], &[256.0; 3]));
    }
    #[test]
    fn stl_texte() {
        let txt = "solid t\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 10 0 0\nvertex 0 10 0\nendloop\nendfacet\nendsolid";
        assert!(lire_texte(txt.as_bytes()).is_some());
    }
    #[test]
    fn illisible() {
        assert!(analyser(b"bonjour").is_err());
    }
}
