# Audit de sécurité de NidPie (5 décembre 2026)

## Périmètre et méthode

Tout le dépôt a été revu : le serveur (Rust, axum), le site (JavaScript), NidPieBar (Rust, Windows), l'appli Android (Java), la construction GitHub Actions, les images Docker et le fichier d'application ZimaOS.

La revue du code suit les classes d'attaque de la méthode open source de Cloudflare (*security-audit*). Les corrections ont été vérifiées par des tests locaux : tests unitaires, serveur en mode simulé et navigateur sans interface. Les dépendances Rust ont été passées au crible de la base RustSec avec `cargo audit`.

Limites :
- Rien n'a été testé sur le Zima réel, ni sur un vrai téléphone ou un vrai PC Windows.
- Le nouveau conteneur (utilisateur sans privilèges) a été construit par GitHub, mais son démarrage n'a pas pu être testé ici.
- La procédure complète de la méthode (six phases, agents vérificateurs indépendants, registre de couverture) n'a pas été déroulée. Il s'agit d'une revue approfondie faite par une seule personne, pas d'une certification.

Personne à protéger : vous (un seul utilisateur, un seul code d'accès). Attaquants envisagés : un appareil ou une personne sur votre réseau local, une page web malveillante ouverte sur un de vos appareils, une appli Android malveillante sur votre téléphone, et la chaîne de publication (GitHub, actions tierces).

## Failles trouvées et corrigées

| # | Gravité | Problème | Correction |
|---|---|---|---|
| 1 | Moyenne | Aucune limite au nombre d'essais du code d'accès : on pouvait l'essayer en boucle depuis le réseau (ou depuis Internet si le port était ouvert sur la box). | 10 codes faux bloquent l'adresse IP 15 minutes. La comparaison se fait en temps constant. |
| 2 | Moyenne | La valeur d'exemple « change-moi », écrite dans le dépôt public, était acceptée comme vrai code si on oubliait de la changer. | Refusée : un code aléatoire de 10 caractères est alors généré et affiché dans les journaux du conteneur. |
| 3 | Moyenne | CORS ouvert à tous les sites : une page web malveillante ouverte sur un appareil du réseau pouvait interroger le serveur et lire ses réponses (par exemple pour deviner le code). | CORS supprimé : le site appelle son propre serveur, et NidPieBar et l'appli Android ne sont pas des navigateurs. |
| 4 | Moyenne | La clé de signature de l'appli Android était publique dans le dépôt : n'importe qui pouvait signer une fausse mise à jour qui se serait installée par-dessus NidPie. | Nouvelle clé, stockée uniquement dans les secrets GitHub (`ANDROID_KEYSTORE_B64`, `ANDROID_KEYSTORE_PASS`) et effacée de la machine de construction après usage. |
| 5 | Moyenne | Chaîne de publication : les actions GitHub étaient désignées par des étiquettes modifiables, avec des droits d'écriture pour toutes les tâches. Une action tierce compromise aurait pu publier une image piégée, que Watchtower installe automatiquement sur le Zima. | Actions épinglées par empreinte de commit, droits minimaux par tâche (écriture seulement pour la publication), jeton GitHub non conservé après le téléchargement du code. |
| 6 | Faible | Route publique des logos : un appareil du réseau pouvait faire créer des fichiers sans fin dans le cache (remplissage du disque). | Symbole contrôlé (24 caractères maximum, caractères attendus) et cache plafonné à 3000 fichiers. |
| 7 | Faible | Caches en mémoire sans limite (historique des graphiques) : la mémoire grossissait avec le temps. | Entrées périmées oubliées, taille plafonnée. |
| 8 | Faible | Aucun en-tête de sécurité : le site pouvait être affiché dans une page piège (clic détourné), et rien ne limitait un éventuel script injecté. | `X-Frame-Options: DENY`, politique de sécurité stricte (aucun script en ligne ni externe), `nosniff`, `no-referrer`. Le script de thème et la gestion des logos ont été adaptés. |
| 9 | Faible | Le serveur acceptait le code dans l'adresse (`?code=`), qui peut se retrouver dans des historiques ou des journaux. | Code accepté uniquement dans l'en-tête `X-Vigie-Code`. |
| 10 | Faible | Le code d'accès s'affichait en clair dans les journaux Docker. | Affiché seulement quand il est généré automatiquement. |
| 11 | Faible | Le serveur tournait en administrateur (root) dans le conteneur. | Utilisateur dédié sans privilèges (`setpriv --no-new-privs`). Le dossier de données est remis à son nom au démarrage. |
| 12 | Faible | Android : données incluses dans les sauvegardes (code d'accès compris), écran de connexion ouvrable par n'importe quelle appli, comparaison d'adresse par simple préfixe, accès aux fichiers depuis la WebView. | Sauvegarde désactivée, écran de connexion privé (le raccourci passe par l'appli), comparaison exacte schéma + hôte + port, accès fichiers et contenus coupés. |
| 13 | Faible | NidPieBar ouvrait le site via `cmd.exe`, qui interprète certains caractères spéciaux d'une adresse. | Ouverture via `rundll32` (aucun interpréteur de commandes) et adresse vérifiée (http/https, sans caractères spéciaux). |
| 14 | Faible | Messages Telegram : un nom comme « Procter & Gamble » cassait le format HTML, et l'alerte n'était jamais envoyée. | Texte échappé avant l'envoi. |
| 15 | Info | La détection de la conversation Telegram pouvait retenir un groupe. | Seules les conversations privées sont retenues. |

### Deuxième passe (tests offensifs sur un serveur local)

| # | Gravité | Problème | Correction |
|---|---|---|---|
| 16 | Moyenne | Le blocage anti force brute pouvait être retourné contre vous : n'importe quelle page web ouverte sur un de vos appareils pouvait envoyer 10 requêtes sans code vers le serveur et vous bloquer l'accès. | Une requête sans code est refusée sans être comptée. Un navigateur ne peut pas envoyer l'en-tête du code depuis un autre site. |
| 17 | Moyenne | « DNS rebinding » : un site piégé pouvait se faire passer pour le serveur aux yeux du navigateur et tenter des codes. | L'API n'accepte que les noms d'hôte locaux : adresse IP, nom sans point, `.local`, `.lan`, `.ts.net`… Tout autre nom doit être listé dans la variable `VIGIE_HOSTS`. |
| 18 | Faible | Avec un code court, 10 essais toutes les 15 minutes finissaient par aboutir (un code à 4 chiffres tombait en une dizaine de jours). | Chaque blocage dure deux fois plus longtemps que le précédent (15 min, 30 min… jusqu'à 24 h), et chaque essai raté est ralenti. |
| 19 | Faible | Un jeton Telegram contenant un caractère accentué faisait planter l'écran des réglages à chaque ouverture. | Découpe corrigée, et le format du jeton et de l'identifiant de conversation est vérifié. |
| 20 | Faible | En cas d'erreur réseau, le message d'erreur pouvait contenir l'adresse Telegram complète, jeton compris (réponse et journaux). | Adresse retirée des messages d'erreur. |
| 21 | Faible | Le fichier de données (qui contient le jeton Telegram) était lisible par tous les comptes du Zima. | Droits réduits au seul propriétaire (600). |
| 22 | Faible | Un logo renvoyé au format SVG ou HTML aurait été servi tel quel depuis le site. | Seules les images PNG, JPEG et WebP de moins de 500 ko sont acceptées. |
| 23 | Info | Divers : adresse avec code mise en cache par le site installé, liens externes non filtrés dans l'appli Android, construction sans verrouillage strict des versions de bibliothèques. | Corrigés (`--locked`, schémas http/https seulement, pas de cache des adresses à paramètres, `no-new-privileges` sur le conteneur). |

Tests passés sans faille : traversée de dossiers (`../`), JSON invalide ou de mauvais type, nombres infinis, corps de 3 Mo (refusé), préflight CORS, symboles géants. Aucun plantage du serveur.

Vérifications sans problème :
- Pas d'injection de code dans le site : tous les textes venant du serveur ou de Yahoo sont échappés.
- Pas de traversée de dossiers : les fichiers sont servis par `tower-http`.
- Pas de requête vers un hôte arbitraire : les adresses de Binance et Yahoo sont fixes et les symboles sont encodés.
- Les intentions en attente du widget Android sont immuables.
- Le déclenchement de la construction est sûr : uniquement `push` sur `main` et lancement manuel, jamais par une demande de fusion extérieure.
- `cargo audit` : **aucune vulnérabilité connue** dans les dépendances. Seulement des avertissements « non maintenue » (chrono ; et pour NidPieBar ttf-parser et zbus, utilisés uniquement sous Linux), sans faille associée.

## Troisième passage : comptes et sauvegardes (décembre 2026)

Ajout des comptes avec inscription libre et des sauvegardes. Mesures prises :

- **Mots de passe** : jamais enregistrés en clair, seulement leur empreinte **argon2id** (sel aléatoire). Au moins 8 caractères.
- **Sessions** : jeton aléatoire de 32 octets (générateur du système). Le serveur n'en garde que l'empreinte SHA-256 : un vol du fichier `accounts.json` ne permet pas de se connecter. Une session inutilisée pendant 180 jours expire ; 20 sessions au plus par compte.
- **Changement de mot de passe** : déconnecte tous les autres appareils du compte. Bouton « Déconnecter tous mes appareils » dans les réglages.
- **Force brute** : les essais de mot de passe ratés comptent dans le même blocage progressif par adresse IP que le code d'accès (15 min, puis 30 min… jusqu'à 24 h). Testé : la 10e erreur bloque, même avec le bon mot de passe ensuite.
- **Énumération des comptes** : un identifiant inconnu fait le même calcul argon2 qu'un vrai, la réponse ne révèle pas s'il existe.
- **Abus d'inscription** : au plus 5 inscriptions par heure et par adresse IP, 500 comptes au maximum, et le propriétaire peut fermer les inscriptions.
- **Déni de service** : au plus 4 calculs argon2 en même temps, pour qu'un afflux de connexions ne puisse pas épuiser la mémoire du Zima.
- **Séparation des données** : chaque compte a son propre fichier (`users/<identifiant interne>.json`, droits 600). L'identifiant interne est généré par le serveur et nettoyé (lettres et chiffres seulement) avant d'en faire un nom de fichier. Testé : un compte ne voit ni ne modifie le portefeuille d'un autre.
- **Propriétaire** : le code d'accès du serveur ouvre toujours le compte du propriétaire, dont les données restent dans l'ancien `vigie.json`, sans migration. Seul le propriétaire peut ouvrir ou fermer les inscriptions, et son compte ne peut pas être supprimé.
- **Restauration** : le fichier est entièrement vérifié avant d'être appliqué, et l'état actuel est gardé juste avant (« avant-restauration »). Le code d'accès du serveur ne vient jamais d'un fichier restauré. Les noms de sauvegardes automatiques sont filtrés (pas de `../`).
- **Sauvegardes automatiques** : une par jour et par compte, gardées 30 jours dans `backups/`, droits 600, sans le code d'accès.
- La vérification du nom d'hôte (anti « DNS rebinding ») s'applique aussi à la connexion et à l'inscription.

Tests automatiques ajoutés : `comptes` (identifiants, mots de passe, jetons) et `achats_dca`.

## Adresses suivies (Ledger) et gestion des comptes

- **Lecture seule** : seules des adresses publiques ou des clés publiques étendues (xpub/ypub/zpub) sont acceptées. Aucune clé privée ni phrase de récupération n'est jamais demandée. Une xpub révèle toutes les adresses d'un compte (donc son solde et son historique) : elle reste sur votre serveur, dans le fichier de votre compte.
- **Pas de requête vers un hôte arbitraire** : les services interrogés sont fixes (mempool.space, nœuds publics publicnode.com, nœud public Solana, Taostats). La forme de l'adresse est vérifiée avant d'être placée dans une adresse web (alphanumérique, hexadécimal ou base58 selon le réseau).
- **Clé Taostats** : gardée dans le fichier de votre compte, jamais renvoyée en entier au navigateur.
- **Explorer une adresse** : réservé aux comptes connectés, même contrôle de forme, services fixes. Rien n'est enregistré : l'adresse n'est gardée que si vous cliquez sur « Suivre » puis « Enregistrer ». Les nœuds publics interrogés voient l'adresse lue (c'est déjà le cas pour le suivi).
- **Gestion des comptes** : seul le propriétaire voit la liste des comptes (identifiant, dates, nombre d'appareils, jamais les empreintes de mot de passe) et peut supprimer un compte. Son propre compte ne peut pas être supprimé.
- Test automatique : `derivation_bip84` vérifie le calcul des adresses Bitcoin sur le vecteur officiel BIP84 ; `adresses` vérifie le contrôle de forme des adresses.

## Risques restants (choix assumés ou à votre charge)

1. **HTTP en clair sur le réseau local** : le code d'accès circule en clair sur votre Wi-Fi. Hors de chez vous, utilisez l'adresse HTTPS de Tailscale (`tailscale serve`). **N'ouvrez jamais le port 8420 sur votre box.**
2. **Watchtower** a accès à Docker, ce qui équivaut à un accès administrateur du Zima, et installe automatiquement ce qui est publié depuis GitHub. **Protégez votre compte GitHub par la double authentification.**
3. Derrière `tailscale serve` ou un proxy, tous les visiteurs partagent la même adresse IP vue par le serveur : un blocage les touche tous.
4. **Le code d'accès ouvre le compte du propriétaire.** Choisissez-le d'au moins 8 caractères, ou ne l'utilisez plus une fois votre identifiant créé.
8. **Inscription libre** : toute personne qui peut joindre le serveur peut créer un compte. Fermez les inscriptions dans les réglages si vous n'en avez pas besoin, surtout le jour où le site sera public.
9. Le fichier de sauvegarde téléchargé contient vos données (et votre jeton Telegram s'il est configuré) : gardez-le en lieu sûr.
5. **NidPieBar** garde le code (ou le jeton de session) en clair dans `%APPDATA%\VigieBar\config.json`, lisible uniquement par votre session Windows.
6. L'**ancienne clé Android** reste lisible dans l'historique Git : désinstallez toute version de NidPie.apk antérieure à cet audit.
7. Les images Docker de base (`rust`, `debian`) ne sont pas épinglées par empreinte. Elles viennent des images officielles et sont mises à jour à chaque construction.


## HTTPS obligatoire (10/12/2026)

- L'appli Android refuse toute adresse en http (trafic en clair interdit dans le manifeste) et demande l'adresse https au démarrage si l'ancienne était en http.
- NidPieBar refuse les adresses en http avant tout envoi (identifiants, jeton).
- Le site affiche un bandeau d'avertissement s'il est ouvert en http ailleurs que sur l'ordinateur lui-même.
- HTTPS fourni par Tailscale Serve (certificat valide en .ts.net, visible seulement du réseau privé), sans port ouvert sur le routeur.

## Relecture indépendante (14/12/2026)

Une autre instance de Claude, qui n'avait rien vu du développement, a relu tout le code et attaqué un serveur local en mode simulé. Aucune faille critique : authentification, séparation des comptes et requêtes sortantes jugées saines. Points corrigés :

| # | Gravité | Problème | Correction |
|---|---|---|---|
| R1 | Haute | Un compte pouvait remplir le disque et la mémoire (dessins, notes, alarmes, liste de suivi sans limite ; 60 requêtes = fichier de 121 Mo). Des milliers d'alarmes sur des symboles inconnus pouvaient faire bannir l'IP du serveur par Yahoo. | Nettoyage commun (`clean.rs`) avec plafonds par compte : 500 éléments suivis, 100 groupes, 500 alarmes, 300 notes, 300 symboles dessinés (64 Ko chacun), 60 adresses dont 5 clés xpub, fichier de compte limité à 8 Mo (refus 413). Cours introuvables mis de côté 10 minutes, 8 requêtes Yahoo simultanées au plus. |
| R2 | Moyenne | Un lien piégé `/?code=…` remplaçait la session par celle d'un autre compte, sans avertissement. | Le site ignore `?code=`. L'appli Android remet son jeton par un pont interne, seulement aux pages du serveur configuré ; le jeton n'apparaît plus dans l'adresse. |
| R3 | Moyenne | La restauration d'une sauvegarde sautait toutes les vérifications (identifiants piégés, adresses invalides, textes sans limite). | La restauration passe par les mêmes fonctions de nettoyage que chaque enregistrement ; identifiants échappés à l'affichage. |
| R4 | Moyenne (bug) | L'historique du portefeuille cessait de s'enregistrer dès qu'une position était en GBP, CHF, etc. | Taux de change pour chaque devise rencontrée (et pence de Londres) ; repli sur le cours Binance pour les paires cotées en crypto. |
| R5 | Basse (bug) | Portefeuilles virtuels : une vente antidatée créait de l'argent. | Opérations rejouées à la date choisie avant d'accepter ; une vente ne crédite que la quantité réellement détenue. |
| R6 | Basse | Route publique des logos : les marqueurs « introuvable » remplissaient le plafond du cache. | Seuls les vrais logos comptent, marqueurs purgés, 200 téléchargements par minute au plus, contrôle de l'hôte. |
| R7 | Basse | NidPieBar pouvait suivre une redirection vers http. | `https_only` et aucune redirection suivie ; exemples d'adresse en https. |
| R8 | Basse | Un symbole venu de Yahoo était affiché sans échappement dans un message. | Échappé. |

## Exception assumée : NidPieBar en http à la maison (22/12/2026)

À la demande de Cédric, qui ne veut pas installer Tailscale sur son PC, NidPieBar accepte de nouveau une adresse **http**, mais seulement vers une **adresse IP du réseau local** (10.x, 172.16 à 31.x, 192.168.x), jamais vers un nom ni vers internet (contrôle `local_http`, couvert par un test). Aucune redirection n'est suivie, si bien qu'une adresse https ne peut pas être détournée vers http.

Risque accepté : le code d'accès (ou le jeton de session) circule en clair sur le réseau de la maison, Wi-Fi compris. NidPieBar l'affiche dans l'onglet Connexion et en pied de fenêtre. Pour supprimer ce risque : Tailscale sur le PC, ou une adresse https locale (nidpie.albatapp.org via Caddy et OVH). Le site et l'appli Android restent en https obligatoire.
