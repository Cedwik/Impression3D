//! Pages HTML, générées par le serveur. Le site n'utilise aucun JavaScript.
use crate::store::{Chiffrage, Client, Commande, Couleur, Devis, Produit, Reglages, STATUTS};
use crate::stl;

pub struct Ctx<'a> {
    pub nom: &'a str,
    pub version: &'a str,
    pub panier: u32,
}

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}
pub fn eur(v: f64) -> String {
    format!("{:.2}\u{a0}€", v).replace('.', ",")
}
pub fn duree(minutes: f64) -> String {
    let m = minutes.round().max(0.0) as u64;
    format!("{} h {:02}", m / 60, m % 60)
}
fn nb(v: f64) -> String {
    format!("{v}")
}

pub fn page(ctx: &Ctx, titre: &str, actif: &str, corps: &str) -> String {
    let lien = |href: &str, txt: &str, id: &str| format!(r#"<a href="{href}"{}>{txt}</a>"#, if id == actif { r#" class="actif" aria-current="page""# } else { "" });
    let v = esc(ctx.version);
    let nom = esc(ctx.nom);
    format!(
        r#"<!DOCTYPE html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{titre} — {nom}</title>
<link rel="icon" href="/icone.svg">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=Bricolage+Grotesque:wght@500;700&family=IBM+Plex+Sans:wght@400;500;600&family=IBM+Plex+Mono:wght@400;500&display=swap" rel="stylesheet">
<link rel="stylesheet" href="/style.css?v={v}">
</head>
<body>
<div class="test">Version de test : aucun paiement, aucune commande réelle.</div>
<header class="site wrap">
<a class="logo" href="/">{nom}</a>
<nav aria-label="Navigation principale">{cat}{dev}{eta}<a href="/panier" class="panier{pa}">Panier ({n})</a></nav>
</header>
{corps}
<footer class="site"><div class="wrap rang entre"><span>{nom} · version {v}</span><a href="/admin">Administration</a></div></footer>
</body>
</html>"#,
        titre = esc(titre),
        cat = lien("/#catalogue", "Catalogue", "catalogue"),
        dev = lien("/devis", "Sur mesure", "devis"),
        eta = lien("/#etapes", "Comment ça marche", "etapes"),
        pa = if actif == "panier" { " actif" } else { "" },
        n = ctx.panier,
    )
}

fn message(texte: &str, ok: bool) -> String {
    if texte.is_empty() {
        return String::new();
    }
    format!(r#"<p class="msg{}" role="{}">{}</p>"#, if ok { " ok" } else { "" }, if ok { "status" } else { "alert" }, esc(texte))
}

fn pastilles(couleurs: &[Couleur]) -> String {
    let mut o = String::from(r#"<fieldset class="groupe"><legend>Couleur</legend><div class="pastilles">"#);
    for (i, c) in couleurs.iter().enumerate() {
        o.push_str(&format!(
            r#"<label><input type="radio" name="couleur" value="{}"{}><span class="rond" style="background:{}"></span><span class="petit">{}</span></label>"#,
            esc(&c.id), if i == 0 { " checked" } else { "" }, esc(&c.hex), esc(&c.nom)
        ));
    }
    o.push_str("</div></fieldset>");
    o
}
const QUANTITE: &str = r#"<div class="champ" style="max-width:140px"><label for="quantite">Quantité</label><input id="quantite" name="quantite" type="number" min="1" max="500" value="1" required></div>"#;

// ---------------------------------------------------------------- accueil
pub fn accueil(r: &Reglages) -> String {
    let mut cartes = String::new();
    for p in &r.produits {
        cartes.push_str(&format!(
            r#"<a class="carte" href="/produit/{id}"><div class="photo">Photo à venir</div><div class="txt"><strong>{nom}</strong><span class="mono petit muted">{poids} g · {duree}</span><span class="prix">{prix}</span></div></a>"#,
            id = esc(&p.id), nom = esc(&p.nom), poids = nb(p.poids), duree = duree(p.minutes), prix = eur(r.params.prix_ligne(p.poids, p.minutes, 1)),
        ));
    }
    if cartes.is_empty() {
        cartes = r#"<p class="muted">Le catalogue est vide pour le moment.</p>"#.into();
    }
    let ticket = r.produits.first().map(|p| format!(
        r#"<div class="ticket" aria-label="Exemple de prix"><div class="l gris"><span>Exemple de prix</span><span>catalogue</span></div><div style="font-size:1.05rem;color:#fff">{nom}</div><div class="l sep"><span>PLA</span><span>{poids} g</span></div><div class="l"><span>Impression</span><span>{duree}</span></div><div class="l sep" style="align-items:baseline"><span>Prix</span><span class="gros">{prix}</span></div><div class="gris petit">Expédié sous {delai} jours ouvrables</div></div>"#,
        nom = esc(&p.nom), poids = nb(p.poids), duree = duree(p.minutes), prix = eur(r.params.prix_ligne(p.poids, p.minutes, 1)), delai = nb(r.boutique.delai),
    )).unwrap_or_default();
    format!(
        r##"<main>
<section class="hero wrap">
<div class="pile">
<p class="mono petit" style="color:var(--accent);text-transform:uppercase;letter-spacing:.06em">Imprimé en Belgique · PLA · à la commande</p>
<h1>Vos pièces imprimées en 3D, lancées dès la commande.</h1>
<p class="muted" style="font-size:1.15rem;max-width:52ch">Choisissez un modèle du catalogue ou déposez votre fichier. Le prix est calculé sur la matière et le temps d'impression.</p>
<div class="rang"><a class="btn" href="/devis">Obtenir un devis immédiat</a><a class="btn clair" href="#catalogue">Voir le catalogue</a></div>
</div>
{ticket}
</section>
<section class="bande" id="etapes"><div class="wrap pile" style="gap:28px">
<h2>Comment ça marche</h2>
<div class="etapes">
<div class="pile" style="gap:6px"><span class="mono petit" style="color:var(--accent)">01</span><h3>Vous choisissez</h3><p class="muted">Un modèle du catalogue, ou votre propre fichier STL. Vous choisissez la couleur et la quantité.</p></div>
<div class="pile" style="gap:6px"><span class="mono petit" style="color:var(--accent)">02</span><h3>Le prix s'affiche</h3><p class="muted">Le site mesure la quantité de PLA et la durée d'impression. Vous voyez le prix avant de commander.</p></div>
<div class="pile" style="gap:6px"><span class="mono petit" style="color:var(--accent)">03</span><h3>L'impression démarre</h3><p class="muted">Votre pièce entre dans la file d'impression. Elle est contrôlée, emballée et expédiée.</p></div>
</div></div></section>
<section class="bloc wrap pile" id="catalogue" style="gap:24px"><h2>Catalogue</h2><div class="grille">{cartes}</div></section>
<section class="wrap" style="padding-bottom:48px"><div class="cta"><div class="pile" style="gap:6px;flex:1 1 380px"><h2>Vous avez déjà votre fichier ?</h2><p>Déposez-le et recevez un prix en quelques secondes.</p></div><a class="btn" href="/devis">Déposer un fichier</a></div></section>
</main>"##
    )
}

// ---------------------------------------------------------------- fiche produit
pub fn produit(r: &Reglages, p: &Produit) -> String {
    let taxe = if r.params.tva { "TVA comprise" } else { "TVA non applicable" };
    format!(
        r#"<main class="deux wrap">
<div class="photo" style="height:440px;border-radius:12px">Photo à venir</div>
<form class="pile" style="gap:20px" method="post" action="/panier/ajouter">
<input type="hidden" name="type" value="c"><input type="hidden" name="id" value="{id}">
<p class="petit muted"><a href="/#catalogue">Catalogue</a> / {cat}</p>
<h1>{nom}</h1>
<p class="muted">{desc}</p>
<div class="rang" style="align-items:baseline"><span class="prix" style="font-size:2.6rem">{prix}</span><span class="petit muted">par pièce · {taxe} · hors emballage et port</span></div>
{pastilles}
{QUANTITE}
<button class="btn" type="submit">Ajouter au panier</button>
<div class="boite pile mono petit" style="gap:8px">
<div class="rang entre"><span class="muted">Matière</span><span>PLA · {poids} g</span></div>
<div class="rang entre"><span class="muted">Temps d'impression</span><span>{duree} par pièce</span></div>
<div class="rang entre"><span class="muted">Expédition</span><span>sous {delai} jours ouvrables</span></div>
</div>
</form>
</main>"#,
        id = esc(&p.id), cat = esc(if p.categorie.is_empty() { "Modèle" } else { &p.categorie }), nom = esc(&p.nom), desc = esc(&p.description),
        prix = eur(r.params.prix_ligne(p.poids, p.minutes, 1)), pastilles = pastilles(&r.couleurs),
        poids = nb(p.poids), duree = duree(p.minutes), delai = nb(r.boutique.delai),
    )
}

// ---------------------------------------------------------------- devis sur mesure
fn depot(r: &Reglages, max_mo: usize) -> String {
    format!(
        r#"<form class="pile" method="post" action="/devis" enctype="multipart/form-data">
<div class="depot">
<svg aria-hidden="true" width="36" height="36" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" style="color:var(--accent)"><path d="M12 16V4"/><path d="M7 9l5-5 5 5"/><path d="M4 16v3a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-3"/></svg>
<label for="fichier" style="font-size:1.1rem">Choisissez votre fichier STL</label>
<span class="petit muted">Dimensions en millimètres · {max_mo} Mo au maximum · pièce jusqu'à {x} × {y} × {z} mm</span>
<input id="fichier" name="fichier" type="file" accept=".stl" required>
</div>
<button class="btn" type="submit" style="align-self:flex-start">Calculer le prix</button>
</form>"#,
        x = nb(r.plateau[0]), y = nb(r.plateau[1]), z = nb(r.plateau[2]),
    )
}
const NOTE_ESTIMATION: &str = r#"<p class="petit muted">Le poids et la durée sont estimés à partir du volume de la pièce, sans trancheur : le prix définitif peut varier. Votre fichier n'est utilisé que pour votre commande.</p>"#;
const ENTETE_DEVIS: &str = r#"<div class="pile" style="gap:8px;max-width:640px"><h1>Devis immédiat pour votre fichier</h1><p class="muted" style="font-size:1.1rem">Déposez un fichier STL. Le site estime la matière et le temps d'impression, puis affiche le prix.</p></div>"#;

pub fn devis_depot(r: &Reglages, max_mo: usize, erreur: &str) -> String {
    format!(
        r#"<main class="wrap pile" style="gap:28px;padding-top:20px;padding-bottom:64px">{ENTETE_DEVIS}{msg}<div style="max-width:640px" class="pile">{depot}{NOTE_ESTIMATION}</div></main>"#,
        msg = message(erreur, false), depot = depot(r, max_mo),
    )
}

pub fn devis_resultat(r: &Reglages, max_mo: usize, id: &str, d: &Devis) -> String {
    let resume = format!(
        r#"<div class="boite rang entre"><div class="pile" style="gap:2px;min-width:0"><span class="mono" style="overflow-wrap:anywhere">{nom}</span><span class="petit muted">{x:.1} × {y:.1} × {z:.1} mm · {vol:.1} cm³</span></div><span class="etat{cls}">{etat}</span></div>"#,
        nom = esc(&d.nom), x = d.geo.dims[0], y = d.geo.dims[1], z = d.geo.dims[2], vol = d.geo.volume / 1000.0,
        cls = if d.imprimable { "" } else { " non" }, etat = if d.imprimable { "Imprimable" } else { "Non imprimable" },
    );
    let suite = if d.imprimable {
        let option = |renf: bool, libelle: &str, coche: bool| {
            let (poids, minutes) = stl::estimer(&r.params, &d.geo, renf);
            format!(
                r#"<label class="choix"><input type="radio" name="solidite" value="{v}"{c}><span><strong>{libelle}</strong><br><span class="mono petit muted">{poids} g · {duree}</span></span><span class="prix">{prix}</span></label>"#,
                v = if renf { "renforcee" } else { "standard" }, c = if coche { " checked" } else { "" },
                poids = nb(poids), duree = duree(minutes), prix = eur(r.params.prix_ligne(poids, minutes, 1)),
            )
        };
        format!(
            r#"<form class="pile" style="gap:20px" method="post" action="/panier/ajouter">
<input type="hidden" name="type" value="f"><input type="hidden" name="id" value="{id}">
<fieldset class="groupe"><legend>Solidité · prix par pièce</legend><div class="pile" style="gap:10px">{std}{renf}</div></fieldset>
{pastilles}
{QUANTITE}
<button class="btn" type="submit" style="align-self:flex-start">Ajouter au panier</button>
<p class="petit muted">Prix hors emballage et port · expédié sous {delai} jours ouvrables.</p>
</form>"#,
            id = esc(id), std = option(false, "Standard (remplissage 15 %)", true), renf = option(true, "Renforcée (remplissage 40 %)", false),
            pastilles = pastilles(&r.couleurs), delai = nb(r.boutique.delai),
        )
    } else {
        message(&d.raison, false)
    };
    format!(
        r#"<main class="wrap pile" style="gap:28px;padding-top:20px;padding-bottom:64px">{ENTETE_DEVIS}
<div class="deux" style="padding:0"><div class="pile" style="gap:20px">{resume}{suite}{NOTE_ESTIMATION}</div>
<div class="pile"><h2 style="font-size:1.4rem">Un autre fichier ?</h2>{depot}</div></div></main>"#,
        depot = depot(r, max_mo),
    )
}

// ---------------------------------------------------------------- panier
pub fn panier(r: &Reglages, c: &Chiffrage, erreur: &str, client: &Client) -> String {
    let tete = format!(r#"<main class="wrap pile" style="gap:24px;padding-top:20px;padding-bottom:64px"><h1>Panier</h1>{}"#, message(erreur, false));
    if c.lignes.is_empty() {
        return format!(r##"{tete}<p class="muted">Votre panier est vide.</p><div class="rang"><a class="btn" href="/#catalogue">Voir le catalogue</a><a class="btn clair" href="/devis">Déposer un fichier</a></div></main>"##);
    }
    let mut lignes = String::new();
    for (i, l) in c.lignes.iter().enumerate() {
        let solidite = match l.solidite.as_deref() {
            Some("renforcee") => " · renforcée",
            Some(_) => " · standard",
            None => "",
        };
        lignes.push_str(&format!(
            r#"<tr><td><strong style="overflow-wrap:anywhere">{lib}</strong><br><span class="petit muted">{coul} · {poids} g · {duree} par pièce{solidite}</span></td><td class="mono">{q}</td><td class="d mono">{prix}</td><td class="d"><form method="post" action="/panier/retirer"><input type="hidden" name="index" value="{i}"><button class="btn clair mini" type="submit" aria-label="Retirer {lib}">Retirer</button></form></td></tr>"#,
            lib = esc(&l.libelle), coul = esc(&l.couleur_nom), poids = nb(l.poids), duree = duree(l.minutes), q = l.quantite, prix = eur(l.prix),
        ));
    }
    format!(
        r#"{tete}<div class="deux" style="padding:0">
<div class="boite defile" style="flex:1 1 560px"><table><thead><tr><th>Article</th><th>Qté</th><th class="d">Prix</th><th></th></tr></thead><tbody>{lignes}</tbody>
<tfoot><tr><td colspan="2">Emballage et préparation</td><td class="d mono">{colis}</td><td></td></tr>
<tr><td colspan="2"><strong>Total</strong> <span class="petit muted">{taxe}</span></td><td class="d prix">{total}</td><td></td></tr></tfoot></table>
<p class="petit muted" style="margin-top:10px">Frais de port non compris dans cette version de test.</p></div>
<form class="boite pile" style="flex:1 1 320px" method="post" action="/commande">
<h2 style="font-size:1.4rem">Vos coordonnées</h2>
<div class="champ"><label for="nom">Nom</label><input id="nom" name="nom" type="text" autocomplete="name" required maxlength="80" value="{nom}"></div>
<div class="champ"><label for="email">E-mail</label><input id="email" name="email" type="email" autocomplete="email" required maxlength="120" value="{email}"></div>
<div class="champ"><label for="adresse">Adresse de livraison</label><textarea id="adresse" name="adresse" rows="3" autocomplete="street-address" maxlength="300">{adresse}</textarea></div>
<div class="champ"><label for="remarque">Remarque (facultatif)</label><textarea id="remarque" name="remarque" rows="2" maxlength="500">{remarque}</textarea></div>
<button class="btn" type="submit">Enregistrer la commande de test</button>
</form></div></main>"#,
        colis = eur(c.colis), total = eur(c.total), taxe = if r.params.tva { "TVA comprise" } else { "TVA non applicable" },
        nom = esc(&client.nom), email = esc(&client.email), adresse = esc(&client.adresse), remarque = esc(&client.remarque),
    )
}

pub fn confirmation(numero: u64, total: f64) -> String {
    format!(
        r#"<main class="wrap pile" style="gap:24px;padding-top:20px;padding-bottom:64px"><h1>Commande enregistrée</h1><div class="boite pile"><p>Commande n° {numero} · total {total}.</p><p class="muted petit">Version de test : rien n'a été payé et aucune impression n'est lancée.</p><a class="btn" href="/" style="align-self:flex-start">Retour à l'accueil</a></div></main>"#,
        total = eur(total),
    )
}

pub fn introuvable() -> String {
    r##"<main class="wrap pile" style="padding-top:20px;padding-bottom:64px"><h1>Page introuvable</h1><p><a href="/#catalogue">Retour au catalogue</a></p></main>"##.to_string()
}

// ---------------------------------------------------------------- administration
pub fn admin_connexion(erreur: &str) -> String {
    format!(
        r#"<main class="wrap pile" style="gap:24px;padding-top:20px;padding-bottom:64px"><h1>Administration</h1>{}
<form class="boite pile" style="max-width:420px" method="post" action="/admin/connexion">
<div class="champ"><label for="code">Code d'accès</label><input id="code" name="code" type="password" autocomplete="current-password" required></div>
<button class="btn" type="submit">Se connecter</button></form></main>"#,
        message(erreur, false)
    )
}

fn champ(nom: &str, libelle: &str, valeur: &str, genre: &str) -> String {
    format!(r#"<div class="champ"><label for="{nom}">{libelle}</label><input id="{nom}" name="{nom}" type="{genre}" step="any" value="{}"></div>"#, esc(valeur))
}

pub fn admin(r: &Reglages, commandes: &[Commande], msg: &str, ok: bool) -> String {
    let mut lignes = String::new();
    for c in commandes.iter().rev() {
        let mut articles = String::new();
        for l in &c.lignes {
            let stl = l.devis_id.as_ref().map(|d| format!(r#" <a href="/admin/fichiers/{}" download="{}">Télécharger le STL</a>"#, esc(d), esc(&l.libelle))).unwrap_or_default();
            articles.push_str(&format!(r#"<div class="petit">{} × {} ({}, {} g, {}){}</div>"#, l.quantite, esc(&l.libelle), esc(&l.couleur_nom), nb(l.poids), duree(l.minutes), stl));
        }
        let options: String = STATUTS.iter().map(|s| format!(r#"<option{}>{s}</option>"#, if *s == c.statut { " selected" } else { "" })).collect();
        let date = chrono::DateTime::parse_from_rfc3339(&c.date).map(|d| d.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string()).unwrap_or_else(|_| c.date.clone());
        let mut client = format!("<strong>{}</strong><br>{}", esc(&c.client.nom), esc(&c.client.email));
        if !c.client.adresse.is_empty() {
            client.push_str(&format!("<br>{}", esc(&c.client.adresse)));
        }
        if !c.client.remarque.is_empty() {
            client.push_str(&format!("<br>« {} »", esc(&c.client.remarque)));
        }
        lignes.push_str(&format!(
            r#"<tr><td class="mono">{n}</td><td class="petit">{date}</td><td class="petit">{client}</td><td>{articles}</td><td class="d mono">{total}</td><td><form class="rang" method="post" action="/admin/commandes/{n}"><select name="statut" aria-label="Statut de la commande {n}" style="width:auto">{options}</select><button class="btn clair mini" type="submit">OK</button></form></td></tr>"#,
            n = c.numero, date = esc(&date), total = eur(c.total),
        ));
    }
    if lignes.is_empty() {
        lignes = r#"<tr><td colspan="6" class="muted">Aucune commande pour le moment.</td></tr>"#.into();
    }
    let p = &r.params;
    let prix = [
        ("p_bobine", "Prix de la bobine (€/kg)", p.bobine), ("p_puissance", "Puissance moyenne (W)", p.puissance), ("p_kwh", "Électricité (€/kWh)", p.kwh),
        ("p_machine", "Prix de l'imprimante (€)", p.machine), ("p_vie", "Durée de vie (h)", p.vie), ("p_echec", "Impressions ratées (%)", p.echec),
        ("p_manut", "Manutention par pièce (min)", p.manut), ("p_taux", "Taux horaire (€/h)", p.taux), ("p_colis", "Emballage par commande (€)", p.colis),
        ("p_marge", "Marge (%)", p.marge), ("p_mini", "Prix minimum par pièce (€)", p.mini),
    ];
    let estim = [("p_densite", "Densité du PLA (g/cm³)", p.densite), ("p_debit", "Débit moyen (g/h)", p.debit), ("p_demarrage", "Temps de démarrage (min)", p.demarrage), ("p_paroi", "Épaisseur de coque (mm)", p.paroi)];
    let champs = |liste: &[(&str, &str, f64)]| liste.iter().map(|(n, l, v)| champ(n, l, &nb(*v), "number")).collect::<String>();

    let ligne_couleur = |c: &Couleur| format!(
        r#"<div class="rang"><input type="hidden" name="c_id" value="{}"><input type="color" name="c_hex" value="{}" aria-label="Teinte" style="width:46px;height:46px;padding:2px"><input type="text" name="c_nom" value="{}" aria-label="Nom de la couleur" placeholder="Nouvelle couleur" style="flex:1 1 160px;width:auto"></div>"#,
        esc(&c.id), esc(&c.hex), esc(&c.nom)
    );
    let mut couleurs: String = r.couleurs.iter().map(ligne_couleur).collect();
    couleurs.push_str(&ligne_couleur(&Couleur { id: String::new(), nom: String::new(), hex: "#888888".into() }));

    let ligne_produit = |x: &Produit, nouveau: bool| format!(
        r#"<div class="pile" style="gap:8px;border-top:1px solid var(--line);padding-top:12px"><input type="hidden" name="pr_id" value="{id}"><div class="champs">
<div class="champ"><label>Nom<input type="text" name="pr_nom" value="{nom}"{ph}></label></div>
<div class="champ"><label>Catégorie<input type="text" name="pr_categorie" value="{cat}"></label></div>
<div class="champ"><label>Poids (g)<input type="number" step="any" name="pr_poids" value="{poids}"></label></div>
<div class="champ"><label>Durée (min)<input type="number" step="any" name="pr_minutes" value="{min}"></label></div></div>
<div class="champ"><label>Description<input type="text" name="pr_description" value="{desc}"></label></div></div>"#,
        id = esc(&x.id), nom = esc(&x.nom), cat = esc(&x.categorie), poids = nb(x.poids), min = nb(x.minutes), desc = esc(&x.description),
        ph = if nouveau { r#" placeholder="Nouveau modèle""# } else { "" },
    );
    let mut produits: String = r.produits.iter().map(|x| ligne_produit(x, false)).collect();
    produits.push_str(&ligne_produit(&Produit { poids: 50.0, minutes: 120.0, ..Produit::default() }, true));

    format!(
        r#"<main class="wrap pile" style="gap:32px;padding-top:20px;padding-bottom:64px">
<div class="rang entre"><h1>Administration</h1><form method="post" action="/admin/deconnexion"><button class="btn clair mini" type="submit">Se déconnecter</button></form></div>
{msg}
<section class="pile"><div class="rang entre"><h2>Commandes</h2><a class="btn clair mini" href="/admin">Actualiser</a></div>
<div class="boite defile"><table><thead><tr><th>N°</th><th>Date</th><th>Client</th><th>Articles</th><th class="d">Total</th><th>Statut</th></tr></thead><tbody>{lignes}</tbody></table></div></section>
<form class="pile" style="gap:20px" method="post" action="/admin/reglages">
<h2>Réglages</h2>
<div class="boite pile"><h3>Boutique</h3><div class="champs">{b_nom}{b_delai}{pl0}{pl1}{pl2}</div></div>
<div class="boite pile"><h3>Prix</h3><div class="champs">{prix}</div><label class="rang" style="font-weight:400"><input type="checkbox" name="p_tva" value="1"{tva} style="width:18px;height:18px"> Je facture la TVA (21 %). Décoché : régime de franchise.</label></div>
<div class="boite pile"><h3>Estimation des fichiers clients</h3><div class="champs">{estim}</div></div>
<div class="boite pile"><h3>Couleurs</h3><p class="petit muted">Videz un nom pour supprimer la couleur. La dernière ligne sert à en ajouter une.</p><div class="pile" style="gap:10px">{couleurs}</div></div>
<div class="boite pile"><h3>Catalogue</h3><p class="petit muted">Videz un nom pour supprimer le modèle. Le dernier bloc sert à en ajouter un.</p><div class="pile" style="gap:14px">{produits}</div></div>
<button class="btn" type="submit" style="align-self:flex-start">Enregistrer les réglages</button>
</form></main>"#,
        msg = message(msg, ok),
        b_nom = champ("b_nom", "Nom de la boutique", &r.boutique.nom, "text"), b_delai = champ("b_delai", "Délai d'expédition (jours ouvrables)", &nb(r.boutique.delai), "number"),
        pl0 = champ("pl0", "Plateau X (mm)", &nb(r.plateau[0]), "number"), pl1 = champ("pl1", "Plateau Y (mm)", &nb(r.plateau[1]), "number"), pl2 = champ("pl2", "Plateau Z (mm)", &nb(r.plateau[2]), "number"),
        prix = champs(&prix), tva = if p.tva { " checked" } else { "" }, estim = champs(&estim),
    )
}
