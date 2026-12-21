# NidPie — votre plateforme de marchés perso

- **Serveur** (Rust) sur le ZimaOS : site web, données, surveillance des prix 24 h/24, alertes Telegram.
- **Site** : graphiques en chandeliers, outils de dessin, liste de suivi (cryptos, actions, indices, ETF), alarmes. Il s'installe sur le téléphone comme une application.
- **NidPieBar.exe** (Rust) : le bandeau de prix et l'icône près de l'horloge sur Windows, synchronisés avec le serveur.

Sources des prix : Binance pour les cryptos, Yahoo Finance pour les actions, indices et ETF. Gratuit et sans compte.
Les cotations d'actions Yahoo peuvent avoir quelques minutes de retard selon la bourse.

---

## 1. Installer le serveur sur le ZimaOS

Le serveur est construit automatiquement par GitHub à chaque modification. Le Zima n'a donc plus rien à compiler : il télécharge l'image toute prête. **Watchtower** vérifie toutes les 10 minutes s'il existe une nouvelle version et l'installe tout seul. Vos données sont conservées.

Dans le terminal du Zima (Réglages → Mode développeur → Terminal web) :

```
mkdir -p /DATA/AppData/vigie && cd /DATA/AppData/vigie
curl -fsSL -o docker-compose.yml https://raw.githubusercontent.com/Cedwik/NidPie/main/docker-compose.yml
sed -i 's/change-moi/VOTRE-CODE/' docker-compose.yml
sudo docker compose up -d
```

Remplacez `VOTRE-CODE` par le code d'accès de votre choix.

**Accès sécurisé (obligatoire pour les applis)** : installez Tailscale sur le Zima et sur vos appareils, activez *HTTPS Certificates* dans la console Tailscale (onglet DNS), puis sur le Zima :

```
sudo docker exec $(sudo docker ps --format '{{.Names}}' | grep -i tailscale | head -1) tailscale serve --bg 8420
```

NidPie est alors joignable en `https://NOM-DU-ZIMA.VOTRE-RESEAU.ts.net`, depuis vos seuls appareils, sans aucun port ouvert. L'appli Android et NidPieBar n'acceptent que les adresses https.

- Pour voir les messages du serveur : `sudo docker logs -f vigie`.
- Pour connaître la version installée et la dernière publiée, avec leur date : ⚙ Réglages → Version, sur le site.
- Pour forcer une mise à jour sans attendre : `cd /DATA/AppData/vigie && sudo docker compose pull && sudo docker compose up -d`.

> Si le téléchargement de l'image échoue avec `unauthorized` ou `denied`, rendez le paquet public : sur GitHub, ouvrez votre profil → **Packages** → **vigie** → **Package settings** → **Change visibility** → **Public**.

<details><summary>Ancienne méthode : compiler sur le Zima</summary>

Copiez tout le dépôt dans `/DATA/AppData/vigie`, puis lancez `sudo docker compose -f docker-compose.local.yml up -d --build`.
</details>

## 2. Alertes Telegram (même téléphone verrouillé)

Sur le site, ouvrez **⚙ Réglages**, puis **Alertes Telegram**, et suivez les 3 étapes :
1. Dans Telegram, ouvrez **@BotFather**, envoyez `/newbot` et récupérez le **jeton**.
2. Collez le jeton, puis cliquez sur **Enregistrer**.
3. Envoyez `/start` à votre nouveau bot, cliquez sur **Détecter ma conversation**, puis sur **Envoyer un test**.

## 3. Sur le téléphone

- **À la maison (Wi-Fi)** : ouvrez l'adresse https de NidPie dans Chrome, puis menu **⋮ → Ajouter à l'écran d'accueil**.
- **En dehors de chez vous** : installez **Tailscale** (gratuit) sur le Zima (boutique d'applications ZimaOS) et sur le téléphone.
  Pour une vraie installation d'application, avec notifications du navigateur, il faut une adresse en HTTPS. Pour l'obtenir, tapez sur le Zima :
  `tailscale serve --bg 8420`
  Vous obtenez une adresse du type `https://zima.votre-reseau.ts.net`. Ouvrez-la sur le téléphone et ajoutez-la à l'écran d'accueil.
- Dans tous les cas, les **alertes Telegram** arrivent partout, sans rien de plus.

## 4. NidPieBar sur Windows

1. Sur le site, ouvrez **⚙ Réglages** et cliquez sur **Télécharger NidPieBar.exe**. Vous le trouvez aussi dans les [Releases GitHub](https://github.com/Cedwik/NidPie/releases/latest).
2. Lancez-le. Au premier démarrage, la fenêtre **Connexion** s'ouvre : indiquez l'adresse https du serveur (`https://….ts.net`) et votre identifiant.
3. Utilisation :
   - **Bandeau** : glissez-le pour le déplacer. Un double-clic ou un clic droit ouvre les alarmes et les réglages.
   - **Icône près de l'horloge** : passez la souris dessus pour voir les prix, faites un clic droit pour le menu (ouvrir le site, afficher ou masquer le bandeau, lancement au démarrage, quitter).
   - **Onglet Bandeau** : choisissez quels symboles de votre liste de suivi apparaissent dans le bandeau.
   - Une alarme créée sur le PC, le site ou le téléphone est la même partout. Quand elle se déclenche, vous recevez une notification Windows **et** un message Telegram.

Windows SmartScreen peut afficher « Windows a protégé votre ordinateur », car l'exe n'est pas signé. Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.

## Liste de suivi

- **Réorganiser** : glissez la poignée ⋮⋮ à gauche d'un symbole, y compris vers un autre groupe.
- **Groupes** : utilisez **＋ Groupe**. Cliquez sur le titre d'un groupe pour le replier ; son menu ⋯ permet de le renommer, le déplacer ou le supprimer.
- **Menu d'un symbole** : bouton ⋯, clic droit ou appui long sur téléphone. Vous y trouvez favori, drapeau de couleur, groupe, création d'alarme et suppression.
- **Favoris ★** : ils apparaissent dans la barre de raccourcis sous l'en-tête, et dans le bandeau NidPieBar si vous n'y avez pas choisi d'autres symboles.
- **Unités de temps** : 1m, 5m, 15m, 30m, 1H, 2H, 4H, 1J, 1S, 1M (mois), 3M (trimestre).

## Graphiques et analyse

- **Indicateurs (ƒx)** : 3 moyennes mobiles (SMA ou EMA, période et couleur réglables), bandes de Bollinger, volume, RSI et MACD dans des panneaux séparés.
- **Comparer (⇄)** : superposez jusqu'à 3 autres symboles sur le graphique. L'échelle passe en **%**, et toutes les courbes partent de 0 % au début de la zone affichée : vous voyez directement lequel a le plus progressé. Retirez une comparaison avec ✕ dans la légende.
- **Historique** : faites défiler le graphique vers la gauche pour charger les années précédentes automatiquement.
- **Disposition (⊞)** : 1, 2, 3 ou 4 graphiques à la fois. Cliquez sur le nom d'un petit graphique pour changer de symbole, et sur ⤢ pour l'afficher dans le grand graphique.
- **Notes (📝)** : un bloc-notes pour chaque symbole, enregistré automatiquement. L'icône devient dorée quand le symbole a une note.
- **Tri de la liste (⇅)** : par variation, par nom ou par prix. Le tri s'applique dans chaque groupe.

## Portefeuille

Dans l'onglet **Portefeuille** (« Portef. » sur téléphone), ajoutez ce que vous détenez : symbole, quantité et, si vous le souhaitez, votre prix moyen d'achat.
Vous voyez alors la valeur de chaque position, la valeur totale en euros (les dollars sont convertis au cours EUR/USD), la répartition, et vos gains ou pertes.

## Alarmes

- **Prix cible** : l'alarme sonne quand le prix franchit un niveau.
- **Variation %** : l'alarme sonne quand le symbole bouge de X % ou plus. C'est mesuré sur 24 h pour les cryptos et sur la journée pour les actions, à la hausse, à la baisse ou dans les deux sens.

Les alertes arrivent sur Telegram, sur le site et dans NidPieBar.

## Appli Android et widget

Téléchargez **NidPie.apk** depuis ⚙ Réglages sur le site, ou depuis les [Releases](https://github.com/Cedwik/NidPie/releases/latest).
- Au premier lancement, indiquez l'adresse de la maison, éventuellement celle de l'extérieur (Tailscale), et votre code. L'appli choisit seule l'adresse qui répond.
- **Widget** : appui long sur l'écran d'accueil → Widgets → NidPie. Il affiche vos favoris ★ avec leur prix et leur variation, et se met à jour toutes les 15 minutes ou d'un appui sur ↻. Un appui sur une ligne ouvre le symbole.
- Appui long sur l'icône de l'appli → **Connexion** pour changer d'adresse.

## Thèmes et langues

- ⚙ Réglages → **Apparence** : Sombre, Clair ou Personnalisé (choix de 6 couleurs). Le thème est enregistré sur chaque appareil.
- ⚙ Réglages → **Langue** : français ou anglais. NidPieBar et les messages Telegram suivent la langue choisie sur le site. L'appli Android suit la langue du téléphone.

## Portefeuille : historique et agenda

- **Historique** : un graphique de la valeur totale. « Réel » se remplit d'un point par jour, enregistré par le serveur. « Simulation » montre ce qu'aurait valu votre portefeuille actuel dans le passé. Périodes : 1M, 3M, 1A ou Tout.
- **Agenda des actions suivies** : prochaines publications de résultats (avec le bénéfice par action attendu), dates de détachement et de versement des dividendes, dividende annuel et rendement. Un appui sur une ligne ouvre l'action.

## Actualité

Sur la page d'accueil (clic sur « NidPie »), un résumé jour par jour des 7 derniers jours :
- **En bref** : les 3 sujets les plus repris de la journée, puis le détail avec un lien vers chaque article.
- Un sujet couvert par plusieurs sources passe devant, et les symboles de votre liste qu'il concerne sont indiqués.
- **Sources** : Réserve fédérale, BCE, SEC (communiqués officiels), MarketWatch, BBC Business, Le Monde Économie, Les Echos, L'Echo et CoinDesk. Le serveur les lit toutes les 30 minutes et garde 14 jours d'archives.
- **Toutes les langues / Ma langue** : choix enregistré sur chaque appareil.
- Aucun texte n'est réécrit : titres et résumés sont ceux des sources.

## Sécurité

Voir [SECURITE.md](SECURITE.md). En bref : n'ouvrez pas le port 8420 sur votre box (utilisez Tailscale), choisissez un code d'au moins 8 caractères, et protégez votre compte GitHub par la double authentification. Si vous accédez au site par un nom de domaine à vous (autre que `.local`, `.lan` ou `.ts.net`), ajoutez-le dans la variable `VIGIE_HOSTS` du conteneur.

## Raccourcis du site (ordinateur)

- `/` ou `Ctrl+K` : rechercher un symbole
- `Échap` : annuler l'outil de dessin en cours
- `Suppr` : effacer le dessin sélectionné
- Un clic sur un dessin le sélectionne. Faites glisser ses poignées pour le modifier, ou le dessin entier pour le déplacer.

## Contenu du dossier

| Dossier | Rôle |
|---|---|
| `server/` | Serveur Rust (axum) : API, stockage, alarmes, Telegram |
| `web/` | Site (HTML/JS + Lightweight Charts de TradingView, licence Apache 2.0) |
| `nidpiebar/` | Application Windows Rust (egui + tray-icon) |
| `Dockerfile`, `docker-compose.yml` | Installation sur le ZimaOS |
