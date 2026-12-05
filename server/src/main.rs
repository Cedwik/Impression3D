//! Boutique d'impression 3D — version de test : catalogue, devis STL, panier, commandes, administration.
//! Aucun paiement et aucun pilotage d'imprimante à ce stade.
mod prix;
mod stl;
mod store;
mod vue;

use axum::{
    Router,
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, Form, Multipart, Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use store::{Article, Client, Commande, Couleur, Devis, Produit, Reglages, STATUTS, Store};

const MAX_FICHIER: usize = 30 * 1024 * 1024;
const MAX_MO: usize = MAX_FICHIER / (1024 * 1024);
const COOKIE_PANIER: &str = "i3d_panier";
const COOKIE_ADMIN: &str = "i3d_admin";
const STYLE: &str = include_str!("../style.css");
const ICONE: &str = include_str!("../icone.svg");

struct App {
    store: Store,
    code: String,
    version: String,
    /// sessions d'administration ouvertes : jeton -> expiration
    jetons: Mutex<HashMap<String, Instant>>,
    /// essais de connexion ratés, par adresse
    essais: Mutex<HashMap<IpAddr, Vec<Instant>>>,
    /// une seule écriture de fichier à la fois
    verrou: Mutex<()>,
}
type Etat = State<Arc<App>>;

fn hex_alea(octets: usize) -> String {
    let mut b = vec![0u8; octets];
    rand::thread_rng().fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// ---------------------------------------------------------------- cookies
fn cookie(h: &HeaderMap, nom: &str) -> Option<String> {
    h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|p| {
        let (k, v) = p.trim().split_once('=')?;
        (k == nom).then(|| v.to_string())
    })
}
fn lire_panier(h: &HeaderMap) -> Vec<Article> {
    let Some(hex) = cookie(h, COOKIE_PANIER) else { return Vec::new() };
    if hex.len() % 2 != 0 || hex.len() > 8000 || !hex.is_ascii() {
        return Vec::new();
    }
    let octets: Option<Vec<u8>> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect();
    octets.and_then(|o| serde_json::from_slice(&o).ok()).unwrap_or_default()
}
fn cookie_panier(articles: &[Article]) -> HeaderValue {
    let json = serde_json::to_vec(articles).unwrap_or_default();
    let hex: String = json.iter().map(|x| format!("{x:02x}")).collect();
    let v = format!("{COOKIE_PANIER}={hex}; Path=/; Max-Age=2592000; SameSite=Lax; HttpOnly");
    HeaderValue::from_str(&v).unwrap_or(HeaderValue::from_static(""))
}
fn est_admin(app: &App, h: &HeaderMap) -> bool {
    let Some(j) = cookie(h, COOKIE_ADMIN) else { return false };
    let mut jetons = app.jetons.lock().unwrap();
    jetons.retain(|_, exp| *exp > Instant::now());
    jetons.contains_key(&j)
}

// ---------------------------------------------------------------- rendu
fn rendre(app: &App, h: &HeaderMap, code: StatusCode, titre: &str, actif: &str, corps: String) -> Response {
    let r = app.store.reglages();
    let panier = lire_panier(h).iter().map(|a| a.q).sum();
    let ctx = vue::Ctx { nom: &r.boutique.nom, version: &app.version, panier };
    (code, entetes_page(), Html(vue::page(&ctx, titre, actif, &corps))).into_response()
}
fn entetes_page() -> [(header::HeaderName, &'static str); 4] {
    [
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "SAMEORIGIN"),
        (header::REFERRER_POLICY, "same-origin"),
    ]
}
fn vers(chemin: &str) -> Response {
    Redirect::to(chemin).into_response()
}

// ---------------------------------------------------------------- boutique
async fn accueil(State(app): Etat, h: HeaderMap) -> Response {
    let corps = vue::accueil(&app.store.reglages());
    rendre(&app, &h, StatusCode::OK, "Impression 3D à la commande", "catalogue", corps)
}
async fn produit(State(app): Etat, h: HeaderMap, Path(id): Path<String>) -> Response {
    let r = app.store.reglages();
    match r.produits.iter().find(|p| p.id == id) {
        Some(p) => rendre(&app, &h, StatusCode::OK, &p.nom, "catalogue", vue::produit(&r, p)),
        None => introuvable(State(app), h).await,
    }
}
async fn introuvable(State(app): Etat, h: HeaderMap) -> Response {
    rendre(&app, &h, StatusCode::NOT_FOUND, "Page introuvable", "", vue::introuvable())
}

// ---------------------------------------------------------------- devis
async fn devis_page(State(app): Etat, h: HeaderMap) -> Response {
    let corps = vue::devis_depot(&app.store.reglages(), MAX_MO, "");
    rendre(&app, &h, StatusCode::OK, "Devis sur mesure", "devis", corps)
}
async fn devis_envoi(State(app): Etat, h: HeaderMap, mut form: Multipart) -> Response {
    let refus = |app: &App, msg: &str| {
        let corps = vue::devis_depot(&app.store.reglages(), MAX_MO, msg);
        rendre(app, &h, StatusCode::BAD_REQUEST, "Devis sur mesure", "devis", corps)
    };
    let mut fichier: Option<(String, Bytes)> = None;
    loop {
        match form.next_field().await {
            Ok(Some(champ)) if champ.name() == Some("fichier") => {
                let nom = champ.file_name().unwrap_or("piece.stl").to_string();
                match champ.bytes().await {
                    Ok(b) => fichier = Some((nom, b)),
                    Err(_) => return refus(&app, &format!("Fichier trop lourd ou envoi interrompu : {MAX_MO} Mo au maximum.")),
                }
            }
            Ok(Some(_)) => {}
            Ok(None) => break,
            Err(_) => return refus(&app, "Envoi illisible. Réessayez."),
        }
    }
    let Some((nom, octets)) = fichier.filter(|(_, b)| !b.is_empty()) else { return refus(&app, "Choisissez un fichier STL.") };
    let nom: String = nettoyer(&nom, 80).replace(['/', '\\'], "_");
    if !nom.to_lowercase().ends_with(".stl") {
        return refus(&app, "Cette version de test accepte uniquement les fichiers STL.");
    }
    let analyse = tokio::task::spawn_blocking({
        let octets = octets.clone();
        move || stl::analyser(&octets)
    })
    .await;
    let geo = match analyse {
        Ok(Ok(g)) => g,
        Ok(Err(e)) => return refus(&app, &e),
        Err(_) => return refus(&app, "Le fichier n'a pas pu être analysé."),
    };
    let r = app.store.reglages();
    let imprimable = stl::tient_sur_plateau(&geo.dims, &r.plateau);
    let raison = if imprimable { String::new() } else { format!("La pièce dépasse le volume d'impression ({} × {} × {} mm).", r.plateau[0], r.plateau[1], r.plateau[2]) };
    let id = hex_alea(12);
    let maintenant = chrono::Utc::now().timestamp_millis();
    {
        let _v = app.verrou.lock().unwrap();
        app.store.purger_devis(maintenant);
        if imprimable && std::fs::write(app.store.chemin_stl(&id), &octets).is_err() {
            return refus(&app, "Le fichier n'a pas pu être enregistré.");
        }
        let mut devis = app.store.devis();
        devis.insert(id.clone(), Devis { nom, date: maintenant, geo, imprimable, raison });
        if app.store.enregistrer_devis(&devis).is_err() {
            return refus(&app, "Le devis n'a pas pu être enregistré.");
        }
    }
    vers(&format!("/devis/{id}"))
}
async fn devis_resultat(State(app): Etat, h: HeaderMap, Path(id): Path<String>) -> Response {
    match app.store.devis().get(&id) {
        Some(d) => {
            let corps = vue::devis_resultat(&app.store.reglages(), MAX_MO, &id, d);
            rendre(&app, &h, StatusCode::OK, "Devis sur mesure", "devis", corps)
        }
        None => {
            let corps = vue::devis_depot(&app.store.reglages(), MAX_MO, "Ce devis a expiré : déposez le fichier à nouveau.");
            rendre(&app, &h, StatusCode::NOT_FOUND, "Devis sur mesure", "devis", corps)
        }
    }
}

// ---------------------------------------------------------------- panier et commande
fn champs(f: &[(String, String)], nom: &str) -> String {
    f.iter().find(|(k, _)| k == nom).map(|(_, v)| v.clone()).unwrap_or_default()
}
fn article_de(l: &store::Ligne) -> Article {
    let fichier = l.genre == "fichier";
    Article {
        t: if fichier { "f" } else { "c" }.into(),
        i: if fichier { l.devis_id.clone() } else { l.id.clone() }.unwrap_or_default(),
        c: l.couleur.clone(),
        s: l.solidite.as_deref() == Some("renforcee"),
        q: l.quantite,
    }
}
async fn panier_ajouter(State(_app): Etat, h: HeaderMap, Form(f): Form<Vec<(String, String)>>) -> Response {
    let mut articles = lire_panier(&h);
    let genre = champs(&f, "type");
    let id = nettoyer(&champs(&f, "id"), 80);
    if (genre == "c" || genre == "f") && !id.is_empty() && articles.len() < 20 {
        articles.push(Article {
            t: genre,
            i: id,
            c: nettoyer(&champs(&f, "couleur"), 60),
            s: champs(&f, "solidite") == "renforcee",
            q: champs(&f, "quantite").parse::<u32>().unwrap_or(1).clamp(1, 500),
        });
    }
    ([(header::SET_COOKIE, cookie_panier(&articles))], vers("/panier")).into_response()
}
async fn panier_retirer(h: HeaderMap, Form(f): Form<Vec<(String, String)>>) -> Response {
    let mut articles = lire_panier(&h);
    if let Ok(i) = champs(&f, "index").parse::<usize>()
        && i < articles.len()
    {
        articles.remove(i);
    }
    ([(header::SET_COOKIE, cookie_panier(&articles))], vers("/panier")).into_response()
}
async fn panier_page(State(app): Etat, h: HeaderMap) -> Response {
    panier_rendu(&app, &h, "", &Client::default(), StatusCode::OK)
}
/// Affiche le panier ; les articles que le serveur ne sait plus chiffrer sont retirés du cookie.
fn panier_rendu(app: &App, h: &HeaderMap, erreur: &str, client: &Client, code: StatusCode) -> Response {
    let r = app.store.reglages();
    let c = app.store.chiffrer(&lire_panier(h));
    let valides: Vec<Article> = c.lignes.iter().map(article_de).collect();
    let msg = if erreur.is_empty() { c.erreurs.first().cloned().unwrap_or_default() } else { erreur.to_string() };
    let ctx = vue::Ctx { nom: &r.boutique.nom, version: &app.version, panier: valides.iter().map(|a| a.q).sum() };
    let html = vue::page(&ctx, "Panier", "panier", &vue::panier(&r, &c, &msg, client));
    (code, entetes_page(), [(header::SET_COOKIE, cookie_panier(&valides))], Html(html)).into_response()
}
async fn commander(State(app): Etat, h: HeaderMap, Form(f): Form<Vec<(String, String)>>) -> Response {
    let client = Client {
        nom: nettoyer(&champs(&f, "nom"), 80),
        email: nettoyer(&champs(&f, "email"), 120),
        adresse: nettoyer(&champs(&f, "adresse"), 300),
        remarque: nettoyer(&champs(&f, "remarque"), 500),
    };
    if client.nom.is_empty() || !email_valable(&client.email) {
        return panier_rendu(&app, &h, "Indiquez votre nom et une adresse e-mail valable.", &client, StatusCode::BAD_REQUEST);
    }
    let c = app.store.chiffrer(&lire_panier(&h));
    if c.lignes.is_empty() || !c.erreurs.is_empty() {
        return panier_rendu(&app, &h, "", &client, StatusCode::CONFLICT);
    }
    let (numero, total) = {
        let _v = app.verrou.lock().unwrap();
        let mut commandes = app.store.commandes();
        let numero = commandes.iter().map(|x| x.numero).max().unwrap_or(0) + 1;
        commandes.push(Commande {
            numero,
            date: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            statut: STATUTS[0].into(),
            client: client.clone(),
            lignes: c.lignes,
            colis: c.colis,
            total: c.total,
            tva: app.store.reglages().params.tva,
        });
        if app.store.enregistrer_commandes(&commandes).is_err() {
            return panier_rendu(&app, &h, "La commande n'a pas pu être enregistrée. Réessayez.", &client, StatusCode::INTERNAL_SERVER_ERROR);
        }
        (numero, c.total)
    };
    let r = app.store.reglages();
    let ctx = vue::Ctx { nom: &r.boutique.nom, version: &app.version, panier: 0 };
    let html = vue::page(&ctx, "Commande enregistrée", "panier", &vue::confirmation(numero, total));
    (entetes_page(), [(header::SET_COOKIE, cookie_panier(&[]))], Html(html)).into_response()
}

// ---------------------------------------------------------------- administration
async fn admin_page(State(app): Etat, h: HeaderMap) -> Response {
    if !est_admin(&app, &h) {
        return rendre(&app, &h, StatusCode::OK, "Administration", "", vue::admin_connexion(""));
    }
    admin_rendu(&app, &h, "", true)
}
fn admin_rendu(app: &App, h: &HeaderMap, msg: &str, ok: bool) -> Response {
    let corps = vue::admin(&app.store.reglages(), &app.store.commandes(), msg, ok);
    rendre(app, h, StatusCode::OK, "Administration", "", corps)
}
async fn admin_connexion(State(app): Etat, h: HeaderMap, ConnectInfo(adresse): ConnectInfo<SocketAddr>, Form(f): Form<Vec<(String, String)>>) -> Response {
    let refus = |code: StatusCode, msg: &str| rendre(&app, &h, code, "Administration", "", vue::admin_connexion(msg));
    let maintenant = Instant::now();
    {
        let mut essais = app.essais.lock().unwrap();
        let liste = essais.entry(adresse.ip()).or_default();
        liste.retain(|t| maintenant.duration_since(*t) < Duration::from_secs(600));
        if liste.len() >= 10 {
            return refus(StatusCode::TOO_MANY_REQUESTS, "Trop d'essais. Réessayez dans dix minutes.");
        }
        // comparaison en temps constant, sur les empreintes
        let saisi = Sha256::digest(champs(&f, "code").as_bytes());
        let attendu = Sha256::digest(app.code.as_bytes());
        let ecart = saisi.iter().zip(attendu.iter()).fold(0u8, |a, (x, y)| a | (x ^ y));
        if ecart != 0 {
            liste.push(maintenant);
            return refus(StatusCode::UNAUTHORIZED, "Code incorrect.");
        }
    }
    let jeton = hex_alea(24);
    app.jetons.lock().unwrap().insert(jeton.clone(), maintenant + Duration::from_secs(12 * 3600));
    let c = format!("{COOKIE_ADMIN}={jeton}; Path=/; Max-Age=43200; SameSite=Strict; HttpOnly");
    ([(header::SET_COOKIE, HeaderValue::from_str(&c).unwrap())], vers("/admin")).into_response()
}
async fn admin_deconnexion(State(app): Etat, h: HeaderMap) -> Response {
    if let Some(j) = cookie(&h, COOKIE_ADMIN) {
        app.jetons.lock().unwrap().remove(&j);
    }
    let c = format!("{COOKIE_ADMIN}=; Path=/; Max-Age=0; SameSite=Strict; HttpOnly");
    ([(header::SET_COOKIE, HeaderValue::from_str(&c).unwrap())], vers("/admin")).into_response()
}
async fn admin_statut(State(app): Etat, h: HeaderMap, Path(numero): Path<u64>, Form(f): Form<Vec<(String, String)>>) -> Response {
    if !est_admin(&app, &h) {
        return vers("/admin");
    }
    let statut = champs(&f, "statut");
    let _v = app.verrou.lock().unwrap();
    let mut commandes = app.store.commandes();
    match commandes.iter_mut().find(|c| c.numero == numero) {
        Some(c) if STATUTS.contains(&statut.as_str()) => {
            c.statut = statut.clone();
            if app.store.enregistrer_commandes(&commandes).is_err() {
                return admin_rendu(&app, &h, "Le statut n'a pas pu être enregistré.", false);
            }
            admin_rendu(&app, &h, &format!("Commande n° {numero} : {statut}."), true)
        }
        _ => admin_rendu(&app, &h, "Commande ou statut inconnu.", false),
    }
}
async fn admin_fichier(State(app): Etat, h: HeaderMap, Path(id): Path<String>) -> Response {
    if !est_admin(&app, &h) {
        return vers("/admin");
    }
    if id.len() != 24 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match tokio::fs::read(app.store.chemin_stl(&id)).await {
        Ok(octets) => ([(header::CONTENT_TYPE, "application/octet-stream"), (header::CACHE_CONTROL, "no-store")], octets).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}
async fn admin_reglages(State(app): Etat, h: HeaderMap, Form(f): Form<Vec<(String, String)>>) -> Response {
    if !est_admin(&app, &h) {
        return vers("/admin");
    }
    let r = reglages_du_formulaire(&f);
    let _v = app.verrou.lock().unwrap();
    match app.store.enregistrer_reglages(&r) {
        Ok(()) => admin_rendu(&app, &h, "Réglages enregistrés. Les prix du site sont à jour.", true),
        Err(_) => admin_rendu(&app, &h, "Les réglages n'ont pas pu être enregistrés.", false),
    }
}

// ---------------------------------------------------------------- validation
fn nettoyer(s: &str, max: usize) -> String {
    let propre: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    propre.trim().chars().take(max).collect()
}
fn email_valable(e: &str) -> bool {
    match e.split_once('@') {
        Some((a, b)) => !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.') && !e.contains(char::is_whitespace) && !b.contains('@'),
        None => false,
    }
}
fn nombre(s: &str, min: f64, max: f64, defaut: f64) -> f64 {
    match s.trim().replace(',', ".").parse::<f64>() {
        Ok(n) if n.is_finite() => n.clamp(min, max),
        _ => defaut,
    }
}
/// Identifiant d'adresse : minuscules, chiffres et tirets.
fn slug(s: &str) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() {
        let c = match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            o.push(c);
        } else if !o.ends_with('-') && !o.is_empty() {
            o.push('-');
        }
    }
    o.trim_end_matches('-').chars().take(60).collect()
}
fn unique(vus: &mut Vec<String>, base: String) -> String {
    let base = if base.is_empty() { "article".to_string() } else { base };
    let mut id = base.clone();
    let mut n = 2;
    while vus.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    vus.push(id.clone());
    id
}
fn est_couleur(h: &str) -> bool {
    h.len() == 7 && h.starts_with('#') && h[1..].bytes().all(|b| b.is_ascii_hexdigit())
}
#[allow(clippy::needless_range_loop)]
fn reglages_du_formulaire(f: &[(String, String)]) -> Reglages {
    let d = Reglages::default();
    let p0 = prix::Params::default();
    let tous = |nom: &str| f.iter().filter(|(k, _)| k == nom).map(|(_, v)| v.as_str()).collect::<Vec<_>>();
    let n = |nom: &str, min: f64, max: f64, defaut: f64| nombre(&champs(f, nom), min, max, defaut);
    let params = prix::Params {
        bobine: n("p_bobine", 0.0, 1000.0, p0.bobine),
        puissance: n("p_puissance", 0.0, 5000.0, p0.puissance),
        kwh: n("p_kwh", 0.0, 10.0, p0.kwh),
        machine: n("p_machine", 0.0, 100000.0, p0.machine),
        vie: n("p_vie", 1.0, 1000000.0, p0.vie),
        echec: n("p_echec", 0.0, 500.0, p0.echec),
        manut: n("p_manut", 0.0, 600.0, p0.manut),
        taux: n("p_taux", 0.0, 1000.0, p0.taux),
        colis: n("p_colis", 0.0, 1000.0, p0.colis),
        marge: n("p_marge", 0.0, 1000.0, p0.marge),
        mini: n("p_mini", 0.0, 1000.0, p0.mini),
        tva: !champs(f, "p_tva").is_empty(),
        densite: n("p_densite", 0.5, 5.0, p0.densite),
        debit: n("p_debit", 1.0, 500.0, p0.debit),
        demarrage: n("p_demarrage", 0.0, 120.0, p0.demarrage),
        paroi: n("p_paroi", 0.2, 10.0, p0.paroi),
    };
    let mut vus = Vec::new();
    let (ids, noms, hexs) = (tous("c_id"), tous("c_nom"), tous("c_hex"));
    let mut couleurs = Vec::new();
    for i in 0..noms.len().min(24) {
        let nom = nettoyer(noms[i], 40);
        if nom.is_empty() {
            continue;
        }
        let base = slug(ids.get(i).copied().filter(|s| !s.is_empty()).unwrap_or(&nom));
        let hex = hexs.get(i).copied().filter(|h| est_couleur(h)).unwrap_or("#888888");
        couleurs.push(Couleur { id: unique(&mut vus, base), nom, hex: hex.to_string() });
    }
    vus.clear();
    let (ids, noms) = (tous("pr_id"), tous("pr_nom"));
    let (cats, poids, mins, descs) = (tous("pr_categorie"), tous("pr_poids"), tous("pr_minutes"), tous("pr_description"));
    let mut produits = Vec::new();
    for i in 0..noms.len().min(200) {
        let nom = nettoyer(noms[i], 80);
        if nom.is_empty() {
            continue;
        }
        let base = slug(ids.get(i).copied().filter(|s| !s.is_empty()).unwrap_or(&nom));
        produits.push(Produit {
            id: unique(&mut vus, base),
            nom,
            categorie: nettoyer(cats.get(i).copied().unwrap_or(""), 40),
            description: nettoyer(descs.get(i).copied().unwrap_or(""), 600),
            poids: nombre(poids.get(i).copied().unwrap_or(""), 1.0, 20000.0, 10.0),
            minutes: nombre(mins.get(i).copied().unwrap_or(""), 1.0, 20000.0, 60.0),
        });
    }
    let nom = nettoyer(&champs(f, "b_nom"), 60);
    Reglages {
        boutique: store::Boutique { nom: if nom.is_empty() { d.boutique.nom } else { nom }, delai: n("b_delai", 1.0, 90.0, d.boutique.delai).round() },
        params,
        plateau: [n("pl0", 10.0, 2000.0, 256.0), n("pl1", 10.0, 2000.0, 256.0), n("pl2", 10.0, 2000.0, 256.0)],
        couleurs: if couleurs.is_empty() { d.couleurs } else { couleurs },
        produits,
    }
}

// ---------------------------------------------------------------- démarrage
#[tokio::main]
async fn main() {
    let env = |nom: &str| std::env::var(nom).ok().filter(|v| !v.trim().is_empty());
    let port: u16 = env("BOUTIQUE_PORT").and_then(|p| p.parse().ok()).unwrap_or(8430);
    let dossier = PathBuf::from(env("BOUTIQUE_DATA").unwrap_or_else(|| "data".into()));
    let version = env("BOUTIQUE_VERSION").unwrap_or_else(|| "dev".into());
    store::creer_dossiers(&dossier).expect("le dossier de données n'est pas accessible en écriture");

    let mut code = env("BOUTIQUE_CODE").map(|c| c.trim().to_string()).unwrap_or_default();
    if code.chars().count() < 8 || code == "change-moi" {
        code = hex_alea(8);
        println!("Aucun code d'administration valable (8 caractères ou plus) : code généré pour cette session = {code}");
    }
    let app = Arc::new(App { store: Store { dossier }, code, version: version.clone(), jetons: Mutex::default(), essais: Mutex::default(), verrou: Mutex::default() });

    let routes = Router::new()
        .route("/", get(accueil))
        .route("/produit/{id}", get(produit))
        .route("/devis", get(devis_page).post(devis_envoi).layer(DefaultBodyLimit::max(MAX_FICHIER + 64 * 1024)))
        .route("/devis/{id}", get(devis_resultat))
        .route("/panier", get(panier_page))
        .route("/panier/ajouter", post(panier_ajouter))
        .route("/panier/retirer", post(panier_retirer))
        .route("/commande", post(commander))
        .route("/admin", get(admin_page))
        .route("/admin/connexion", post(admin_connexion))
        .route("/admin/deconnexion", post(admin_deconnexion))
        .route("/admin/commandes/{numero}", post(admin_statut))
        .route("/admin/fichiers/{id}", get(admin_fichier))
        .route("/admin/reglages", post(admin_reglages))
        .route("/style.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8"), (header::CACHE_CONTROL, "public, max-age=86400")], STYLE) }))
        .route("/icone.svg", get(|| async { ([(header::CONTENT_TYPE, "image/svg+xml"), (header::CACHE_CONTROL, "public, max-age=86400")], ICONE) }))
        .fallback(introuvable)
        .with_state(app);

    let ecoute = tokio::net::TcpListener::bind(("0.0.0.0", port)).await.expect("le port est déjà utilisé");
    println!("Boutique impression 3D (version {version}) sur le port {port}");
    axum::serve(ecoute, routes.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            let mut fin = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal");
            tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = fin.recv() => {} }
        })
        .await
        .expect("le serveur s'est arrêté sur une erreur");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiants() {
        assert_eq!(slug("Boîte à vis 6 cases"), "boite-a-vis-6-cases");
        assert_eq!(slug("  <b>Été</b> "), "b-ete-b");
        let mut vus = Vec::new();
        assert_eq!(unique(&mut vus, "a".into()), "a");
        assert_eq!(unique(&mut vus, "a".into()), "a-2");
    }
    #[test]
    fn emails() {
        assert!(email_valable("client@example.com"));
        assert!(!email_valable("client@example"));
        assert!(!email_valable("a b@example.com"));
        assert!(!email_valable("x"));
    }
    #[test]
    fn panier_dans_le_cookie() {
        let a = vec![Article { t: "c".into(), i: "support-casque".into(), c: "noir".into(), s: false, q: 2 }];
        let v = cookie_panier(&a);
        let brut = v.to_str().unwrap().split(';').next().unwrap().to_string();
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, HeaderValue::from_str(&brut).unwrap());
        let lu = lire_panier(&h);
        assert_eq!(lu.len(), 1);
        assert_eq!(lu[0].i, "support-casque");
        assert_eq!(lu[0].q, 2);
    }
    #[test]
    fn reglages_formulaire() {
        let f: Vec<(String, String)> = [("b_nom", "<b>Essai</b>"), ("p_marge", "100"), ("p_tva", "1"), ("c_id", ""), ("c_nom", "Rouge"), ("c_hex", "#ff0000"), ("c_id", ""), ("c_nom", ""), ("c_hex", "#888888"),
            ("pr_id", ""), ("pr_nom", "Nouveau modèle"), ("pr_categorie", ""), ("pr_poids", "30"), ("pr_minutes", "abc"), ("pr_description", "")]
            .iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let r = reglages_du_formulaire(&f);
        assert_eq!(r.params.marge, 100.0);
        assert!(r.params.tva);
        assert_eq!(r.params.bobine, 20.0);
        assert_eq!(r.couleurs.len(), 1);
        assert_eq!(r.couleurs[0].id, "rouge");
        assert_eq!(r.produits[0].id, "nouveau-modele");
        assert_eq!(r.produits[0].minutes, 60.0);
    }
}
