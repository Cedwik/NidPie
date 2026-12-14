// Guide d'utilisation de NidPie (français et anglais). Contenu statique écrit par nous : affiché tel quel.
window.NIDPIE_GUIDE = {
  fr: [
    { id: 'start', icon: '🚀', title: 'Premiers pas', body: `
      <p>NidPie suit vos cryptos, actions et indices au même endroit : graphiques, alarmes, portefeuille et achats. Tout est enregistré sur votre serveur (le Zima), et vous le retrouvez sur ordinateur, téléphone et Windows.</p>
      <h4>Se connecter</h4>
      <ul>
        <li><b>Se connecter</b> : votre identifiant et votre mot de passe.</li>
        <li><b>Créer un compte</b> : choisissez un identifiant (3 à 32 caractères) et un mot de passe (8 caractères ou plus). Chaque compte a ses propres données, que les autres ne voient pas.</li>
        <li><b>Code d'accès</b> : le code du serveur ouvre le compte du propriétaire. Une fois connecté, créez votre identifiant dans <i>Réglages → Compte</i> pour ne plus en avoir besoin.</li>
      </ul>
      <h4>Se déplacer</h4>
      <ul>
        <li>Le logo <b>NidPie</b> en haut à gauche ramène toujours à la <b>vue d'ensemble</b>.</li>
        <li>Sur téléphone, la barre du bas donne accès à : Graphique, Liste, Alarmes, Portefeuille, Agenda, Réglages.</li>
        <li>Le bouton <b>retour</b> du navigateur ou du téléphone revient à la page précédente.</li>
        <li>Recharger la page vous laisse là où vous étiez.</li>
      </ul>` },
    { id: 'home', icon: '🏠', title: "Vue d'ensemble", body: `
      <ul>
        <li><b>Favoris</b> : vos symboles favoris avec leur prix, leur variation du jour et une mini-courbe sur 30 jours. Touchez une bulle pour ouvrir son graphique.</li>
        <li><b>Aujourd'hui</b> : Marché, Sentiment, portefeuille, portefeuilles virtuels, alarmes actives, agenda, mes plateformes. « Détails › » ouvre une page complète.</li>
        <li><b>Marché</b> : onglets Hausses et Baisses ; pour chacun, choisissez la source : vos <b>Suivis</b>, tout le marché <b>Crypto</b>, les <b>Actions</b> américaines, ou <b>Tout</b>. Le ＋ ajoute un actif à votre liste.</li>
        <li><b>Actualité</b> : un résumé des nouvelles du jour venant de sources fiables (banques centrales, presse économique). Un sujet repris par plusieurs sources passe devant.</li>
      </ul>
      <h4>Ranger les bulles</h4>
      <ul>
        <li><b>Ordinateur</b> : cliquez sur une bulle sans relâcher, puis glissez-la.</li>
        <li><b>Téléphone</b> : gardez le doigt appuyé un instant (petite vibration), puis glissez.</li>
        <li>Échap annule. L'ordre est retenu sur chaque appareil.</li>
      </ul>` },
    { id: 'chart', icon: '📈', title: 'Graphique', body: `
      <ul>
        <li><b>Changer de symbole</b> : touchez le nom en haut (ou tapez <kbd>/</kbd> ou <kbd>Ctrl</kbd>+<kbd>K</kbd>) et cherchez : « bitcoin », « NVDA », « apple », « S&amp;P 500 »…</li>
        <li><b>Unités de temps</b> : de 1 minute (1m) à 3 mois (3M). Faites défiler le graphique vers la gauche : l'historique plus ancien se charge tout seul.</li>
        <li><b>⇄ Comparer</b> : superpose un deuxième symbole en pourcentage, pour voir lequel évolue le mieux sur la même période.</li>
        <li><b>ƒx Indicateurs</b> : sur le graphique : moyennes mobiles (SMA ou EMA, trois au choix), bandes de Bollinger, volume, VWAP, canaux de Keltner et de Donchian, Ichimoku, SAR parabolique, Supertrend ; dans un panneau séparé : RSI, MACD, Stochastique, ADX, ATR, CCI, Williams %R, MFI, OBV. Chaque réglage (période, couleur) se modifie, et « Réinitialiser » revient aux valeurs de départ.</li>
        <li><b>⊞ Disposition</b> (ordinateur) : un, deux, trois ou quatre graphiques à la fois.</li>
        <li><b>📝 Notes</b> : vos notes sur le symbole affiché, enregistrées automatiquement. Les liens écrits dedans sont listés en dessous, cliquables.</li>
      </ul>
      <h4>Outils de dessin (barre à gauche)</h4>
      <ul>
        <li>Ligne de tendance, demi-droite, ligne horizontale (support ou résistance), rectangle (zone), retracement de Fibonacci.</li>
        <li><b>Alarme</b> : cliquez un prix directement sur le graphique pour y poser une alarme.</li>
        <li>Pour supprimer un dessin : sélectionnez-le, puis <kbd>Suppr</kbd>. <kbd>Échap</kbd> revient à la flèche de sélection.</li>
        <li>Les dessins sont gardés pour chaque symbole.</li>
      </ul>` },
    { id: 'watch', icon: '☰', title: 'Liste de suivi', body: `
      <ul>
        <li><b>＋ Symbole</b> : ajoute une crypto, une action, un indice ou une devise.</li>
        <li><b>＋ Groupe</b> : crée des groupes (ex. « Cryptos », « Actions US »). Un clic sur le titre d'un groupe le replie.</li>
        <li><b>Glisser-déposer</b> : changez l'ordre des symboles ou déplacez-les d'un groupe à l'autre.</li>
        <li><b>Clic droit</b> (ou bouton ⋯ sur téléphone) sur un symbole : favori ★, drapeau de couleur, créer une alarme, retirer de la liste.</li>
        <li><b>Ranger</b> : à la souris, glissez la poignée ⋮ ; sur téléphone, <b>appui long</b> sur une ligne puis glissez-la.</li>
        <li><b>Sur téléphone</b>, glissez le doigt vers la gauche ou la droite pour passer d'un onglet à l'autre (Liste, Alarmes, Portefeuille, Agenda).</li>
        <li>Les <b>favoris</b> apparaissent en haut du graphique, sur la vue d'ensemble et dans le widget Android.</li>
        <li>Le bouton de tri trie par variation du jour ; touchez-le de nouveau pour revenir à votre ordre.</li>
      </ul>` },
    { id: 'alarms', icon: '🔔', title: 'Alarmes', body: `
      <ul>
        <li><b>Alarme de prix</b> : prévient quand le cours passe au-dessus ou en dessous d'un prix.</li>
        <li><b>Alarme de variation</b> : prévient quand le cours bouge de plus de X % dans la journée, à la hausse, à la baisse ou dans les deux sens.</li>
        <li>Ajoutez une note pour vous rappeler pourquoi vous l'avez posée.</li>
        <li>Le serveur vérifie toutes les 20 secondes, même quand NidPie est fermé. Une alarme déclenchée passe dans « Déclenchées » ; « Réactiver » la remet en service.</li>
        <li>Pour la recevoir sur le téléphone : <i>Réglages → Alertes</i> (Telegram, voir plus bas).</li>
        <li>Les alarmes s'affichent aussi en lignes pointillées sur le graphique.</li>
      </ul>` },
    { id: 'port', icon: '💼', title: 'Portefeuille', body: `
      <ul>
        <li><b>＋ Position</b> : le symbole (vous pouvez chercher n'importe quelle crypto ou action, même absente de votre liste), la quantité, le prix moyen d'achat (facultatif, pour calculer le gain), la plateforme et une note. Les liens de la note sont cliquables.</li>
        <li><b>Valeur totale, gain du jour, gain depuis l'achat</b>, répartition et courbe d'historique (« Réel » : relevés horaires du serveur ; « Simulation » : vos quantités actuelles appliquées aux cours passés).</li>
      </ul>
      <h4>Le tableau (page Portefeuille sur ordinateur)</h4>
      <ul>
        <li><b>⚙ Colonnes</b> : cochez les colonnes à afficher et rangez-les (Plateforme, Quantité, Prix unitaire, Prix d'achat, Investi, Valeur, Aujourd'hui, Var. %, Gain, Gain %, Part). Sur ordinateur, glissez aussi les titres.</li>
        <li><b>Trier</b> : cliquez un titre (1 fois : plus grand en haut, 2 fois : inverse, 3 fois : votre ordre). Sans tri, glissez les lignes pour les ranger.</li>
        <li><b>Par plateforme</b> : touchez une plateforme pour n'afficher que ses positions.</li>
        <li>La <b>ligne Total</b> résume valeur, jour et gain.</li>
        <li>✎ modifie, ✕ supprime (avec « ↶ Annuler » juste après).</li>
      </ul>
      <h4>Sur téléphone (onglet Portef.)</h4>
      <ul><li>Mêmes informations en liste, avec <b>Trier</b> (valeur, jour, gain, nom, plateforme) et <b>Plateforme</b> pour filtrer.</li></ul>` },
    { id: 'dca', icon: '🧾', title: 'Achats et ventes (DCA)', body: `
      <ul>
        <li><b>＋ Achat (DCA)</b> : choisissez la crypto, puis la date, la plateforme et deux des trois valeurs (quantité, prix unitaire, montant total) : la troisième se calcule. Ajoutez les frais si vous en avez payé.</li>
        <li>Si vous détenez déjà ce symbole <b>sur la même plateforme</b>, l'achat rejoint cette position au lieu d'en créer une nouvelle.</li>
        <li>Dans la fenêtre d'une position, <b>Historique des achats</b> liste chaque opération ; « ＋ Achat ou vente » en ajoute une, ✕ en retire une.</li>
        <li>Dès qu'il y a un historique, NidPie calcule seul la <b>quantité</b> et le <b>prix moyen</b> (frais compris). Une vente baisse la quantité sans changer le prix moyen.</li>
        <li>Au premier achat ajouté sur une position existante, ce que vous déteniez déjà apparaît en tête comme « Avant le suivi ».</li>
      </ul>` },
    { id: 'wallets', icon: '🔗', title: 'Ledger et adresses suivies', body: `
      <p>Reliez une adresse publique à une position : la quantité se met à jour toute seule depuis la blockchain. Lecture seule : on ne vous demande jamais de clé privée ni de phrase de récupération.</p>
      <ul>
        <li><b>Le plus simple : ⌕ Explorer une adresse</b> (page Portefeuille). Collez l'adresse : NidPie lit tout ce qu'elle contient (monnaie du réseau, jetons, staking), avec la valeur. Cochez ce que vous voulez suivre (tout est coché d'office, « Tout cocher » pour inverser) choisissez la <b>plateforme</b> (Ledger par défaut, NidPie retient votre choix) puis <b>Suivre la sélection</b> : chaque crypto rejoint sa position ou en crée une. Un clic sur Annuler défait tout.</li>
        <li>Ou, ligne par ligne : fenêtre d'une position → <b>＋ Relier une adresse</b> → réseau, jeton, adresse → « Vérifier et relier ».</li>
        <li><b>Bitcoin</b> : collez de préférence la clé publique du compte (xpub ou zpub), qui couvre toutes ses adresses. Dans Ledger Live : le compte → ⋯ → Modifier le compte → Avancé.</li>
        <li><b>Ethereum</b>, <b>BNB Chain</b>, <b>Solana</b> : l'adresse de réception (Ledger Live → Recevoir). Une adresse 0x est lue d'un coup sur Ethereum, BNB Chain, Polygon, Arbitrum, Base, Optimism et Avalanche. Autres réseaux reconnus tout seuls : Litecoin, Dogecoin, XRP, Tron (avec USDT), Cosmos (avec staking), Cardano (récompenses comprises), Stellar, TON, Sui (avec staking), Aptos, NEAR (avec staking), Polkadot (staking direct compris) et Bittensor. Jetons reconnus : stablecoins, ETH stakés « liquides » (stETH, wstETH, cbETH, rETH, et l'ETH staké avec Kiln depuis Ledger Live, compté directement en ETH), WBTC, LINK, UNI, JitoSOL, mSOL… Sur Solana, les SOL stakés depuis l'adresse sont comptés à part.</li>
        <li><b>Cryptos laissées sur une plateforme</b> (Coinbase, Binance, Revolut…), stakées ou non : elles appartiennent au compte de la plateforme, pas à une adresse à vous. Aucune adresse ne les montre : suivez-les avec l'historique des achats de la position.</li>
        <li><b>TAO</b> : l'adresse 5…, plus une clé gratuite Taostats (taostats.io/pro) à coller la première fois. Libre et staké sont comptés.</li>
        <li>Relevé toutes les 15 minutes. Chaque entrée ou sortie s'ajoute à l'historique d'achats (au prix du marché du moment, modifiable) et vous prévient sur Telegram.</li>
        <li>🔗 marque les positions suivies ; <b>↻ Adresses</b> relance la lecture tout de suite.</li>
      </ul>` },
    { id: 'virt', icon: '🧪', title: 'Portefeuilles virtuels', body: `
      <p>Pour s'entraîner ou tester une idée, sans toucher à votre vrai portefeuille. Accueil → bulle <b>Portefeuilles virtuels</b>.</p>
      <ul>
        <li><b>Argent fictif</b> : partez d'une somme (10 000 € par défaut). <b>Acheter</b> et <b>Vendre</b> se font au cours réel du moment ; on ne peut pas dépenser plus que ce qui reste.</li>
        <li><b>Si j'avais acheté…</b> : choisissez une date passée, NidPie retrouve le cours de clôture de ce jour-là et suit l'évolution depuis.</li>
        <li><b>Idées, sans limite</b> : un portefeuille sans somme de départ, pour noter des idées sans compter l'argent ; le gain est rapporté à ce que vous auriez « investi ».</li>
        <li><b>Une autre personne</b> : collez une adresse publique (exemples proposés : Satoshi Nakamoto, Vitalik Buterin, Ethereum Foundation) et NidPie affiche ce qu'elle contient, sa valeur et la variation du jour. Lecture seule, mise à jour toutes les 10 minutes ; jusqu'à 10 adresses par portefeuille. Une personne peut avoir d'autres adresses : on ne voit que celles ajoutées.</li>
        <li>Plusieurs portefeuilles possibles (onglets), à renommer, remettre à zéro ou supprimer ; chaque opération de l'historique se supprime avec ✕, et « Annuler » rattrape une erreur.</li>
      </ul>` },
    { id: 'plats', icon: '🗂', title: 'Mes plateformes', body: `
      <ul>
        <li>Une fiche par plateforme (Ledger, Coinbase…) : valeur détenue et cryptos concernées.</li>
        <li><b>Ma marche à suivre</b> : notez comment retirer, où sont les fonds, le staking, le délai de déblocage… Enregistré automatiquement ; les liens sont cliquables. Jamais de phrase de récupération ni de mot de passe ici.</li>
        <li><b>Rappel</b> : chaque semaine, mois, 3 ou 6 mois. Une pastille « à vérifier » apparaît sur la vue d'ensemble jusqu'à « ✓ Vérifié aujourd'hui ».</li>
        <li>En bas, le <b>guide des bons réflexes</b> : staking, envois, phrase de récupération, garder une trace, vérifications régulières.</li>
      </ul>` },
    { id: 'agenda', icon: '📅', title: 'Agenda et actualité', body: `
      <ul>
        <li><b>Agenda</b> : résultats trimestriels et dividendes à venir des actions de votre liste et de votre portefeuille.</li>
        <li><b>Actualité</b> : les nouvelles jour par jour, regroupées par sujet. Choisissez toutes les langues ou seulement la vôtre.</li>
      </ul>` },
    { id: 'display', icon: '🎨', title: 'Affichage et confidentialité', body: `
      <ul>
        <li><b>Thème</b> : sombre, clair ou personnalisé (vos couleurs), par appareil.</li>
        <li><b>Langue</b> : français ou anglais.</li>
        <li><b>Devise d'affichage</b> : tous les montants du portefeuille dans une seule devise (euro, dollar, livre, franc suisse…), au cours du jour.</li>
        <li><b>Mode discret</b> : le bouton en forme d'œil en haut floute montants et quantités, pour montrer l'écran sans dévoiler ce que vous possédez.</li>
        <li><b>Annuler</b> : après une suppression ou une modification, « ↶ Annuler » apparaît quelques secondes (ou <kbd>Ctrl</kbd>+<kbd>Z</kbd> sur ordinateur).</li>
      </ul>` },
    { id: 'apps', icon: '📱', title: 'Applis : Android, Windows, iPhone', body: `
      <ul>
        <li><b>Android</b> (<i>Réglages → Applis</i> → NidPie.apk) : l'appli et son <b>widget</b> de favoris pour l'écran d'accueil. À la première ouverture : adresse du serveur, puis identifiant et mot de passe. Elle choisit seule l'adresse de la maison ou celle de l'extérieur.</li>
        <li><b>Windows</b> (NidPieBar.exe) : un bandeau de prix toujours visible et une icône près de l'horloge (triangle vert ou rouge selon le marché). Clic droit sur l'icône : alarmes, réglages, afficher ou masquer le bandeau, lancer au démarrage.</li>
        <li><b>iPhone</b> : ouvrez le site dans Safari → Partager → « Sur l'écran d'accueil ».</li>
        <li>Sur ordinateur, le site peut aussi s'installer comme une appli (icône d'installation dans la barre d'adresse).</li>
      </ul>` },
    { id: 'telegram', icon: '✈️', title: 'Alertes Telegram', body: `
      <ol>
        <li>Dans Telegram, ouvrez <b>@BotFather</b>, envoyez <code>/newbot</code> et suivez les étapes : il vous donne un <b>jeton</b>.</li>
        <li><i>Réglages → Alertes</i> : collez le jeton et enregistrez.</li>
        <li>Envoyez <code>/start</code> à votre nouveau bot, puis « Détecter ma conversation » et « Envoyer un test ».</li>
      </ol>
      <p>Vous recevrez alors les alarmes de prix et les mouvements de vos adresses suivies. Chaque compte a son propre bot.</p>` },
    { id: 'account', icon: '👤', title: 'Compte, sécurité et sauvegardes', body: `
      <ul>
        <li><b>Réglages → Compte</b> : photo de profil, mot de passe (le changer déconnecte vos autres appareils), « Se déconnecter de cet appareil ».</li>
        <li><b>Zone sensible</b> : « Tout déconnecter » (tous vos appareils), et pour les comptes autres que celui du propriétaire, « Supprimer mon compte ».</li>
        <li><b>Réglages → Données → Sauvegarde</b> : téléchargez un fichier avec toutes vos données, ou restaurez-en un. Le serveur garde aussi une copie automatique par jour pendant 30 jours, restaurable en un clic. L'état actuel est toujours mis de côté avant une restauration.</li>
        <li>Le fichier téléchargé n'est pas chiffré : rangez-le en lieu sûr.</li>
        <li>Après 10 essais de mot de passe ratés, l'accès est bloqué de plus en plus longtemps.</li>
      </ul>
      <h4>Pour le propriétaire du serveur</h4>
      <ul>
        <li><b>Inscriptions ouvertes</b> : autorise ou non la création de comptes.</li>
        <li><b>Gérer les comptes</b> : liste des comptes (création, dernière activité, appareils) et suppression.</li>
      </ul>` },
    { id: 'help', icon: '🛟', title: 'Dépannage', body: `
      <ul>
        <li><b>Une mise à jour ne s'affiche pas</b> (ancien logo, bouton sans effet) : <i>Réglages → Données → Recharger complètement</i>.</li>
        <li><b>Version</b> : <i>Réglages → Données</i> indique la version installée et la dernière publiée. Le serveur se met à jour seul en 10 à 20 minutes.</li>
        <li><b>Une adresse suivie affiche « erreur de lecture »</b> : vérifiez le réseau choisi et l'adresse ; le service public est peut-être momentanément indisponible, un nouvel essai a lieu tous les quarts d'heure.</li>
        <li><b>« Trop d'essais »</b> : patientez, le blocage se lève tout seul.</li>
        <li><b>Mot de passe oublié</b> : le propriétaire peut toujours entrer avec le code d'accès du serveur.</li>
      </ul>
      <p class="dim">Cours à titre indicatif (Binance, Yahoo Finance). NidPie ne donne aucun conseil en investissement.</p>` },
  ],
  en: [
    { id: 'start', icon: '🚀', title: 'Getting started', body: `
      <p>NidPie tracks your crypto, stocks and indices in one place: charts, alerts, portfolio and purchases. Everything is stored on your server (the Zima), and you find it again on computer, phone and Windows.</p>
      <h4>Signing in</h4>
      <ul>
        <li><b>Sign in</b>: your username and password.</li>
        <li><b>Create an account</b>: choose a username (3 to 32 characters) and a password (8 characters or more). Each account has its own data, hidden from the others.</li>
        <li><b>Access code</b>: the server code opens the owner's account. Once signed in, create your username in <i>Settings → Account</i> so you no longer need it.</li>
      </ul>
      <h4>Getting around</h4>
      <ul>
        <li>The <b>NidPie</b> logo at the top left always takes you back to the <b>overview</b>.</li>
        <li>On a phone, the bottom bar gives access to: Chart, List, Alerts, Portfolio, Calendar, Settings.</li>
        <li>The browser or phone <b>back</b> button returns to the previous page.</li>
        <li>Reloading the page keeps you where you were.</li>
      </ul>` },
    { id: 'home', icon: '🏠', title: 'Overview', body: `
      <ul>
        <li><b>Favorites</b>: your favorite symbols with price, daily change and a 30-day mini chart. Tap a card to open its chart.</li>
        <li><b>Today</b>: Market, Sentiment, portfolio, virtual portfolios, active alerts, calendar, my platforms. "Details ›" opens a full page.</li>
        <li><b>Market</b>: Gainers and Losers tabs; for each, pick the source: your <b>Watched</b> assets, the whole <b>Crypto</b> market, US <b>Stocks</b>, or <b>All</b>. ＋ adds an asset to your list.</li>
        <li><b>News</b>: a summary of the day's news from reliable sources (central banks, business press). A story covered by several sources comes first.</li>
      </ul>
      <h4>Arranging the cards</h4>
      <ul>
        <li><b>Computer</b>: click and hold a card, then drag it.</li>
        <li><b>Phone</b>: hold your finger on it for a moment (small vibration), then drag.</li>
        <li>Escape cancels. The order is remembered on each device.</li>
      </ul>` },
    { id: 'chart', icon: '📈', title: 'Chart', body: `
      <ul>
        <li><b>Change symbol</b>: tap the name at the top (or press <kbd>/</kbd> or <kbd>Ctrl</kbd>+<kbd>K</kbd>) and search: "bitcoin", "NVDA", "apple", "S&amp;P 500"…</li>
        <li><b>Timeframes</b>: from 1 minute (1m) to 3 months (3M). Scroll the chart to the left: older history loads by itself.</li>
        <li><b>⇄ Compare</b>: overlays a second symbol in percent, to see which one does better over the same period.</li>
        <li><b>ƒx Indicators</b>: on the chart: moving averages (SMA or EMA, three of them), Bollinger bands, volume, VWAP, Keltner and Donchian channels, Ichimoku, parabolic SAR, Supertrend; in a separate pane: RSI, MACD, Stochastic, ADX, ATR, CCI, Williams %R, MFI, OBV. Every setting (period, color) can be changed; "Reset" restores the defaults.</li>
        <li><b>⊞ Layout</b> (computer): one, two, three or four charts at once.</li>
        <li><b>📝 Notes</b>: your notes on the displayed symbol, saved automatically. Links written in them are listed below, clickable.</li>
      </ul>
      <h4>Drawing tools (left bar)</h4>
      <ul>
        <li>Trend line, ray, horizontal line (support or resistance), rectangle (zone), Fibonacci retracement.</li>
        <li><b>Alert</b>: click a price right on the chart to set an alert there.</li>
        <li>To delete a drawing: select it, then <kbd>Delete</kbd>. <kbd>Escape</kbd> returns to the selection arrow.</li>
        <li>Drawings are kept for each symbol.</li>
      </ul>` },
    { id: 'watch', icon: '☰', title: 'Watchlist', body: `
      <ul>
        <li><b>＋ Symbol</b>: adds a crypto, stock, index or currency.</li>
        <li><b>＋ Group</b>: creates groups (e.g. "Crypto", "US stocks"). Clicking a group title folds it.</li>
        <li><b>Drag and drop</b>: change the order of symbols or move them between groups.</li>
        <li><b>Right-click</b> (or the ⋯ button on a phone) on a symbol: favorite ★, color flag, create an alert, remove from the list.</li>
        <li><b>Reorder</b>: with a mouse, drag the ⋮ handle; on a phone, <b>long press</b> a line then drag it.</li>
        <li><b>On a phone</b>, swipe left or right to move between tabs (List, Alerts, Portfolio, Agenda).</li>
        <li><b>Favorites</b> appear at the top of the chart, on the overview and in the Android widget.</li>
        <li>The sort button sorts by daily change; tap it again to return to your order.</li>
      </ul>` },
    { id: 'alarms', icon: '🔔', title: 'Alerts', body: `
      <ul>
        <li><b>Price alert</b>: tells you when the price goes above or below a level.</li>
        <li><b>Change alert</b>: tells you when the price moves more than X % in the day, up, down or both.</li>
        <li>Add a note to remember why you set it.</li>
        <li>The server checks every 20 seconds, even when NidPie is closed. A triggered alert moves to "Triggered"; "Reactivate" turns it back on.</li>
        <li>To receive it on your phone: <i>Settings → Alerts</i> (Telegram, see below).</li>
        <li>Alerts also show as dotted lines on the chart.</li>
      </ul>` },
    { id: 'port', icon: '💼', title: 'Portfolio', body: `
      <ul>
        <li><b>＋ Position</b>: the symbol (search any crypto or stock, even one not in your list), the quantity, the average buy price (optional, to compute the gain), the platform and a note. Links in the note are clickable.</li>
        <li><b>Total value, daily gain, gain since purchase</b>, breakdown and history chart ("Actual": hourly records from the server; "Simulation": your current quantities applied to past prices).</li>
      </ul>
      <h4>The table (Portfolio page on a computer)</h4>
      <ul>
        <li><b>⚙ Columns</b>: tick the columns to show and order them (Platform, Quantity, Unit price, Buy price, Invested, Value, Today, Chg. %, Gain, Gain %, Weight). On a computer you can also drag the headers.</li>
        <li><b>Sort</b>: click a header (once: largest first, twice: reversed, three times: your order). Without sorting, drag rows to reorder them.</li>
        <li><b>By platform</b>: tap a platform to show only its positions.</li>
        <li>The <b>Total row</b> sums up value, day and gain.</li>
        <li>✎ edits, ✕ deletes (with "↶ Undo" right after).</li>
      </ul>
      <h4>On a phone (Portfolio tab)</h4>
      <ul><li>The same information as a list, with <b>Sort</b> (value, day, gain, name, platform) and <b>Platform</b> to filter.</li></ul>` },
    { id: 'dca', icon: '🧾', title: 'Buys and sells (DCA)', body: `
      <ul>
        <li><b>＋ Buy (DCA)</b>: choose the crypto, then the date, the platform and two of the three values (quantity, unit price, total amount): the third is calculated. Add fees if you paid any.</li>
        <li>If you already hold this symbol <b>on the same platform</b>, the purchase joins that position instead of creating a new one.</li>
        <li>In a position's window, <b>Purchase history</b> lists every operation; "＋ Buy or sell" adds one, ✕ removes one.</li>
        <li>As soon as there is a history, NidPie works out the <b>quantity</b> and the <b>average price</b> (fees included). A sale lowers the quantity without changing the average price.</li>
        <li>When you add the first purchase to an existing position, what you already held shows first as "Before tracking".</li>
      </ul>` },
    { id: 'wallets', icon: '🔗', title: 'Ledger and tracked addresses', body: `
      <p>Link a public address to a position: the quantity updates itself from the blockchain. Read-only: you are never asked for a private key or a recovery phrase.</p>
      <ul>
        <li><b>Easiest: ⌕ Explore an address</b> (Portfolio page). Paste the address: NidPie reads everything on it (the network's coin, tokens, staking), with its value. Tick what you want to track (everything is ticked by default, "Select all" to flip) pick the <b>platform</b> (Ledger by default, NidPie remembers your choice) then <b>Track selection</b>: each crypto joins its position or creates one. Undo reverts it all.</li>
        <li>Or line by line: a position's window → <b>＋ Link an address</b> → network, token, address → "Check and link".</li>
        <li><b>Bitcoin</b>: preferably paste the account's public key (xpub or zpub), which covers all its addresses. In Ledger Live: the account → ⋯ → Edit account → Advanced.</li>
        <li><b>Ethereum</b>, <b>BNB Chain</b>, <b>Solana</b>: the receive address (Ledger Live → Receive). A 0x address is read at once on Ethereum, BNB Chain, Polygon, Arbitrum, Base, Optimism and Avalanche. Other networks recognised automatically: Litecoin, Dogecoin, XRP, Tron (with USDT), Cosmos (with staking), Cardano (rewards included), Stellar, TON, Sui (with staking), Aptos, NEAR (with staking), Polkadot (direct staking included) and Bittensor. Recognised tokens: stablecoins, liquid staked ETH (stETH, wstETH, cbETH, rETH, and ETH staked with Kiln from Ledger Live, counted directly in ETH), WBTC, LINK, UNI, JitoSOL, mSOL… On Solana, SOL staked from the address is counted separately.</li>
        <li><b>Crypto left on a platform</b> (Coinbase, Binance, Revolut…), staked or not: it belongs to the platform's account, not to an address of yours. No address shows it: track it with the position's purchase history.</li>
        <li><b>TAO</b>: the 5… address, plus a free Taostats key (taostats.io/pro) to paste the first time. Free and staked are counted.</li>
        <li>Read every 15 minutes. Every incoming or outgoing movement is added to the purchase history (at the market price of the moment, editable) and notified on Telegram.</li>
        <li>🔗 marks tracked positions; <b>↻ Addresses</b> reads them again right away.</li>
      </ul>` },
    { id: 'virt', icon: '🧪', title: 'Virtual portfolios', body: `
      <p>To practise or test an idea without touching your real portfolio. Home → <b>Virtual portfolios</b> bubble.</p>
      <ul>
        <li><b>Fake money</b>: start with an amount (€10,000 by default). <b>Buy</b> and <b>Sell</b> use the live price; you can't spend more than what's left.</li>
        <li><b>What if I had bought…</b>: pick a past date, NidPie finds that day's closing price and tracks it since.</li>
        <li><b>Ideas, no limit</b>: a portfolio with no starting amount, to note ideas without counting money; the gain is measured against what you would have "invested".</li>
        <li><b>Someone else</b>: paste a public address (suggested examples: Satoshi Nakamoto, Vitalik Buterin, Ethereum Foundation) and NidPie shows what it holds, its value and today's change. Read-only, refreshed every 10 minutes; up to 10 addresses per portfolio. A person may own other addresses: you only see the ones added.</li>
        <li>Several portfolios (tabs), to rename, reset or delete; each trade in the history can be removed with ✕, and "Undo" fixes a mistake.</li>
      </ul>` },
    { id: 'plats', icon: '🗂', title: 'My platforms', body: `
      <ul>
        <li>One card per platform (Ledger, Coinbase…): value held and crypto involved.</li>
        <li><b>My procedure</b>: write down how to withdraw, where the funds are, staking, unbonding time… Saved automatically; links are clickable. Never a recovery phrase or password here.</li>
        <li><b>Reminder</b>: every week, month, 3 or 6 months. A "to check" badge shows on the overview until "✓ Checked today".</li>
        <li>At the bottom, the <b>good habits guide</b>: staking, transfers, recovery phrase, keeping records, regular checks.</li>
      </ul>` },
    { id: 'agenda', icon: '📅', title: 'Calendar and news', body: `
      <ul>
        <li><b>Calendar</b>: upcoming quarterly results and dividends of the stocks in your list and portfolio.</li>
        <li><b>News</b>: news day by day, grouped by story. Choose all languages or only yours.</li>
      </ul>` },
    { id: 'display', icon: '🎨', title: 'Display and privacy', body: `
      <ul>
        <li><b>Theme</b>: dark, light or custom (your colors), per device.</li>
        <li><b>Language</b>: French or English.</li>
        <li><b>Display currency</b>: all portfolio amounts in a single currency (euro, dollar, pound, Swiss franc…), at today's rate.</li>
        <li><b>Privacy mode</b>: the eye button at the top blurs amounts and quantities, to show your screen without revealing what you own.</li>
        <li><b>Undo</b>: after a deletion or a change, "↶ Undo" shows for a few seconds (or <kbd>Ctrl</kbd>+<kbd>Z</kbd> on a computer).</li>
      </ul>` },
    { id: 'apps', icon: '📱', title: 'Apps: Android, Windows, iPhone', body: `
      <ul>
        <li><b>Android</b> (<i>Settings → Apps</i> → NidPie.apk): the app and its favorites <b>widget</b> for the home screen. On first launch: server address, then username and password. It picks the home or the outside address by itself.</li>
        <li><b>Windows</b> (NidPieBar.exe): an always-visible price bar and an icon near the clock (green or red triangle depending on the market). Right-click the icon: alerts, settings, show or hide the bar, start with Windows.</li>
        <li><b>iPhone</b>: open the site in Safari → Share → "Add to Home Screen".</li>
        <li>On a computer, the site can also be installed as an app (install icon in the address bar).</li>
      </ul>` },
    { id: 'telegram', icon: '✈️', title: 'Telegram alerts', body: `
      <ol>
        <li>In Telegram, open <b>@BotFather</b>, send <code>/newbot</code> and follow the steps: it gives you a <b>token</b>.</li>
        <li><i>Settings → Alerts</i>: paste the token and save.</li>
        <li>Send <code>/start</code> to your new bot, then "Detect my conversation" and "Send a test".</li>
      </ol>
      <p>You will then receive price alerts and the movements of your tracked addresses. Each account has its own bot.</p>` },
    { id: 'account', icon: '👤', title: 'Account, security and backups', body: `
      <ul>
        <li><b>Settings → Account</b>: profile photo, password (changing it signs out your other devices), "Sign out of this device".</li>
        <li><b>Sensitive zone</b>: "Sign out everywhere" (all your devices), and for accounts other than the owner's, "Delete my account".</li>
        <li><b>Settings → Data → Backup</b>: download a file with all your data, or restore one. The server also keeps an automatic copy every day for 30 days, restorable in one click. The current state is always set aside before a restore.</li>
        <li>The downloaded file is not encrypted: keep it somewhere safe.</li>
        <li>After 10 failed password attempts, access is blocked for longer and longer.</li>
      </ul>
      <h4>For the server owner</h4>
      <ul>
        <li><b>Sign-ups open</b>: allows account creation or not.</li>
        <li><b>Manage accounts</b>: list of accounts (creation, last activity, devices) and deletion.</li>
      </ul>` },
    { id: 'help', icon: '🛟', title: 'Troubleshooting', body: `
      <ul>
        <li><b>An update does not show</b> (old logo, button not working): <i>Settings → Data → Full reload</i>.</li>
        <li><b>Version</b>: <i>Settings → Data</i> shows the installed and the latest published version. The server updates itself within 10 to 20 minutes.</li>
        <li><b>A tracked address shows "read error"</b>: check the chosen network and the address; the public service may be briefly unavailable, a new attempt happens every quarter hour.</li>
        <li><b>"Too many attempts"</b>: wait, the block lifts by itself.</li>
        <li><b>Forgotten password</b>: the owner can always get in with the server access code.</li>
      </ul>
      <p class="dim">Prices for information only (Binance, Yahoo Finance). NidPie gives no investment advice.</p>` },
  ],
};
