# Vigie — votre plateforme de marchés perso

- **Serveur** (Rust) sur le ZimaOS : site web, données, surveillance des prix 24 h/24, alertes Telegram.
- **Site** : graphiques en chandeliers, outils de dessin, liste de suivi (cryptos, actions, indices, ETF), alarmes. Il s'installe sur le téléphone comme une application.
- **VigieBar.exe** (Rust) : le bandeau de prix et l'icône près de l'horloge sur Windows, synchronisés avec le serveur.

Sources des prix : Binance pour les cryptos, Yahoo Finance pour les actions, indices et ETF. Gratuit et sans compte.
Les cotations d'actions Yahoo peuvent avoir quelques minutes de retard selon la bourse.

---

## 1. Installer le serveur sur le ZimaOS

1. Décompressez l'archive et copiez le dossier **`vigie`** sur le Zima, dans `/DATA/AppData/vigie`.
   Vous pouvez passer par l'application Fichiers de ZimaOS ou par le partage réseau.
2. Ouvrez `docker-compose.yml` et remplacez `change-moi` par **votre code d'accès**.
3. Ouvrez un terminal sur le Zima (SSH, ou le terminal de ZimaOS) et tapez :

   ```
   cd /DATA/AppData/vigie
   docker compose up -d --build
   ```

   La première construction prend environ 5 à 15 minutes : elle compile le serveur **et** VigieBar.exe.
   Les fois suivantes, c'est beaucoup plus rapide.
4. Ouvrez `http://ADRESSE-DU-ZIMA:8420` dans un navigateur, puis entrez votre code.

Pour voir les messages du serveur : `docker logs -f vigie`.
Pour mettre à jour après une nouvelle version : recopiez les fichiers, puis relancez `docker compose up -d --build`.
Vos listes, dessins et alarmes sont conservés dans `/DATA/AppData/vigie/data`.

## 2. Alertes Telegram (même téléphone verrouillé)

Sur le site, ouvrez **⚙ Réglages**, puis **Alertes Telegram**, et suivez les 3 étapes :
1. Dans Telegram, ouvrez **@BotFather**, envoyez `/newbot` et récupérez le **jeton**.
2. Collez le jeton, puis cliquez sur **Enregistrer**.
3. Envoyez `/start` à votre nouveau bot, cliquez sur **Détecter ma conversation**, puis sur **Envoyer un test**.

## 3. Sur le téléphone

- **À la maison (Wi-Fi)** : ouvrez `http://ADRESSE-DU-ZIMA:8420` dans Chrome, puis menu **⋮ → Ajouter à l'écran d'accueil**.
- **En dehors de chez vous** : installez **Tailscale** (gratuit) sur le Zima (boutique d'applications ZimaOS) et sur le téléphone.
  Pour une vraie installation d'application, avec notifications du navigateur, il faut une adresse en HTTPS. Pour l'obtenir, tapez sur le Zima :
  `tailscale serve --bg 8420`
  Vous obtenez une adresse du type `https://zima.votre-reseau.ts.net`. Ouvrez-la sur le téléphone et ajoutez-la à l'écran d'accueil.
- Dans tous les cas, les **alertes Telegram** arrivent partout, sans rien de plus.

## 4. VigieBar sur Windows

1. Sur le site, ouvrez **⚙ Réglages** et cliquez sur **Télécharger VigieBar.exe**.
2. Lancez-le. Au premier démarrage, la fenêtre **Connexion** s'ouvre : indiquez l'adresse du serveur (`http://ADRESSE-DU-ZIMA:8420`) et votre code.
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
- **Favoris ★** : ils apparaissent dans la barre de raccourcis sous l'en-tête, et dans le bandeau VigieBar si vous n'y avez pas choisi d'autres symboles.
- **Unités de temps** : 1m, 5m, 15m, 30m, 1H, 2H, 4H, 1J, 1S, 1M (mois), 3M (trimestre).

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
| `vigiebar/` | Application Windows Rust (egui + tray-icon) |
| `Dockerfile`, `docker-compose.yml` | Installation sur le ZimaOS |
