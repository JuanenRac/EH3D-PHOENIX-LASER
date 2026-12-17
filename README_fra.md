<p align="center">
  <img src="images/EH3D_PHOENIX_LASER_BANNER.svg" alt="EH3D-PHOENIX-LASER banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-LASER
<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | 🇫🇷 <b>Français</b> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### Gravure laser à partir d'une image et découpe à partir d'un dessin : tramage, G-code raster, contours SVG et DXF et grille d'étalonnage

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.3-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
</p>

---

**Vérification d'honnêteté - ce qui fonctionne aujourd'hui :** une bibliothèque Rust et un programme en ligne de commande (`phoenix-laser`) avec 1343 tests qui s'exécutent sur un ordinateur : il transforme une image en points par tramage et écrit le G-code d'un laser qui brûle ligne par ligne avec une puissance dynamique et un dépassement, lit des dessins SVG, DXF et LBRN2 et écrit le G-code qui découpe leurs contours (ceux de l'intérieur d'abord, avec la largeur du faisceau, des ponts et plusieurs passes) et grave leurs formes avec des lignes, avec les réglages de chaque calque dans un fichier, brûle du texte, des codes QR et des codes-barres, vérifie un programme contre les limites de la machine et écrit une grille d'essai puissance contre avance. Il a une fenêtre (compilée avec `--features gui`), le cadre de panneaux de la suite avec treize panneaux et quatre espaces de travail, qui ouvre une image ou un dessin, montre le trajet du laser, permet de changer les réglages et exporte le G-code ; la fenêtre n'a pas été vue sur un écran par une personne. Le lecteur de projets LBRN2 a été mesuré sur douze projets réels d'un fabricant de lasers (les douze sont lus et l'unique image qu'ils contiennent est décodée et gravée par points ; le sens de leur axe y n'a jamais été confirmé avec une pièce réelle). Il peut aussi envoyer un programme au plugin laser du serveur EH3D et suivre, suspendre ou arrêter le travail (`phoenix-laser server`), testé seulement contre un double du serveur. **Rien ici n'a tourné sur un vrai laser** : rien de ce qui en est tiré, ni d'autre chose, n'a été découpé ou brûlé sur une machine.

---

> **État de sécurité :** ce programme ne commande lui-même aucune machine et n'est pas un système de sécurité : il écrit du G-code, le vérifie et peut l'envoyer au plugin laser du serveur EH3D, qui n'est pour l'instant qu'un simulateur. Ce qu'il produit doit être vérifié par une personne avant tout essai sur une machine ; rien ici n'a fonctionné sur du matériel réel.


## 📋 En un coup d'œil

| | |
|---|---|
| Version | `0.2.3` |
| Maturité | Fonctionnel |
| Tests | 1343 |
| Pile technique | Rust |
| Sur du matériel réel | Non essayé : rien ici n'a fonctionné sur une machine |

**Aller à  :** [Présentation](#-présentation) · [Architecture](#-architecture) · [Démarrage rapide](#-démarrage-rapide) · [Tests](#-tests) · [Structure](#-structure-du-dépôt) · [Liés](#-projets-liés)

## 🚦 État du projet

Chaque ligne est une partie de ce dépôt et le feu dit où elle en est aujourd'hui. Elle est écrite d'après ce que le dépôt peut montrer (tests, compilations, exécutions), pas d'après ce qui est prévu.

🟢 Fait et vérifié · 🟡 Fonctionne, avec des limites connues · 🟠 À moitié fait ou pas encore vérifié · 🔴 Pas fait ou ne fonctionne pas

| Domaine | État | Ce que cela veut dire ici |
|---|---|---|
| Cœur | 🟡 | transforme une image en points par tramage et écrit le G-code d'un laser qui brûle ligne par ligne avec une puissance dynamique et un dépassement, lit des dessins SVG et DXF et les découpe ou les grave par calque (contours ordonnés, largeur du faisceau, ponts, passes, hachures), et une grille d'essai puissance contre avance ; testé sur un ordinateur avec des entrées normales et abîmées, pas avec une collection de fichiers réels. |
| Ligne de commande | 🟡 | `phoenix-laser` (`engrave`, `calibrate`, `info`, `cut`, `vector`, `layers`) exécute les mêmes fonctions que la bibliothèque et affiche le résultat ; chaque erreur revient sous forme de message et d'un code de sortie non nul. |
| Tests | 🟡 | 1343 tests passent (`cargo test`), avec des cas normaux, des cas limites et des entrées abîmées. |
| Sécurité | 🟡 | Rust sûr et simple (`forbid(unsafe_code)`) : rien ne panique sur les fichiers reçus et une mauvaise valeur est une erreur avec sa raison ; pas de revue indépendante. |
| Fenêtre | 🟠 | Écrite (egui, `--features gui`) comme le cadre de panneaux de la suite : ouvrir ou déposer une image ou un dessin SVG, DXF ou LBRN2, voir le trajet du laser (la découpe d'une couleur, le déplacement atténué), modifier le tableau des calques, les modes texte, code QR, code-barres, repères, cadre et focale, une grille d'étalonnage, zoom et déplacement, estimer la durée, vérifier, rapport, envoyer au serveur, exporter ; sa logique est testée, mais elle n'a pas été vue sur un écran par une personne. |
| Matériel réel | 🔴 | Non essayé : rien ici n'a été exécuté sur une machine. |
| Documentation | 🟡 | README en huit langues, le journal des modifications et les deux images dessinées depuis `docs/`. |

## 🎯 Présentation

* **L'image** (`eh3d-image`) : PNG (gris, couleur, transparent, 8 ou 16 bits) et PGM (texte et binaire) deviennent des niveaux de gris, les parties transparentes comptant comme blanc et la taille étant limitée pour qu'un fichier hostile ne puisse pas réclamer des gigaoctets ; `resize` moyenne les pixels pour qu'un point soit aussi gros que le faisceau.
* **Les points** (`src/dither.rs`) : un seuil ou une diffusion d'erreur de Floyd-Steinberg ou d'Atkinson ; les tests vérifient que l'obscurité d'un gris est conservée (un gris moyen brûle environ la moitié des points) et que le blanc ne brûle rien et le noir tout.
* **Le laser** (`src/raster.rs`, `src/calibrate.rs`) : une ligne après l'autre, de gauche à droite puis de droite à gauche, `M4` avec `S0` pendant le déplacement et la puissance choisie là où il brûle, un dépassement fixe ou calculé avec l'accélération (v au carré sur 2a) et une grille de carrés avec une puissance par colonne et une avance par ligne pour trouver ce qui convient à un matériau.
* **L'en-tête et les nombres de tout fichier de G-code** (`src/gcode_out.rs`) : le fichier s'ouvre sur des lignes de commentaire qui disent le générateur et sa version, les unités (mm, G21), l'image dont il vient avec son SHA-256 et les outils (le laser et sa puissance) ; une grille d'étalonnage dit qu'elle n'a pas de source. Un nombre s'écrit d'une seule façon (trois décimales au plus, pas de `-0`) et une valeur non finie est refusée au lieu d'être écrite `NaN` ou `inf`.
* **`--dry-run` :** `engrave` calcule le résultat et le compte (points, lignes, passages, longueur brûlée, temps) sans écrire le fichier de sortie, qui peut alors être omis.
* **Les dessins** (`src/svg.rs`, `src/dxf.rs`, `src/flatten.rs`, `src/vector.rs`) : un sous-ensemble sûr de SVG (tracés avec toutes leurs commandes, formes, transformations, groupes, unités et un `use` d'un élément du même fichier) et les entités d'un DXF (lignes, polylignes avec arcs, arcs, cercles, ellipses, splines, blocs avec leurs insertions, unités) deviennent des formes en millimètres ; les scripts, les images, un `use` d'un autre fichier, les entités déclarées et tout ce qui est inconnu sont ignorés ou refusés, la taille, la profondeur et le nombre d'éléments (ce qu'apporte un `use` compte) et de points sont limités par les réglages, un `use` qui revient sur lui-même est une erreur, et les courbes deviennent des segments droits dans une tolérance.
* **Découpe et gravure** (`src/order.rs`, `src/offset.rs`, `src/cut.rs`) : les formes sont groupées par calque (DXF) ou par couleur (SVG) ; chaque groupe est découpé (lignes libres jointes, les contours à l'intérieur d'un autre d'abord, le plus court déplacement, la largeur du faisceau retirée du bon côté, ponts laissés, plusieurs passes avec la mise au point qui avance) ou gravé (formes fermées remplies de lignes selon un angle, par la règle pair-impair) avec ses propres réglages. `phoenix-laser layers DRAWING --accel A` donne aussi le temps de chaque calque, la tête freinant et accélérant à chaque coin à `A` mm/s2 (et la part pendant laquelle le laser brûle), compté par l'aperçu du programme.
* **Le fichier de réglages** (`src/vconfig.rs`, `docs/vector-settings.md`) : toute valeur ajustée (les limites des lecteurs, la machine, les réglages de chaque calque) est dans un fichier texte simple vérifié ligne par ligne ; rien de cela n'est dans le code.
* **Le test de mise au point** (`src/calibrate.rs`, `[focus]` dans le fichier de réglages) : `phoenix-laser focus` brûle une échelle de courtes lignes, chacune avec la tête à une autre hauteur, et la ligne la plus nette montre où le faisceau est net ; le pas de hauteur n'a pas de valeur par défaut (le bas dépend de la machine), la puissance obéit à la limite de puissance et la tête revient à sa première hauteur. Avec `--powers 10,20,30` (jusqu'à 10 puissances), elle grave à la place une grille de mise au point : les mêmes lignes une fois pour chaque puissance, côte à côte avec une colonne par puissance, pour lire quelle puissance grave la ligne la plus fine à la hauteur du point ; la tête ne va qu'une fois à chaque hauteur et grave toutes les colonnes de cette rangée, et chaque puissance respecte la limite de puissance.
* **La grille d'essai d'un matériau** (`src/calibrate.rs`, `[calibrate]` dans le fichier de réglages) : `phoenix-laser calibrate --material NOM --materials FICHIER` répartit les puissances et les vitesses de la grille autour de ce que dit le matériau de la bibliothèque, dans les limites et sans répéter de valeur, et `--labels` grave la puissance de chaque colonne et la vitesse de chaque ligne à côté des carrés avec une police de traits, de sorte que la grille reste lisible sur le matériau ; un matériau au-dessus d'une limite est refusé, jamais abaissé. Avec un matériau, les chiffres sont gravés par défaut (`--no-labels` les retire) et la puissance et la vitesse minimales de l'échelle sont les clés `min_power_percent` et `min_feed_mm_min`.
* **Texte** (`src/text.rs`, `[text]` dans le fichier de réglages) : `phoenix-laser text OUT.nc --text TEXTE` grave un nom, un numéro de série ou une marque avec une police de traits du programme (majuscules, chiffres, espace et `. , - + / : ! ? ( ) = _ '` ; une minuscule est gravée en majuscule, un saut de ligne commence une rangée) et sans fichier de police. La hauteur d'une majuscule, les écarts entre lettres et rangées, la puissance, la vitesse et les passes sont des réglages ; un caractère que la police n'a pas, un texte de plus de `max_chars` caractères, une hauteur au-dessus de `max_height_mm`, une puissance ou une vitesse au-dessus de la limite, ou un travail qui sortirait du plateau sont refusés, jamais coupés, et le texte n'est jamais écrit dans un commentaire du programme. Les lignes d'un texte de plusieurs lignes peuvent être alignées à gauche, au centre ou à droite (`--align`), le texte peut être gravé en image miroir pour l'envers du verre ou de l'acrylique (`--mirror`), et une gravure qui durerait plus de `max_minutes` est refusée.
* **Code QR** (`src/qr.rs`, `[qr]` dans le fichier de réglages) : `phoenix-laser qr OUT.nc --text DONNÉES` grave des données sous forme d'un code QR propre au programme (versions 1 à 4, de 21 à 33 modules de côté, en mode octet, avec les quatre niveaux de correction d'erreurs de Reed-Solomon et le masque de plus faible pénalité), en remplissant chaque module sombre avec des lignes ; le symbole a été relu avec un décodeur indépendant dans toutes ses versions et tous ses niveaux, et les tests le relisent avec leur propre lecteur. Le côté d'un module, la distance entre les lignes, le niveau, la puissance, la vitesse, les passes et les limites sont des réglages ; des données au-delà de `max_bytes`, une version au-delà de `max_version`, un symbole plus grand que `max_size_mm`, un remplissage de plus de `max_lines` déplacements, une puissance ou une vitesse au-delà de la limite ou un travail hors du plateau sont refusés, jamais rognés ni réduits, et les données ne sont jamais écrites dans un commentaire du programme. `--print` montre le symbole sous forme de texte. Désactivé par défaut : `--invert` grave les modules clairs à la place (avec `--border-modules`, une bordure gravée autour), `--mirror` grave l'image miroir pour l'envers du verre ou de l'acrylique, `--overscan-mm` amène la tête jusqu'à chaque ligne et au-delà, laser éteint (refusé si elle sortait du plateau), et une gravure qui durerait plus de `max_minutes` est refusée.
* **Code-barres** (`src/barcode.rs`, `[barcode]` dans le fichier de réglages) : `phoenix-laser barcode OUT.nc --text DONNÉES` grave des données sous forme d'un code-barres Code 128 propre au programme (les caractères de l'espace à `~` dans le jeu B, et un texte d'un nombre pair de chiffres dans le jeu C, deux fois moins large, avec son symbole de contrôle), en remplissant chaque barre de lignes dans le sens de sa hauteur ; les tests le relisent avec leur propre lecteur, mais il n'a pas été lu avec un lecteur de codes-barres. La largeur de la barre la plus étroite, la hauteur, la distance entre les lignes, la puissance, la vitesse, les passes et les limites sont des réglages ; un octet qui n'est pas un caractère imprimable, plus de `max_chars` caractères, un code-barres plus large que `max_width_mm`, un remplissage de plus de `max_lines` déplacements, une gravure qui durerait plus de `max_minutes`, une puissance ou une vitesse au-delà de la limite ou un travail hors du plateau sont refusés, jamais rognés ni réduits, et les données ne sont jamais écrites dans un commentaire du programme. `--mirror` grave l'image miroir pour l'envers du verre ou de l'acrylique.
* **Hachures croisées** (`src/cut.rs`, `hatch_cross` dans un calque) : un calque `engrave` avec `hatch_cross = on` (ou `--cross` dans `vector` et `trace`) est rempli une seconde fois avec des lignes à angle droit des premières, avec le même espacement, à chaque passe, et la limite de lignes vaut pour chaque jeu ; l'énergie d'un millimètre carré que donne la liste des calques est doublée, et l'aperçu et la vérification du programme le voient comme n'importe quel autre programme.
* **Une ligne autour de plusieurs formes** (`src/offset.rs`, `phoenix-laser outline`) : `outline DRAWING OUT.svg|dxf --offset MM` éloigne chaque forme fermée d'un dessin (ou celles de `--layer NAME`) de la distance donnée et réunit les formes déplacées en une seule ligne extérieure, de sorte qu'un logo et son anneau ont une seule ligne de coupe ; la ligne est écrite avec le dessin (ou seule avec `--outline-only`) dans un calque à part, en rouge. La réunion coupe chaque arête là où elle en rencontre une autre, garde les morceaux qui ne sont pas dans une autre forme et vérifie l'aire du résultat par rapport aux formes, si bien qu'une ligne ratée est une erreur ; les trous des formes sont laissés de côté et plus de 20000 arêtes au total sont refusées. Essayé avec des dessins écrits pour les tests et avec des carrés aléatoires d'une grille ; rien n'a été coupé.
* **Travail découpé en zones** (`src/job.rs`, `phoenix-laser split`) : `split DRAWING OUT.nc --zone W,H` calcule le programme de `cut` (les calques, le trait de coupe, les ponts, les passes et la mise au point comme le disent les réglages) et le découpe en programmes d'une grille de zones de W sur H mm, pour une pièce plus grande que le plateau ou un travail que l'on déplace sous la tête entre les morceaux : chaque zone est écrite sous la forme `OUT-rRcC.nc` et décalée pour être gravée là où l'est la première. Un déplacement qui franchit la ligne entre deux zones y est coupé, un déplacement le long de cette ligne n'est gravé qu'une fois, la tête se rend laser éteint là où commence chaque partie et la mise au point est refaite dans chaque zone ; chaque programme est vérifié avant que le premier soit écrit, et un travail qui tient dans une zone, plus de 400 zones ou un côté hors de 1 à 10000 mm sont refusés. Essayé avec des dessins écrits pour les tests et avec du travail aléatoire (la longueur gravée des zones égale celle de l'ensemble) ; rien n'a été coupé, et rien n'est fait pour la largeur du faisceau ni pour le jeu du matériau aux lignes.
* **Les objets d'un dessin** (`src/objects.rs`, `phoenix-laser objects`) : chaque forme que donnent les lecteurs de SVG, DXF et LBRN2 porte l'identité de l'objet du fichier dont elle vient (l'`id` d'un élément SVG, `h` et le handle d'une entité DXF, `o` et la place d'une forme d'un projet ; une identité répétée reçoit `~2`, `~3`), la même à chaque lecture du même fichier, et un nom quand le fichier en donne un (l'étiquette d'un élément SVG) ; `objects DRAWING` les liste avec leur calque et leur taille. C'est la base des réglages d'un seul objet ; seule, elle ne change rien.
* **Réglages d'un seul objet** (`src/objects.rs`, `docs/objects-contract.md`) : `--objects FILE` (une section `[object ID]` par objet) et `--object ID=power:20,passes:2` sur `cut`, `vector` et `split` changent la puissance, la vitesse, les passes, le mode ou le calque d'un objet désigné par l'identité que liste `objects`. Un objet ne peut qu'être rendu plus sûr que son calque : sa puissance ne peut dépasser celle du calque, sa vitesse ne peut lui être inférieure, les passes restent dans la limite de la machine et rien ne dépasse les limites du profil ou du matériau ; une valeur interdite est une erreur avec un code stable (`PHOENIX-LASER-OBJ-...`), ou est ramenée à la limite avec une note quand le travail dit `on_excess = clamp`. Un objet aux réglages propres est une opération de plus, après celles de son calque, et le programme est vérifié comme tout autre. Le fichier est limité en taille, en lignes et en overrides. Le contrat pour le serveur et les clients est proposé dans `docs/objects-contract.md` ; la fenêtre ne modifie pas encore les overrides.
* **Le cadre du travail** (`src/frame.rs`, `[frame]` dans le fichier de réglages) : `phoenix-laser frame` écrit un programme qui parcourt le rectangle du travail laser éteint, à partir d'une taille ou de la boîte de ce qu'un programme G-code brûle, pour voir où il tombera ; une faible puissance pilote exige `--confirm-laser-on` à chaque fois, est plafonnée à 5 % (`max_pilot_percent` de `[frame]` change le plafond) et obéit à la limite de puissance, et un cadre hors du plateau est refusé.
* **Repères de positionnement** (`src/frame.rs`, `[marks]` dans le fichier de réglages) : `phoenix-laser marks OUT.nc --size W,H` grave à faible puissance un L à chaque coin du rectangle du travail (sur ses bords, ou à `margin_mm` à l'extérieur) et, avec `--centre-cross`, une croix au milieu, pour pouvoir remettre le matériau au même endroit et aligner un second travail sur le premier. Contrairement au cadre, les repères sont gravés : la puissance et la vitesse respectent les limites de la machine, et un bras plus long que la moitié d'un côté du rectangle ou des repères qui sortiraient du plateau sont refusés, jamais rognés. La longueur des bras, la marge, la puissance, la vitesse et les passes sont des réglages. `phoenix-laser align PICTURE.pgm --size W,H --px-per-mm S` trouve les repères dans une image du plateau prise de dessus et dit de combien ils s'écartent de leur place (le décalage à ajouter à l'origine du travail et la rotation), en refusant une image où un repère manque, est trop éloigné ou trop tourné ; il n'a été essayé que sur des images que `--simulate` dessine, jamais sur une vraie caméra.
* **L'aperçu** (`src/preview.rs`) : `phoenix-laser preview` lit un programme G-code (le sien ou un autre), affiche les mouvements, la longueur brûlée et parcourue, la boîte, les puissances et un temps qui compte le freinage dans les coins, avertit de ce qui semble dangereux (laser allumé pendant un déplacement rapide, pas d'avance, puissance au-dessus du plein, travail hors du plateau, pas de fin) et dessine le parcours en SVG ; les tests relisent ce que la gravure écrit et vérifient la même longueur. Avec `--laser-watts W` (la puissance du laser à pleine puissance), elle indique aussi l'énergie que le programme grave, d'après la puissance de chaque déplacement comme part de `--smax` sur la durée de gravure, et sa puissance moyenne.
* **La bibliothèque de matériaux** (`src/materials.rs`, `examples/materials.cfg`) : ce qui convient à chaque matériau et manière de travailler s'écrit une fois dans un fichier texte (`[material NOM]` : puissance, vitesse, passes, pas de mise au point, largeur du faisceau, hachures, taille du point, tramage et courbe de tons) et se choisit avec `--material NOM --materials FICHIER` ; les options de la ligne de commande l'emportent et la limite de puissance vaut sur les deux. `phoenix-laser materials FICHIER` liste la bibliothèque.
* **La limite de puissance** (`src/safety.rs`, `max_power_percent` dans `[machine]`, `--max-power`) : un programme dont la puissance dépasse la limite est refusé avec une erreur qui nomme le calque ou l'option, jamais abaissé sans le dire ; la limite est de 100 % tant qu'un fichier ou une option n'en dit pas moins.
* **Profils de machine** (`[profile NAME]` dans le fichier de réglages, `--profile NAME`) : qui a deux machines, ou change le module laser pour un autre, garde un profil pour chacune (la course du plateau, la limite de puissance, la limite de vitesse, la valeur de pleine puissance et les watts) ; le profil choisi est la machine, et `--max-speed` accompagne `--max-power` : une vitesse au-delà de la limite est refusée, jamais abaissée.
* **Contours à partir d'une image** (`src/trace.rs`, `[trace]` dans le fichier de réglages) : `phoenix-laser trace` suit le contour d'un logo, d'une silhouette ou d'un pochoir au lieu de le brûler point par point ; les niveaux de gris sont séparés par un seuil, le bord est trouvé par marching squares à précision sous-pixel, simplifié jusqu'à ce qu'aucun point ne soit à plus de `simplify_mm` de la ligne, et les taches sont écartées ; le résultat est un calque de dessin, découpé (ou rempli de lignes) avec les mêmes réglages et les mêmes vérifications, et la taille de l'image, les morceaux de bord, les contours et les points sont tous limités.
* **Tons, matériaux et limites dans la fenêtre** (`src/window.rs`) : les cases de la courbe de tons (gamma, contraste, luminosité, inversion et niveaux auto) travaillent l'image avec la même fonction que la ligne de commande ; une bibliothèque de matériaux se charge depuis un fichier (ou celui que nomme `PHOENIX_LASER_MATERIALS`) et choisir un matériau remplit les cases de la puissance, de la vitesse, du point, du tramage, des tons et chaque calque d'un dessin ; les limites de puissance et de vitesse sont aussi des cases et une valeur au-delà est refusée, jamais abaissée. Les valeurs de départ viennent du fichier de réglages (`[tone]`, `[machine]`).
* **Matériaux modifiés dans la fenêtre** (`src/window.rs`, `src/materials.rs`) : la section des matériaux peut modifier, copier, créer depuis les cases (puissance, vitesse, point, dépassement, tramage et courbe de tons) et supprimer un matériau, et créer une nouvelle bibliothèque ; une case pour chaque clé du fichier reçoit les valeurs, et l'enregistrement réécrit la section de ce matériau à sa place (ou l'ajoute à la fin) sans toucher aux commentaires, aux lignes vides, à l'ordre, aux fins de ligne ni aux autres matériaux. Une valeur hors de sa plage, un nom vide, trop long ou déjà pris, un fichier qui n'est pas en UTF-8 ou n'est pas une bibliothèque valide sont refusés, avec la clé nommée et le fichier intact, sans jamais rien rogner ; supprimer demande un second appui, et une nouvelle bibliothèque n'est jamais écrite sur un fichier existant.
* **Le test de mise au point dans la fenêtre** (`src/window.rs`) : un mode avec les cases de la section `[focus]` (la hauteur de la première ligne, le pas, le nombre et la longueur des lignes, leur espacement, la vitesse et la puissance) ; le test est calculé avec la même fonction que `phoenix-laser focus`, sa puissance et sa vitesse obéissent aux limites, il n'y a pas de pas par défaut car le sens du bas dépend de la machine, et un avertissement que le test déplace Z reste dans les notes. Une case pour les puissances de la grille (jusqu'à 10, séparées par des virgules) fait brûler à la fenêtre la grille de mise au point de `focus --powers` : les lignes une fois pour chaque puissance, une colonne pour chacune ; la case de la puissance unique n'est alors pas utilisée, et une puissance qui n'est pas supérieure à 0 jusqu'à 100, qui dépasse la limite ou qui est en trop grand nombre est refusée.
* **Texte dans la fenêtre** (`src/window.rs`) : un mode avec une case pour les mots et les cases de la section `[text]` (la hauteur d'une majuscule, la lettre la plus haute, les espaces entre lettres et lignes, la puissance, la vitesse, les passes et le nombre maximal de caractères) ; le texte est calculé avec la même fonction que `phoenix-laser text`, depuis l'origine de la machine, si bien qu'une lettre que la police n'a pas, un texte au-delà d'une limite, une puissance ou une vitesse au-delà de la limite de la machine ou un travail hors du plateau (quand le fichier de réglages le donne) est refusé et la ligne d'état dit pourquoi ; il s'écrit sous le nom `text.nc` avec l'en-tête de la ligne de commande. L'alignement des lignes, l'interrupteur miroir et la durée maximale sont aussi dans la fenêtre.
* **Code QR dans la fenêtre** (`src/window.rs`) : un mode avec une case pour les données, le choix du niveau de correction d'erreurs et les cases de la section `[qr]` (le côté du module, la distance entre les lignes, la puissance, la vitesse, les passes, le nombre maximal d'octets, la version et le côté maximaux, et le nombre maximal de déplacements de gravure) ; le symbole est calculé avec la même fonction que `phoenix-laser qr`, depuis l'origine de la machine, si bien que des données qui ne tiennent pas, un symbole au-delà d'une limite, une puissance ou une vitesse au-delà de la limite de la machine ou un travail hors du plateau (quand le fichier de réglages le donne) est refusé et la ligne d'état dit pourquoi ; il s'écrit sous le nom `qr.nc` avec l'en-tête de la ligne de commande. Les interrupteurs inversé et miroir et les cases de la bordure, de l'élan et de la durée maximale sont aussi dans la fenêtre.
* **Repères de positionnement dans la fenêtre** (`src/window.rs`, `[marks]` dans le fichier de réglages) : un mode avec des cases pour la taille du rectangle, la branche de chaque L, la marge, la puissance, la vitesse et les passes et un interrupteur pour la croix du milieu (un fichier de réglages remplit les cases de `[marks]`) ; les repères sont calculés avec la même fonction que `phoenix-laser marks` depuis l'origine de la machine, et une branche plus longue qu'un demi-côté, une puissance ou une vitesse au-dessus de la limite ou des repères hors du plateau sont refusés, avec la case ou la raison dans la ligne d'état. Il s'écrit sous le nom `marks.nc` avec l'en-tête habituel.
* **Code-barres Code 128 dans la fenêtre** (`src/window.rs`, `[barcode]` dans le fichier de réglages) : un mode avec une case pour les données, un interrupteur pour l'image en miroir et les cases de la section `[barcode]` (la largeur de la barre la plus étroite, la hauteur, l'écart entre les lignes, la puissance, la vitesse, les passes et les limites ; un fichier de réglages les remplit) ; le code-barres est calculé avec la même fonction que `phoenix-laser barcode` depuis l'origine de la machine, et des données qui ne sont pas du texte imprimable ou trop longues, un code-barres au-dessus d'une limite, une puissance ou une vitesse au-dessus de la limite de la machine ou un travail hors du plateau sont refusés, avec la case ou la raison dans la ligne d'état. Il s'écrit sous le nom `barcode.nc` avec l'en-tête habituel.
* **Le cadre dans la fenêtre** (`src/window.rs`, `[frame]` dans le fichier de réglages) : un mode qui encadre l'image ou le dessin ouvert laser éteint ; la marge, les tours et la vitesse sont des cases. Une puissance pilote supérieure à 0 allume le laser, donc la fenêtre demande et rien n'est calculé ni écrit tant que la personne n'a pas répondu oui, à chaque fois (changer une case, changer de mode ou écrire le fichier retire la réponse), sous le plafond de `max_pilot_percent`, la limite de puissance et le plateau.
* **L'aperçu dans la fenêtre** (`src/window.rs`) : tout G-code que calcule la fenêtre est compté par le même aperçu que `phoenix-laser preview` (déplacements, longueur brûlée et parcourue, un temps qui compte les coins avec l'accélération de la case, et ce qui semble dangereux, comme un travail hors du plateau du fichier de réglages), et un programme de n'importe quelle origine (`.nc`, `.ngc`, `.gcode`, `.gc`, `.tap`) peut être ouvert ou déposé sur la fenêtre pour voir son tracé et ses notes. Il est lu comme du texte, jamais exécuté et jamais réécrit. La puissance du laser peut être saisie dans une case (le fichier de réglages et un profil de machine la remplissent depuis `laser_watts` ; 0 signifie qu'elle n'est pas connue) : l'aperçu indique alors aussi l'énergie que le programme brûle et sa puissance moyenne, comme le fait `phoenix-laser preview --laser-watts`, et une valeur qui n'est pas un nombre de 0 à 1000 est refusée.
* **Le contour dans la fenêtre** (`src/window.rs`, `[trace]` dans le fichier de réglages) : un mode qui suit le contour de l'image ouverte avec la même fonction que `phoenix-laser trace` et le coupe, ou remplit ses formes de lignes, comme une couche appelée `trace` ; les cases sont le seuil, la simplification et la plus petite pièce, avec un interrupteur pour une encre claire ; la puissance et la vitesse sont celles des cases du laser et respectent les limites, et les limites de l'image (`max_pixels`, `max_contours`, `max_segments`) sont celles du fichier de réglages, si bien qu'une image trop détaillée est une erreur et non un programme lent.
* **Le profil de machine dans la fenêtre** (`src/window.rs`, `[profile NAME]` dans le fichier de réglages) : une liste dans le panneau latéral avec les machines du fichier ; celle qui est choisie est la machine, comme `--profile` la fait, de sorte que les cases de la valeur de pleine puissance et des limites de puissance et de vitesse prennent ses valeurs et que le lit du profil est celui que vérifient le cadre et l'aperçu. Ce qu'un profil omet vient de `[machine]`, un profil absent du fichier ne change rien, et les limites refusent toujours une puissance ou une vitesse au-dessus.
* **La grille à partir d'un matériau dans la fenêtre** (`src/window.rs`, `[calibrate]` dans le fichier de réglages) : le mode d'étalonnage liste les matériaux de la bibliothèque ; avec l'un d'eux choisi, la grille est répartie autour de sa puissance et de sa vitesse avec la même échelle que `phoenix-laser calibrate --material` (cases pour les étapes, l'écart et la puissance et la vitesse minimales, tenues entre elles et les limites), et un interrupteur grave les chiffres à côté des carrés avec la hauteur de sa case. Sans choix, c'est la grille des deux listes, comme avant.
* **La vérification du programme dans la fenêtre** (`src/window.rs`, `[verify]` dans le fichier de réglages) : un programme G-code ouvert pour être vu est aussi vérifié par `phoenix-laser verify` avec les limites de la fenêtre et le plateau du fichier de réglages, et le panneau latéral dit s'il réussit (avec le début de son SHA-256) ou ce qui ne va pas ; une case tient le dépassement autorisé hors du plateau laser éteint (0 par défaut, jusqu'à 100 mm), et un programme qui grave hors du plateau échoue quelle que soit la case.
* **La vérification d'un programme** (`src/verify.rs`) : `phoenix-laser verify PROGRAMME.nc` lit un programme G-code (de ce programme ou d'un autre) comme du texte, ne l'exécute jamais, et donne le SHA-256 du fichier exact, ce qu'il fait et un verdict : il ne passe que sous la limite de puissance et de vitesse de la machine, dans le plateau (le travail en dehors échoue ; `--overscan-mm` ou `overscan_mm` dans `[verify]` laisse la tête dépasser le plateau de cette distance, laser éteint, comme le dépassement d'un autre programme, et brûler en dehors du plateau échoue toujours), avec le laser éteint pendant chaque déplacement rapide et une avance sur chaque déplacement qui brûle. `--json` donne le rapport qu'un autre programme peut conserver à côté d'une autorisation liée à ce hash, avec le profil de machine, le SHA-256 du fichier de réglages d'où viennent les limites et les noms des contrôles faits, et le code de sortie est 1 en cas d'échec. `report` écrit cette vérification comme quelque chose à lire avant un travail, dans la langue de `--lang` (anglais, espagnol, allemand, français, italien, japonais, chinois ou portugais du Portugal) : le SHA-256, les déplacements et la durée, la puissance et la vitesse maximales face aux limites, l'énergie, si le matériau était vérifié, les zones interdites et les verrouillages, et un verdict.
* **Une vérification liée au programme qui a été autorisé** (`src/verify.rs`) : `phoenix-laser verify PROGRAMME.nc --expect-sha256 HASH` fait échouer le programme quand son SHA-256 n'est pas les 64 chiffres hexadécimaux donnés, et dit lequel il a, de sorte qu'un programme modifié après avoir été examiné n'est pas exécuté par erreur ; l'échec figure aussi dans le rapport JSON.
* **Zones interdites, verrouillages, le rapport et la liste des réglages** (`src/guard.rs`, `src/report.rs`, `src/contract.rs`) : les rectangles du plateau qu'un programme doit éviter (`[zone NOM]`) et l'état de l'arrêt d'urgence, du capot et de l'assistance d'air tels que les dit le fichier de réglages (`[interlocks]`) font échouer la vérification et empêchent l'envoi d'un programme, d'un travail vectoriel et d'un tir d'essai ; ce qui part vers le serveur est limité à 40 % de la puissance sauf si `[send]` donne une autre limite ; `phoenix-laser report` écrit la vérification à lire avant un travail, en huit langues ; `phoenix-laser settings` liste chaque réglage pour qu'un autre programme le lise. Aucun capteur ni arrêt d'urgence réel n'a été essayé.
* **Envoi au serveur EH3D** (`src/server.rs`, `[server]` dans le fichier de réglages) : `phoenix-laser server send PROGRAMME.nc` envoie un programme G-code comme travail du plugin `laser` d'EH3D-SERVER, avec le client commun de la suite (`eh3d-serverclient` d'EH3D-COMMON : les clés `server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries` et `server_mdns`, des essais répétés avec des pauses croissantes, une requête qui crée quelque chose n'est jamais envoyée deux fois et les refus du serveur sont dits par leur code dans la langue du système). Avant de partir, le programme est vérifié contre les limites de la machine des réglages (la limite de puissance et de vitesse, le plateau) et un programme qui échoue n'est pas envoyé ; `--follow` reste jusqu'à la fin du travail ; `status`, `job`, `pause` et `resume` s'informent de la machine et du travail et le suspendent ou le laissent continuer ; `stop` est l'ARRÊT D'URGENCE de la machine laser : le travail s'arrête aussitôt et la machine est verrouillée, si bien qu'elle ne prend aucun programme et qu'on ne lui en envoie aucun, jusqu'à ce qu'un administrateur lance `release`. Le jeton n'est jamais imprimé (il peut être dans la variable `PHOENIX_LASER_SERVER_TOKEN`) et circule en clair sur du HTTP simple. Les commandes locales ne sont pas touchées. Testé contre un double du plugin laser, en mémoire et sur une socket de cet ordinateur ; le plugin du serveur est lui-même un simulateur, et rien de cela n'a tourné avec un vrai laser. `phoenix-laser server vector DRAWING.svg|dxf` envoie un dessin comme travail vectoriel (les tracés et une opération par calque, d'abord vérifiés contre les limites des réglages), et `phoenix-laser server test-fire --power-percent P --confirm-fire` fait tirer le laser un instant pour trouver la focale (le serveur le refuse pendant qu'un travail tourne, tant qu'un arrêt d'urgence retient la machine, avec le capot ouvert ou l'assistance d'air éteinte, et au-delà de sa propre limite). La clé de ce poste (`server_station_key`, en écriture seule, dans la section Serveur) accompagne la connexion pour que le serveur la compte comme faite à l'atelier ; une adresse `https://` n'est jointe qu'avec le certificat du serveur épinglé par son empreinte (`server_tls_pin` ; `server_tls_pinning = off` accepte n'importe quel certificat, pour un banc d'essai seulement). Le jeton du serveur est gardé dans le trousseau du système (Gestionnaire d'identification de Windows, trousseau de macOS ou Secret Service), pas dans le fichier de réglages ; un jeton trouvé dans le fichier y est déplacé la première fois. Sans trousseau il reste dans le fichier, lisible par son seul propriétaire, avec un avertissement (`server_token_keychain = off` le laisse dans le fichier).
* **Envoi au serveur depuis la fenêtre** (`src/window.rs`, `src/linkpane.rs`, `[server]` dans le fichier de réglages) : la section du serveur de la fenêtre montre le panneau de la suite (l'adresse, le jeton, la machine, les limites de la liaison, l'état de la liaison et une connexion avec nom et mot de passe), et son bouton envoie le programme calculé comme travail de la machine laser, montre l'avancement et permet de le suspendre, de le laisser continuer ou de l'arrêter avec un bouton d'ARRÊT D'URGENCE (le travail s'arrête aussitôt et la machine reste verrouillée jusqu'à ce qu'un administrateur la libère) ; un cadre qui allume le laser sans avoir été confirmé et un programme qui échoue à la vérification des limites ne sont pas envoyés, et un programme ouvert seulement pour être vu n'est envoyé tel quel qu'après avoir réussi la vérification et une fois la case cochée par la personne. Fermer la fenêtre laisse le travail où il en est sur le serveur.
* **Projets LBRN2** (`src/lbrn2.rs`, `docs/lbrn2.md`, `examples/lbrn2_survey.rs`) : `cut`, `vector`, `layers` et `convert` (et la fenêtre) lisent aussi les projets `.lbrn2`. Les rectangles, les tracés (segments droits et courbes de Bézier), les groupes avec leurs transformations et le contour d'un texte deviennent un dessin en millimètres ; chaque calque du projet devient une ligne du tableau avec sa puissance, sa vitesse (le projet donne des mm/s, le tableau des mm/min), ses passes, l'écart de remplissage et l'ordre comme suggestions sur lesquelles les limites de la machine continuent de valoir, et un calque qui n'est pas envoyé au laser est ignoré. Les images dans un projet (un PNG ou un PGM en base64) sont décodées dans des limites et gravées par points avec `phoenix-laser engrave PROJET.lbrn2 OUT.nc` (la puissance et la vitesse du calque de l'image servent quand la ligne de commande n'en donne pas, et une valeur au-dessus de la limite est refusée, jamais abaissée) ; une ellipse et un polygone (écrits d'après les seuls noms de leurs attributs, un prototype), les ponts d'un calque et le compteur du texte variable sont lus aussi, et une image au-dessus d'une limite ou dans un autre format, ainsi que les formes d'un type absent des exemples réels, sont laissées de côté et comptées dans les notes avec un code stable. Le format est lu d'après le comportement de douze projets réels, sans spécification, et l'axe y est pris comme celui d'un SVG sauf si `lbrn2_flip_y = off` dit autre chose : le sens n'a jamais été confirmé avec une pièce réelle, et chaque lecture le dit dans ses notes. `phoenix-laser text OUT.nc --text 'N{counter:4} {name}' --csv FICHIER.csv` (ou `--counter DÉBUT,PAS,NOMBRE`, ou `--counter-project PROJET.lbrn2`) écrit un programme par ligne d'un fichier CSV, tous vérifiés avant que le premier soit écrit, et `--preview` montre le texte de chaque ligne sans rien écrire. `cargo run --release --example lbrn2_survey -- DOSSIER` lit tous les fichiers `.lbrn2` d'un dossier et dit lesquels sont lus, lesquels ne le sont pas et pourquoi, et quels éléments et attributs les fichiers contiennent que le lecteur n'utilise pas.
* **Fichiers d'essai, l'ancien format de projet et les préréglages en texte** (`src/testfiles.rs`, `src/presets.rs`, `src/dxf.rs`, `src/lbrn2.rs`) : le lecteur de DXF dessine le contour d'un `HATCH` et d'un `SOLID` ; les projets `.lbrn` (l'ancien format, aux tracés écrits comme éléments `V` et `P`) sont lus comme les `.lbrn2` et leurs textes sont dessinés avec la police à traits ; `--project-layers` donne aux calques d'un projet leur puissance, leur vitesse et leurs passes en ligne de commande ; `calibrate` accepte des plages (`--powers 20:80:20`) ; `phoenix-laser matrix` écrit la matrice puissance contre vitesse comme un projet avec un calque par couple ; `phoenix-laser ytest` écrit le projet qui montre où pointe l'axe Y ; un livre de préréglages se garde en texte et `phoenix-laser presets` le liste. Rien n'a été gravé : la matrice et l'essai de l'axe Y n'ont pas été ouverts dans un autre programme.
* **La fenêtre de panneaux** (`src/panels.rs`, `src/gui.rs`) : la fenêtre est le cadre de panneaux de la suite (`eh3d-dock`) : treize panneaux (pièces jointes, vue, calques, réglages du travail, propriétés, bibliothèque, matériaux, cadrage, machine, simulation et durée, travail, rapport et console) qui peuvent être retirés, remis, déplacés, groupés en onglets, détachés, repliés et agrandis ; quatre espaces de travail par tâche, pas par niveau d'expérience (Préparer, Exécuter, Réviser et Compact) ; une barre de menus avec Fichier, Édition, Affichage, Outils, Fenêtre et Aide ; et, hors de tout panneau pour qu'aucun espace de travail ne puisse les cacher, l'arrêt du travail et l'état des verrouillages. La disposition est gardée dans le fichier de réglages sous forme de lignes qui commencent par `dock.`, que le lecteur des réglages laisse tranquilles. Les panneaux, les espaces de travail et les menus sont des données avec des tests ; la fenêtre n'a pas été vue sur un écran par une personne.
* **Un ruban à quatre vues** (`src/gui/ribbon.rs`, `src/gui/ribbonui.rs`, `src/gui/ribbonwin.rs`) : **Préparer**, **Vérifier**, **Exécuter** et **Machine**, une par tâche, remplacent l'ancienne barre de boutons. Chaque bouton a un dessin fait pour ce programme et ses mots, dans le cramoisi du programme, répond au pointeur et n'est là que s'il sert à quelque chose. L'arrêt d'urgence est le premier bouton de chaque vue, au-dessus de toute fenêtre, et ne s'appuie que tant qu'un travail est suivi sur le serveur, comme avant ; la pause et la reprise de ce travail sont aussi dans le ruban. Ce qui n'existe pas encore est listé dans une fenêtre à part, sans rien à presser (`docs/NOT_YET.md`). Ce code a été écrit sans compilateur sous la main : il n'a pas été compilé, exécuté ni vu sur un écran.
* **Préréglages liés aux calques, réglage direct et journal des travaux dans la fenêtre** (`src/winpresets.rs`, `src/winlive.rs`, `src/winjournal.rs`, `src/gui/toolwin.rs`) : un livre de préréglages est lu et écrit dans un fichier à lui (jamais par-dessus un autre fichier), un préréglage est copié dans un calque ou lié à lui (la fenêtre signale un calque lié modifié à la main) et un changement du préréglage atteint tous les calques liés ou aucun. Le réglage direct écrit dans la table des calques une puissance et une vitesse abaissées ; il ne les augmente que si `[live]` laisse la plage au-dessus de 100 %, après une confirmation pour les pourcentages saisis, et jamais au-delà des limites de la machine ou du serveur. Le journal ajoute une ligne pour le programme exact qui a été calculé, avec le verdict du contrôle ; une ligne dit ce qu'une personne affirme avoir gravé et ne prouve rien. Le bouton « Envoyer au travail en cours » (et `server adjust`) demande au serveur de modifier le travail qui tourne, dans les limites que le serveur donne pour lui et après une confirmation de ce qui augmente la puissance ou ralentit la tête ; il n'est essayé que sur un double du serveur. Écrit sans compilateur : pas encore compilé ni exécuté.
* **Points de départ de la base commune de matériaux** (`src/commonmat.rs`, fonctionnalité `common-machining`) : un matériau, un type de laser (diode ou CO2), découpe ou gravure, la puissance du laser en watts et l'épaisseur donnent la puissance, la vitesse et les passes que contient la base commune, telles quelles, avec la note toujours visible que personne ne les a essayées sur une machine, et les raisons quand le matériau ne doit pas rencontrer un laser (il n'y a alors pas de réponse). Hors de la plage connue de la base, pas de réponse non plus, jamais de supposition. La fonctionnalité est activée par défaut (la compilation est fixée à une version d'EH3D-COMMON qui a le module `machining`) ; `--no-default-features` la laisse de côté.
* **Sous-calques** (`src/sublayers.rs`, `[sublayer CALQUE/ÉTIQUETTE]` dans le fichier de réglages) : un calque peut être travaillé plus d'une fois, par exemple un remplissage puis un contour, chaque passe avec son propre mode, sa puissance, sa vitesse, ses passes, son pas de focale et sa hachure. Un sous-calque part des réglages de son calque et est tenu par les limites de la machine comme un calque (une erreur nomme le calque et l'étiquette, et rien n'est baissé en silence) ; le travail va d'abord en gravure et enfin en découpe, chaque type selon son `order`, et `layers` liste les passes avec leur temps. Le serveur ne reçoit que les calques, et le dit.
* **Où va le travail, son cadre et son temps** (`src/job.rs`, `[job]` dans le fichier de réglages) : le travail est placé par l'un des neuf points de sa boîte (`anchor`), ou laissé où il a été dessiné avec `align = page` ; le cadre du travail est sa boîte avec la marge de `[frame]`, tracé laser éteint et refusé s'il sortait du plateau ; le temps est une fourchette, de chaque mouvement à sa propre avance sans freinage jusqu'au temps de l'aperçu avec le freinage à chaque angle à `accel_mm_s2`, et les passes sont dans les deux.
* **Préréglages et réglage en direct** (`src/presets.rs`, `src/live.rs`, `[live]` dans le fichier de réglages) : un préréglage d'un matériau et d'une épaisseur est assigné à un calque (une copie) ou lié à lui (le calque suit le préréglage ; un changement dit quels calques il a atteints et est refusé en entier si l'un ne peut pas l'accepter). Les valeurs de la base commune sont utilisées telles quelles, marquées comme non essayées sur une machine, et les secondes valeurs d'autres sources ne sont utilisées que si on les demande. Le réglage en direct de la puissance et de la vitesse est un calcul tenu par quatre limites (sa propre plage, qui par défaut ne relève jamais une valeur, la machine, le serveur et le pilote) et dit quelle limite a retenu une valeur ; rien n'est envoyé à une machine.
* **Le rapport dans la fenêtre** (`src/window.rs`) : le rapport de `phoenix-laser report` peut être fait à partir du programme calculé par la fenêtre, dans la langue de la fenêtre, et il est abandonné dès que quelque chose change.
* **Tramage ordonné** (`src/dither.rs`) : `--dither bayer` (aussi dans la fenêtre) décide chaque point selon sa place et son gris avec une matrice de Bayer 8 x 8, donc le motif est régulier et le même gris brûle toujours les mêmes points ; les tests vérifient que chaque niveau de la matrice apparaît une fois et que le noircissement d'un gris est conservé.
* **Une vérification qui lit comme le contrôleur** (`src/preview.rs`, `src/verify.rs`) : les espaces dans un nombre ne comptent pas ; `M3` allumé pendant que la tête attend, fait une pause ou que le programme finit, une commande `$` dans le programme, une partie illisible, `G93`, les codes M que d'autres contrôleurs emploient pour un laser, les caractères que GRBL exécute aussitôt et un programme trop long pour être lu en entier font échouer `verify`, et aucune autre note ne peut chasser un danger du rapport. Elle refuse aussi ce que le contrôleur refuserait (les commentaires entre parenthèses ne s'imbriquent pas, des mots inconnus, des mots qui ne peuvent pas partager une ligne, une ligne trop longue, une somme de contrôle), un mouvement après `M2` et l'écriture de ce que le contrôleur conserve (`G10`, `G28.1`, `G30.1`) ; les commandes et la fenêtre n'écrivent aucun programme qui échoue à la vérification (`src/gate.rs`), et jamais une puissance supérieure à celle demandée.
* **Réglages du contrôleur et alarmes** (`src/grblset.rs`, `src/grblcodes.rs`) : `phoenix-laser controller` compare la réponse enregistrée à `$$` avec la machine (mode laser, pleine puissance `$30`, puissance minimale, pouces, course), `verify --controller` l'ajoute au verdict et `phoenix-laser explain` dit ce que signifie une alarme ou une erreur, dans les huit langues ; rien n'est envoyé à une machine, et aucune liste ni alarme d'un vrai contrôleur n'a été essayée.
* **Première mise en route d'un laser** (`src/testcli.rs`) : `phoenix-laser checklist` énumère, en huit langues, les étapes qu'une personne fait avant la première gravure (extincteur, lunettes, arrêt d'urgence, verrouillages, réglages du contrôleur, la vérification, le cadre et une première gravure à la puissance la plus basse) ; il se contente d'afficher et ne vérifie rien.
* **Copies en grille, journal des travaux et changements du contrôleur** (`src/repeat.rs`, `src/journal.rs`, `src/grblset.rs`) : `phoenix-laser repeat` copie un dessin en grille avec un espace libre et l'écrit en SVG ou DXF, à découper comme tout autre dessin ; `phoenix-laser journal` note, seulement à la demande, le SHA-256 d'un programme, s'il passe la vérification, le matériau et qui l'a noté, et retrouve ce programme exact ; `controller --compare` énumère ce qui a changé entre deux réponses enregistrées à `$$`, les réglages du faisceau d'abord. Une ligne du journal ne prouve pas que quelque chose a été gravé, et rien n'a été essayé sur une machine. Avec `[journal] auto = on` dans les réglages (désactivé par défaut), une ligne est aussi notée automatiquement après l'écriture ou l'envoi d'un programme ; un fichier qui n'est pas un journal n'est jamais écrasé.
* **Puissance dynamique ou constante** (`src/lasermode.rs`) : `laser_mode = m4|m3` dans `[machine]`, dans un profil ou dans la fenêtre. `M4` est la valeur par défaut ; avec `M3` les programmes reçoivent des élans laser éteint, la vérification signale où la puissance constante brûle davantage, et le contrôleur doit être en mode laser (`$32=1`) dans les deux cas. Non essayé sur une machine.
* **Essais d'espacement des lignes et de largeur du faisceau** (`src/calibrate.rs`) : `phoenix-laser interval` remplit une rangée de carrés à différents espacements et `phoenix-laser kerf` découpe un rectangle en bandes dont le jeu donne la largeur du faisceau ; les deux ne sont écrits que s'ils passent la vérification, et rien n'a été brûlé.
* **À la machine et après un essai** (`src/winshop.rs`, `src/libedit.rs`) : la fenêtre lit une réponse enregistrée à `$$` et n'écrit ni n'envoie alors rien qu'elle contredit, explique les alarmes et tient les passes supplémentaires des calques ; `report --controller` dit ce que le contrôleur a répondu ou que rien n'a été lu ; `record` et `merge` enrichissent une bibliothèque de matériaux sans rien écraser sans demander ; une découpe peut être perforée (`perf_cut`, `perf_gap`) et les lignes en double coupées une fois (`merge_doubled`). L'interrupteur `s_max_mismatch_warns` (désactivé) fait d'un `$30` différent un avertissement : une puissance mal mise à l'échelle peut brûler davantage. Rien n'a été essayé sur une machine. La fenêtre peut aussi répéter le dessin en grille et écrire ses passes supplémentaires dans le fichier de réglages ; `server vector` envoie les attaches ou la perforation quand le serveur dit qu'il les accepte.
* **Autres tramages et lignes découpées deux fois** (`src/dither.rs`, `src/cut.rs`) : Jarvis, Stucki, Sierra et Burkes (aussi dans la fenêtre), et un avertissement quand des tronçons d'un calque de découpe sont dessinés deux fois. Deux trames à points groupés, `halftone` (grille carrée) et `newsprint` (tournée de 45 degrés), sont deux façons de plus, aussi dans la fenêtre ; rien n'a été gravé avec elles.
* **La courbe de tons** (`src/tone.rs`) : avant de fabriquer les points, les niveaux de gris peuvent être étirés sur toute la plage (`--auto-level`), recevoir plus ou moins de contraste et de luminosité, être courbés par un gamma ou inversés, avec une seule table de 256 entrées ; avec les valeurs par défaut l'image n'est pas modifiée du tout.
* **Un G-code vérifié :** le programme d'un dessin est vérifié ligne par ligne avant d'être livré : aucun laser allumé pendant un déplacement rapide ou sans vitesse, aucun `S` au-dessus de la pleine puissance, aucun déplacement hors du plateau, `M5` à la fin ; le fichier n'est jamais écrit sur le dessin ni sur les réglages dont il provient.
* **Projets de la suite** (`src/eh3dfile.rs`, `docs/eh3d-project.md`) : `phoenix-laser project` garde le travail dans la branche `laser/` d'un projet `.eh3d`, un seul fichier avec une branche par programme : `save` y place le dessin, les réglages, la bibliothèque de matériaux et les programmes ; `import` conserve octet pour octet un dessin d'un autre programme (LBRN2, LBRN, SVG ou DXF) avec un rapport de ce qui a été lu, de ce qui ne l'a pas été et de ce qui se perd à l'export ; `take` copie un contour ou un maillage d'une autre branche, comme `cad/`, avec l'empreinte et le format de sa source, et `list` et `open` signalent quand elle est périmée ; `open` et `extract` écrivent des fichiers sans en écraser aucun. Seule `laser/` est écrite : les autres branches, connues ou non, gardent leurs octets. Cela n'a été essayé qu'avec des projets inventés.
* **Le projet dans la fenêtre** (`src/suitewin.rs`, `eh3d_project::suiteview`, `docs/eh3d-project.md`) : Fichier > Projet de la suite (.eh3d) ouvre un projet, l'enregistre et l'enregistre sous un autre nom en gardant toutes les branches, importe un fichier en gardant l'original, prend un fichier d'une autre branche, extrait une branche et liste les branches. Ce qui est périmé ou signé reste visible ; avant d'écrire sur un projet qui n'y a pas été ouvert, sur une branche modifiée depuis sa lecture ou sur une signature, la fenêtre demande (Échap répond non et Entrée n'écrit pas). Ouvrir un projet n'assouplit jamais les limites, les verrouillages ni le serveur de ses propres réglages, et un fichier de réglages avec le jeton du serveur n'est pas mis dans un projet. La logique est testée sans écran ; aucune personne n'a essayé les entrées sur un écran. Un projet qu'un autre programme a enregistré depuis sa lecture ici n'est pas écrasé, même s'il l'a été pendant qu'une question attendait : la fenêtre le dit et propose de le relire ou d'enregistrer sous un autre nom.
* **Pièces jointes du projet** (panneau « Pièces jointes », le crate `eh3d-attachpanel` d’EH3D-COMMON) : il se trouve dans Affichage et dans Fichier > Projet de la suite, sur le projet de la fenêtre. Les fiches techniques, les manuels et tout autre fichier conservé dans le projet `.eh3d` sont listés, joints (un fichier ou seulement un lien), liés à un composant, extraits et retirés après une question, et affichés à côté de la liste (pages PDF, images, texte et texte des documents bureautiques). Les programmes, scripts, fichiers avec macros, archives compressées, HTML, SVG et types inconnus demandent confirmation avant de quitter le projet ; un programme ou un script n’est jamais ouvert, rien n’est téléchargé et un fichier de réglages avec le jeton du serveur n’est pas joint. Le paquet contient la bibliothèque PDF (PDFium) avec ses licences. Aucune personne ne l’a essayé sur un écran. Un fichier peut être déposé sur le panneau, et ses limites sont lues dans le fichier de réglages (`attachments.max_mb`, `viewer.max_*_mb`).

## 🧩 Rôle dans EH3D

EH3D-PHOENIX-LASER est un programme de l'EH3D Fabrication Suite. Il fonctionne comme bibliothèque et ligne de commande et, compilé avec `--features gui`, comme fenêtre avec l'aspect commun aux autres programmes de la suite. Il lit et écrit des fichiers simples et peut donc s'utiliser seul ou entre les autres programmes.

## 🏛️ Architecture

<p align="center">
  <img src="images/architecture.svg" alt="Architecture de EH3D-PHOENIX-LASER : qui l'utilise, ce qu'il contient et de quoi il dépend" width="100%">
</p>


Comment les parties de ce dépôt s'articulent : qui l'utilise, ce qu'il contient et de quoi il dépend. L'image est dessinée depuis `docs/architecture.json` et vérifiée avec le code.

## 🖼️ Captures d'écran

Ces images sont prises par le programme lui-même avec `--shot` (voir Démarrage rapide).

<p align="center">
  <img src="images/screens/window-vector.png" alt="Découpe d'un dessin : le trajet du laser sur la plaque des exemples, avec le tableau des calques dessous" width="100%">
</p>

<p align="center">
  <img src="images/screens/window-engrave.png" alt="Gravure d'une image : les points du dégradé des exemples colorés selon leur puissance" width="100%">
</p>

<p align="center">
  <img src="images/screens/window-run.png" alt="Le panneau de la machine : la réponse enregistrée du contrôleur, son interrupteur et la case qui explique une alarme" width="100%">
</p>

## ✨ Fonctionnalités

* **Une bibliothèque et une ligne de commande :** chaque commande de `phoenix-laser` est une fonction de la bibliothèque ; un autre programme de la suite peut l'appeler sans lancer de processus.
* **Ligne de commande stricte :** une option mal écrite (`--powr`) ou un mot en trop est une erreur qui la nomme, et non quelque chose d'ignoré ; sinon le programme ferait sa sortie avec les valeurs par défaut.
* **Tests avec entrées abîmées :** les tests fournissent aussi des fichiers vides, du bruit, des nombres énormes et des fichiers coupés, et aucun ne doit paniquer.
* **Sans deviner :** une valeur absurde est une erreur qui dit laquelle et pourquoi, jamais un résultat qui n'en a que l'air.
* **Pas de code unsafe :** `#![forbid(unsafe_code)]` dans la bibliothèque et le programme.

## 🔒 Sécurité et protection

| Menace | Défense |
|---|---|
| Un fichier abîmé, coupé ou vide | pas de panique : les tests coupent une entrée valide à chaque position et fournissent du bruit |
| Un nombre absurde (négatif, non fini, démesuré) | refusé avec une erreur qui nomme la valeur ; rien n'est arrondi en quelque chose de plausible |
| Usage non sûr de la mémoire | Rust sûr et simple avec `forbid(unsafe_code)` |
| Un dessin hostile (scripts, entités déclarées, imbrication profonde, millions de points, nombres énormes) | les scripts, les images et les liens ne sont jamais exécutés ni téléchargés ; une entité déclarée est une erreur ; la taille, la profondeur, les éléments, les formes, les points et les morceaux d'une courbe sont limités ; une forme avec un point hors limites est laissée de côté |
| Un programme qui pourrait allumer le laser sans vitesse ou au-dessus de la pleine puissance | chaque programme est vérifié ligne par ligne avant d'être livré, et celui qui échoue n'est pas écrit |
| Une puissance supérieure à ce que la machine ou le matériau doit recevoir | la limite de puissance (`max_power_percent`, `--max-power`) refuse un programme qui la dépasse avec une erreur qui nomme le calque ou l'option ; elle n'est jamais abaissée sans le dire |
| Une bibliothèque de matériaux cassée ou énorme | le fichier est limité en taille et en nombre de matériaux ; une valeur hors plage, une clé inconnue ou un nom répété est une erreur qui nomme la ligne ; la sortie n'est jamais écrite par-dessus |
| Un programme G-code venu d'ailleurs que l'on lit avant de l'exécuter | l'aperçu ne lit que du texte, avec une limite de taille, n'exécute ni ne télécharge rien, ignore les nombres absurdes et avertit d'un laser allumé pendant un déplacement rapide, d'une avance absente, d'une puissance au-dessus du plein, d'un travail hors du plateau et d'une fin absente |
| Le laser qui s'allume juste pour positionner le travail | le cadre est parcouru laser éteint (aucune puissance, broche jamais allumée) ; une puissance pilote exige `--confirm-laser-on` à chaque exécution, même si le fichier de réglages la demande, reste au plafond ou en dessous (5 % si `max_pilot_percent` n'en dit pas un autre), sous la limite de puissance et est coupée avant la fin du programme |
| Une tête envoyée dans le mauvais sens en Z par un test de mise au point | le pas de hauteur n'a pas de valeur par défaut et le test est refusé tant que la personne ne le donne pas ; le programme dit qu'il déplace Z, la course est limitée (50 mm en tout), la tête revient à la première hauteur et la puissance obéit à la limite de puissance |
| Un texte trop long, trop haut ou trop fort, ou qui graverait hors du plateau | seuls les caractères de la police sont acceptés (une lettre qu'elle n'a pas est refusée, jamais sautée), le nombre de caractères, la hauteur, la puissance et la vitesse restent entre des limites que les réglages peuvent resserrer, un travail hors du plateau est refusé au lieu d'être rogné, et le texte n'est jamais écrit dans un commentaire du programme |
| Des données qui ne tiennent pas dans le code QR, un symbole trop grand, trop dense ou trop fort, ou qui graverait hors du plateau | la version, le nombre d'octets, la taille, le nombre de déplacements de gravure, la puissance et la vitesse restent entre des limites que les réglages peuvent resserrer, et ce qui les dépasse est refusé au lieu d'être rogné ou réduit ; les données ne sont jamais écrites dans un commentaire du programme |
| Le fichier de sortie choisi sur le dessin ou sur les réglages dont il provient | refusé, dans la fenêtre et dans les commandes |
| Un programme envoyé à un serveur, un jeton qui pourrait être vu, ou une machine arrêtée puis relancée | le programme est vérifié contre les limites de la machine avant de partir et un programme qui échoue n'est pas envoyé ; le jeton n'est jamais imprimé (ni dans un message ni dans un `Debug`), vient du fichier de réglages ou de l'environnement et circule en clair sur du HTTP simple, donc pour un réseau de confiance ou un tunnel (le programme le dit quand l'adresse est publique) ; l'arrêt est l'arrêt d'urgence, qui verrouille la machine jusqu'à ce qu'un administrateur la libère, et on n'envoie aucun programme à une machine verrouillée |

**Ce qui n'est pas défendu :** un résultat produit sans erreur n'est pas un résultat vérifié. Rien ici ne connaît les limites d'une machine et le programme n'a pas eu de revue indépendante. Signalez une vulnérabilité en privé (voir [SECURITY.md](SECURITY.md)).

## 🔌 Interfaces

La bibliothèque est `eh3d_phoenix_laser` (`use eh3d_phoenix_laser::...`) ; la ligne de commande est `phoenix-laser`. Les commandes sont celles-ci ; chacune affiche son résultat sur la sortie standard et signale une erreur sur la sortie d'erreur avec un code de sortie non nul. Il n'y a pas d'accès réseau.

```text
phoenix-laser engrave IMAGE OUT.nc --width-mm 50 [--dot-mm 0.1] [--feed 3000] [--power 50] [--smax 1000]
              [--dither fs|atkinson|threshold|bayer|jarvis|stucki|sierra|burkes|halftone|newsprint] [--threshold 128] [--overscan MM|auto] [--accel 1000] [--origin X,Y] [--dry-run]
              [--gamma 1] [--contrast 0] [--brightness 0] [--invert] [--auto-level] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
              [--material NAME --materials FILE]
phoenix-laser calibrate OUT.nc --powers 20,40,60,80|20:80:20 --feeds 1000,2000,3000|1000:3000:1000 [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser calibrate OUT.nc --material NAME --materials FILE [--steps 5] [--spread 40] [--labels|--no-labels] [--label-mm 3] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser matrix OUT.lbrn2 --powers 20:80:20 --feeds 600:2400:600 [--square-mm 8] [--gap-mm 3] [--outline]
phoenix-laser ytest OUT.lbrn2
phoenix-laser presets BOOK.cfg [--lang CODE]
phoenix-laser text OUT.nc --text TEXT [--height-mm 10] [--spacing 25] [--line-spacing 50] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--align left|center|right] [--mirror] [--origin X,Y] [--bed X,Y] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser qr OUT.nc --text DATA [--ecc L|M|Q|H] [--module-mm 1] [--line-mm 0.1] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--invert] [--border-modules 0] [--overscan-mm 0] [--mirror] [--origin X,Y] [--bed X,Y] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--print] [--config FILE] [--profile NAME]
phoenix-laser barcode OUT.nc --text DATA [--module-mm 0.4] [--height-mm 10] [--line-mm 0.1] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--mirror] [--origin X,Y] [--bed X,Y] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser marks OUT.nc --size W,H [--origin X,Y] [--arm-mm 5] [--margin-mm 0] [--power 10] [--feed 1000] [--passes 1] [--centre-cross|--no-centre-cross] [--bed X,Y] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser info IMAGE
phoenix-laser cut DRAWING OUT.nc [--config FILE] [--project-layers] [--power P] [--speed MM/MIN] [--passes N] [--focus-step MM] [--kerf MM] [--kerf-side none|auto|inside|outside]
              [--tabs N] [--tab-width MM] [--smax N] [--overscan MM] [--origin X,Y] [--bed X,Y] [--max-power P] [--max-speed MM/MIN] [--profile NAME] [--material NAME --materials FILE] [--presets BOOK.cfg] [--dpi N] [--tolerance MM] [--dry-run]
              [--objects FILE] [--object ID=key:value,...] [--object-excess reject|clamp]
phoenix-laser vector DRAWING OUT.nc [the options of cut] [--angle DEG] [--spacing MM] [--cross|--no-cross]
phoenix-laser layers DRAWING [--config FILE] [--project-layers] [--dpi N] [--accel MM/S2]
phoenix-laser objects DRAWING [--config FILE] [--dpi N] [--tolerance MM]
phoenix-laser split DRAWING OUT.nc --zone W,H [--dry-run] [the options of cut]
phoenix-laser convert DRAWING OUT.svg|dxf [--config FILE] [--dpi N] [--tolerance MM]
phoenix-laser outline DRAWING OUT.svg|dxf --offset MM [--layer NAME] [--name NAME] [--outline-only] [--config FILE] [--dpi N] [--tolerance MM]
phoenix-laser repeat DRAWING OUT.svg|dxf --grid COLUMNSxROWS [--gap MM[,MM]] [--config FILE] [--dpi N] [--tolerance MM]
phoenix-laser trace IMAGE OUT.nc --width-mm W [--threshold 128] [--invert] [--simplify MM] [--min-area MM2] [--engrave] [the options of cut]
phoenix-laser materials FILE
phoenix-laser record LIBRARY --material NAME [--power P] [--speed MM/MIN] [--passes N] [--kerf MM | --gap MM [--strips 10]] [--replace] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser merge LIBRARY OTHER [--keep-mine|--take-theirs]
phoenix-laser focus OUT.nc --z-step MM [--z-start MM] [--steps 9] [--length 10] [--spacing 2] [--feed 1000] [--power 30 | --powers 10,20,30] [--smax 1000] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser frame OUT.nc --size W,H | --gcode PROGRAM.nc [--origin X,Y] [--margin MM] [--feed 3000] [--laps 1] [--bed X,Y] [--smax N]
              [--pilot P --confirm-laser-on] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser verify PROGRAM.nc [--config FILE] [--profile NAME] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--overscan-mm MM] [--accel 1000] [--expect-sha256 HASH] [--controller SETTINGS.txt] [--json]
phoenix-laser report PROGRAM.nc [--config FILE] [--profile NAME] [--lang CODE] [--material NAME --materials FILE] [--controller SETTINGS.txt]
phoenix-laser controller SETTINGS.txt [--compare OLDER.txt] [--config FILE] [--profile NAME] [--smax N] [--bed X,Y] [--lang CODE]
phoenix-laser journal add LOG PROGRAM.nc [--material NAME] [--who TEXT] [--note TEXT] [--config FILE] [--profile NAME] [--lang CODE] | list LOG | check LOG PROGRAM.nc
phoenix-laser explain ALARM:n|error:n [--lang CODE]
phoenix-laser checklist [--lang CODE]
phoenix-laser interval OUT.nc --spacings 0.08:0.2:0.02 --power P --feed MM/MIN [--square-mm 8] [--gap-mm 3] [--label-mm 2|--no-labels] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME]
phoenix-laser kerf OUT.nc --power P --feed MM/MIN [--strips 10] [--strip-mm 5] [--height-mm 20] [--passes 1] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME]
phoenix-laser kerf --gap MM [--strips 10]
phoenix-laser settings [--json]
phoenix-laser project list FILE.eh3d [--json]
phoenix-laser project save FILE.eh3d [--drawing D] [--config FILE] [--materials FILE] [--program P.nc] [--name NAME] [--id ID]
phoenix-laser project import FILE.eh3d DRAWING [--name NAME] [--id ID]
phoenix-laser project open FILE.eh3d [--into DIR] | take FILE.eh3d BRANCH NAME | extract FILE.eh3d BRANCH DIR
phoenix-laser preview PROGRAM.nc [OUT.svg] [--accel 1000] [--rapid 6000] [--smax N] [--laser-watts W] [--bed X,Y] [--width-px 900] [--config FILE] [--profile NAME]
phoenix-laser align PICTURE.pgm|png --size W,H --px-per-mm S [--origin X,Y] [--arm-mm 5] [--margin-mm 0] [--centre-cross|--no-centre-cross] [--threshold 128] [--max-shift-mm 20] [--max-angle-deg 5]
              [--config FILE] [--profile NAME] | --simulate OUT.pgm --size W,H --px-per-mm S [--shift DX,DY] [--turn DEG] [--picture-px W,H]
phoenix-laser server status|release [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server send PROGRAM.nc [--name TEXT] [--follow] | job|pause|resume|stop JOB [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server vector DRAWING.svg|dxf [--name TEXT] [--follow] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME] [--material NAME] [--power P] [--speed MM/MIN] [--passes N]
phoenix-laser server test-fire --power-percent P [--seconds S] --confirm-fire [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser [gui] [FILE]                       the window (a build with --features gui); with no arguments it opens
```

`DRAWING` est un fichier SVG ou DXF. `cut` suit les contours (ceux de l'intérieur d'abord) ; `vector` remplit les formes fermées de lignes et suit les ouvertes ; les deux prennent les réglages de chaque calque ou couleur dans `--config FILE` (voir [docs/vector-settings.md](docs/vector-settings.md)) et une option de la ligne de commande les change pour tous les calques. `layers` liste les calques d'un dessin avec ce qui serait fait de chacun. `convert` réécrit un dessin en SVG ou DXF simple (selon l'extension de la sortie, jamais par-dessus le dessin lu), pour qu'un autre programme puisse ouvrir ce que celui-ci a compris.

## ⚙️ Configuration

La gravure d'une image se règle avec des arguments de la ligne de commande (voir Interfaces) et chaque valeur par défaut est écrite dans l'aide de la commande (`phoenix-laser help`). La découpe et la gravure d'un dessin se règlent avec un fichier de réglages (`--config FILE`, ou « Charger les réglages » dans la fenêtre) : les limites des lecteurs, la façon de lire un fichier, l'ordre des découpes, la machine et, pour chaque calque ou couleur, le mode (découper, graver ou ignorer), la puissance, la vitesse, les passes, le pas de la mise au point, la largeur du faisceau et son côté, les ponts et les hachures. Chaque clé, sa valeur par défaut et sa plage sont dans [docs/vector-settings.md](docs/vector-settings.md) et un exemple est dans `examples/plate.cfg` ; une clé inconnue ou une valeur hors plage est une erreur qui nomme sa ligne. Les limites fixes du lecteur d'images sont des constantes nommées dans le code, couvertes par des tests. `phoenix-laser settings` liste chaque réglage (section, clé, type de valeur, valeur par défaut et s'il s'agit d'un réglage de sécurité) en texte, ou en JSON avec `--json`, pour qu'un autre programme le lise.

## 🚀 Démarrage rapide

Il faut une chaîne d'outils Rust stable (1.88 ou plus récente). Le dépôt EH3D-COMMON doit être cloné à côté de celui-ci : le lecteur d'images en est pris par chemin.

```bash
cargo build --release
cargo test
cargo run --release -- engrave examples/gradient.pgm examples/gradient.nc --width-mm 16 --dot-mm 0.5 --overscan auto
cargo run --release -- cut examples/plate.svg examples/plate.nc --config examples/plate.cfg
cargo run --release --features gui   # the window
cargo run --release --features gui -- --shot screen.png examples/plate.svg   # a picture of the window
```

Pour prendre une capture de la fenêtre sans l'ouvrir à la main, lancez-la avec `--shot FICHIER.png` (aussi `--size WxH`, `--theme forge|dark|light`, `--wait N`, `--window NAME`, `--lang CODE`, `--open FILE`, `--replace`) : elle s'ouvre à cette taille, enregistre le PNG, ne garde aucun réglage et se ferme toute seule (code de sortie 0 si le fichier a été écrit, 1 sinon, 2 si les arguments sont erronés). `--window NOM` montre une fenêtre du programme : `engrave`, `calibrate`, `cut`, `focus`, `frame`, `preview`, `trace`, `text`, `qr`, `marks`, `barcode` (ce mode est choisi) ou `server` (la section du serveur est ouverte), de sorte que les captures du README peuvent montrer chaque mode. `--window` accepte aussi `prepare`, `run`, `review` et `compact`, les quatre espaces de travail des panneaux.

## 🧪 Tests

La suite compte 1343 tests (`cargo test`, exécutés sous Windows et Linux dans le CI). Ils vérifient les cas normaux, les cas limites et les entrées abîmées : fichiers vides, bruit et fichiers coupés ne font jamais paniquer. Le CI exécute aussi `cargo fmt --check`, `cargo clippy` avec les avertissements comme erreurs et `python -I tools/ci_validate.py`.

## 🏗️ Compilation et publication

La version se trouve dans `Cargo.toml` et `eh3d.project.json` ; chaque version a son entrée dans [CHANGELOG.md](CHANGELOG.md). `build.bat` / `build.sh` compilent le programme, `test.bat` / `test.sh` lancent les tests et `run.bat` / `run.sh` l'exécutent avec un exemple. Les versions sont publiées sur GitHub.

**Téléchargements :** Avec chaque version de ce dépôt sont publiés des programmes prêts à l'emploi pour chaque système : Windows (64 et 32 bits), Linux (64 bits) et macOS (Apple silicon et Intel). Chaque paquet, `phoenix-laser-<version>-<système>.zip` ou `.tar.gz`, contient le programme, la licence, ce README, le journal des modifications, l'icône et les fichiers d'exemple, et vient avec son fichier `.sha256` ; la version liste aussi tous les fichiers dans `SHA256SUMS` et `build-manifest.json`. Les versions sont listées sur la page Releases du dépôt.

**Signés et vérifiables :** les paquets d'une version sont signés avec la clé de publication d'EH3D, et le fichier `.sig` de chaque paquet est publié à côté (une signature OpenSSH, espace de noms `eh3d-release`). Vérifiez un téléchargement avant de l'exécuter : comparez son SHA-256 (`sha256sum -c phoenix-laser-<version>-<système>.tar.gz.sha256`, ou `Get-FileHash` sous Windows) et vérifiez la signature avec `ssh-keygen -Y verify -f allowed_signers -I eh3d-release -n eh3d-release -s <paquet>.sig < <paquet>`, où `allowed_signers` contient la ligne `eh3d-release <type de clé> <clé publique des versions d'EH3D>`.

## 📂 Structure du dépôt

<p align="center">
  <img src="images/repository-structure.svg" alt="Structure du dépôt EH3D-PHOENIX-LASER" width="100%">
</p>

<details>
<summary>Version texte de l'arborescence</summary>

```text
EH3D-PHOENIX-LASER/
├── src/
│   ├── lib.rs                                   la bibliothèque : ce que chaque commande utilise
│   ├── main.rs                                  la ligne de commande : engrave, calibrate, cut, vector, verify, report, convert, settings et plus
│   ├── calibrate.rs                             les grilles d'essai : puissance contre avance, échelle de focale et grille d'un matériau
│   ├── cli_args.rs                              les arguments de la ligne de commande, le même fichier dans chaque petit utilitaire
│   ├── grblset.rs                               les réglages enregistrés d'un contrôleur face à la machine
│   ├── grblcodes.rs                             le sens des alarmes et erreurs de GRBL, en huit langues
│   ├── testcli.rs                               interval, kerf, controller, explain, record, merge
│   ├── repeat.rs                                un dessin copié en grille
│   ├── journal.rs                               le journal des travaux
│   ├── dither.rs                                des gris aux points : seuil, Bayer et six façons de répartir l'erreur
│   ├── materials.rs                             la bibliothèque de matériaux : puissance, vitesse, passes, tons
│   ├── commonmat.rs                             points de départ de la base commune de matériaux, tels quels
│   ├── preview.rs                               l'aperçu d'un G-code : mouvements, temps, dangers et un SVG du parcours
│   ├── tone.rs                                  la courbe de tons d'une image : niveaux, contraste, luminosité, gamma et inversion avant les points
│   ├── trace.rs                                 les contours d'une image : seuil, marching squares et anneaux simplifiés, avec limites
│   ├── text.rs                                  une ligne de texte gravée avec une police de traits propre, dans des limites
│   ├── qr.rs                                    un code QR propre, versions 1 à 4 avec correction d'erreurs, gravé en remplissant ses modules
│   ├── barcode.rs                               un code-barres Code 128 propre, gravé en remplissant ses barres de lignes
│   ├── gcode_out.rs                             la seule façon d'écrire un nombre de G-code et l'en-tête standard
│   ├── raster.rs                                la gravure ligne par ligne : des points aux déplacements, dépassement et puissance
│   ├── safety.rs                                la limite de puissance et les règles qui gardent le laser éteint pendant qu'on montre le travail
│   ├── guard.rs                                 les zones interdites du plateau et les verrouillages : ce qu'un programme ne doit pas atteindre
│   ├── server.rs                                le chemin vers le serveur EH3D : vérifier, envoyer, suivre, arrêt d'urgence
│   ├── linkpane.rs                              le panneau du serveur dans la fenêtre : les cases, la liaison et la connexion
│   ├── shot.rs                                  le mode capture de la fenêtre (--shot) : ses arguments, lus et vérifiés sans écran
│   ├── vector.rs                                un dessin lu : formes en mm, calques, limites et géométrie de base
│   ├── verify.rs                                la vérification d'un programme : son SHA-256, ce qu'il fait et un verdict face aux limites de la machine
│   ├── report.rs                                le rapport lu avant un travail, dans les huit langues
│   ├── flatten.rs                               courbes en segments droits dans une tolérance (Bézier, arcs)
│   ├── frame.rs                                 le cadre du travail (le rectangle parcouru laser éteint) et les repères de ses coins
│   ├── gate.rs                                  aucun programme refusé par la vérification n'est écrit
│   ├── register.rs                              où se trouve le travail : les repères trouvés dans une image et la caméra simulée
│   ├── svg.rs                                   le lecteur SVG : un sous-ensemble sûr, sans scripts, images ni entités
│   ├── testfiles.rs                             la matrice puissance contre vitesse et l'essai de l'axe Y, comme projets
│   ├── dxf.rs                                   le lecteur DXF : lignes, polylignes, arcs, cercles, ellipses, splines et blocs, avec unités
│   ├── eh3dfile.rs                              la branche laser d'un projet .eh3d : enregistrer, importer, prendre, ouvrir, extraire
│   ├── projcli.rs                               la commande project de la ligne de commande
│   ├── suitewin.rs                              le menu Fichier de la fenêtre pour un projet .eh3d : ouvrir, enregistrer, importer, prendre, extraire
│   ├── lbrn2.rs                                 le lecteur des projets LBRN2 : calques, formes, groupes et courbes
│   ├── lbrn2_pic.rs                             les images d'un projet LBRN2 : base64, PNG, limites, tournées comme placées
│   ├── picfmt.rs                                images dans un fichier BMP ou JPEG, et le recadrage d'une image
│   ├── libedit.rs                               résultats et autres bibliothèques dans une bibliothèque
│   ├── vartext.rs                               le texte variable : un compteur et les colonnes d'un CSV, un texte par ligne
│   ├── sublayers.rs                             passes supplémentaires sur un calque : réglages propres, limites et ordre du travail
│   ├── job.rs                                   où le travail commence, le cadre qui le montre et le temps en fourchette
│   ├── lasermode.rs                             puissance dynamique (M4) ou constante (M3), avec élans
│   ├── live.rs                                  le réglage en direct de la puissance et de la vitesse, avec quatre limites (aucune machine touchée)
│   ├── presets.rs                               préréglages de matériau : assigner (copie) ou lier (suit), avec l'avertissement des valeurs non essayées
│   ├── export.rs                                un dessin réécrit en SVG ou DXF simple
│   ├── energy.rs                                l'énergie d'une passe par millimètre ou millimètre carré, d'après la puissance optique
│   ├── offset.rs                                décaler un contour de la largeur du faisceau, vérifié arête par arête
│   ├── order.rs                                 l'ordre des découpes : lignes jointes, l'intérieur d'abord, peu de déplacement
│   ├── cut.rs                                   du dessin au G-code : découpe, ponts, hachures, passes et vérification de sécurité
│   ├── vconfig.rs                               le fichier de réglages du travail vectoriel : limites, machine et chaque calque
│   ├── contract.rs                              chaque réglage en liste : section, clé, type, valeur par défaut et s'il est de sécurité
│   ├── browse.rs                                la liste des fichiers de la fenêtre d'ouverture d'un fichier
│   ├── gui.rs                                   la fenêtre (egui, avec la fonctionnalité gui) : dessine l'état et transmet ce que fait la personne
│   ├── gui/                                     le ruban (quatre vues), les dessins de ses boutons et les fenêtres des préréglages, du réglage direct et du journal
│   ├── panels.rs                                les panneaux, espaces de travail et menus de la fenêtre en données
│   ├── lang.rs                                  les mots de la fenêtre dans les huit langues
│   ├── viewport.rs                              zoom et déplacement de l'image, en simples nombres
│   ├── window.rs                                l'état de la fenêtre sans écran : image ou dessin, réglages, calques, passes et export
│   ├── winshop.rs                               fenêtre : contrôleur, passes, résultats
│   ├── winpresets.rs                            fenêtre : le livre des préréglages et ses liens avec les calques
│   ├── winlive.rs                               fenêtre : le réglage direct de la puissance et de la vitesse, avec confirmation d'une hausse
│   └── winjournal.rs                            fenêtre : le journal des travaux, une ligne pour le programme calculé
├── tests/
│   ├── fuzz.rs                                  tests à graine fixe : fichiers abîmés, coupures et nombres étranges
│   ├── hostile.rs                               tests de fichiers hostiles et limite de temps d une lecture
│   ├── dry_run.rs                               tests de --dry-run : compte la même chose et n'écrit rien
│   ├── laser.rs                                 tests de la bibliothèque et de la ligne de commande
│   ├── laser_tools.rs                           tests des outils autour de la gravure, par la ligne de commande
│   ├── readme.rs                                tests qui exécutent ce que promettent le README et les scripts run
│   ├── strict.rs                                tests de la ligne de commande : options et mots qu'elle ne connaît pas
│   ├── vector.rs                                tests de la découpe depuis des dessins : commandes, exemples, fichiers hostiles et vérification du G-code
│   ├── lbrn2.rs                                 tests du lecteur LBRN2 sur des projets écrits ici, fichiers hostiles et fuzz
│   ├── lbrn2_more.rs                            tests des images LBRN2, de l'axe y, ellipse, polygone, ponts et fuzz
│   ├── faults.rs                                tests de ce que la vérification d'un programme refuse
│   ├── gate.rs                                  tests de la vérification faite avant d'écrire un programme
│   ├── grblset.rs                               tests des réglages du contrôleur, alarmes et erreurs
│   ├── testcuts.rs                              tests des essais d'espacement, de largeur du faisceau et du tramage
│   ├── lbrn_v1.rs                               essais de l'ancien format de projet, de ses textes et des calques d'un projet en ligne de commande
│   ├── dxf_hatch.rs                             essais des hachures et des solides d'un DXF, avec fuzz à graine fixe
│   ├── dxfdims.rs                               essais des cotes d'un DXF, ignorées et comptées
│   ├── vartext.rs                               tests du texte variable : CSV, compteurs, emplacements, séries et fuzz
│   ├── sublayers.rs                             tests des passes supplémentaires : ordre, limites, fichiers abîmés à graine fixe
│   ├── lasermode.rs                             tests de M4 et M3, des commentaires et de l'envoi
│   ├── joborigin.rs                             tests des neuf ancrages, du cadre laser éteint et du temps en fourchette
│   ├── livelimits.rs                            tests du réglage en direct : quatre limites, huit langues, graine fixe
│   ├── presets.rs                               tests des préréglages : assigner, lier, changements refusés, alternatives et série aléatoire
│   ├── presetbook.rs                            essais du livre de préréglages gardé en texte
│   ├── matrix.rs                                essais des plages de la grille d'essai et de sa matrice
│   ├── testfiles.rs                             essais des projets de matrice et d'axe Y que le programme écrit
│   ├── samples.rs                               les lecteurs sur un dossier d'échantillons, quand on en nomme un
│   ├── guard.rs                                 tests des zones, des verrouillages, des plafonds de matériau, du rapport et de la liste des réglages
│   ├── server_cli.rs                            la commande server contre un double du plugin laser
│   ├── shopfloor.rs                             tests : perforation, bibliothèques, contrôleur
│   ├── window_cli.rs                            tests qu'une compilation sans la fonctionnalité gui reste une ligne de commande
│   ├── dockwindow.rs                            tests du modèle de la fenêtre : calques d'un projet, rapport, verrouillages, disposition et matériaux
│   ├── eh3dfile.rs                              tests de la branche du projet : aller-retour, autres branches, copies périmées, fichiers abîmés
│   ├── suitewindow.rs                           tests du menu de projet de la fenêtre, sans écran
│   ├── reqs.rs                                  tests du registre des exigences
│   ├── more.rs                                  le G-code relu, les nombres et la grille
│   ├── more2.rs                                 la gravure au bord de chaque valeur
│   ├── rapid_power.rs                           aucun déplacement rapide avec une puissance réglée
│   └── winpanes.rs                              préréglages, réglage direct et journal de la fenêtre, sans écran
├── examples/
│   ├── gradient.pgm                             un exemple pour essayer le programme
│   ├── plate.svg                                une plaque avec un trou et un panneau à graver (SVG)
│   ├── plate.dxf                                la même plaque en DXF
│   ├── plate.cfg                                les réglages de ses calques : puissance, vitesse, passes, largeur du faisceau, ponts et hachures
│   ├── materials.cfg                            une bibliothèque de matériaux : bouleau et ardoise, découpe, gravure et photographies
│   ├── safety.cfg                               zones interdites et verrouillages à essayer avec verify
│   ├── materials-starter.cfg                    une bibliothèque de départ de matériaux, tous marqués comme non vérifiés
│   └── lbrn2_survey.rs                          lit tous les fichiers LBRN2 d'un dossier et dit ce qui est lu ou non
├── docs/
│   ├── architecture.json                        données de l'image d'Architecture
│   ├── NOT_YET.md                               de bonnes idées hors de cette version, avec pourquoi et quand
│   ├── REQUIREMENTS.md                          le registre des exigences : état, preuve et test de chacune
│   ├── SCOPE.md                                 à quoi il sert, ce qu'il ne fera pas et ce qu'il ne décide jamais
│   ├── STATUS.md                                ce qui existe, ce qui manque et ce qui reste ouvert
│   ├── structure.json                           données de l'image de Structure
│   ├── vector-settings.md                       le fichier de réglages du travail vectoriel, clé par clé
│   ├── materials.md                             la bibliothèque de matériaux, clé par clé
│   ├── eh3d-project.md                          le projet .eh3d et la branche laser
│   └── lbrn2.md                                 ce que lit le lecteur LBRN2, ce qu'il laisse de côté et comment il a été mesuré
├── tools/                                       contrôle de la CI et du README et outils d'images
├── images/                                      bannière, images du README et captures de la fenêtre
├── .github/                                     workflows de CI et de publication, modèles d'issues et de pull requests
├── eh3d.project.json                            manifeste : version, rôle, maturité et commande de compilation
├── Cargo.toml Cargo.lock                        le workspace et ses dépendances verrouillées
├── rust-toolchain.toml                          la toolchain Rust épinglée
├── CHANGELOG.md                                 ce qui a changé dans chaque version
├── AGENTS.md                                    les règles pour qui modifie le dépôt
├── SECURITY.md SUPPORT.md                       signaler une vulnérabilité et poser des questions
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   contribuer, code de conduite et licence
```

</details>

## 🗺️ Feuille de route et limites connues

**Limites connues aujourd'hui**

* Il n'a pas été essayé sur une machine ni avec une collection de fichiers réels et n'a pas eu de revue indépendante : rien n'a été brûlé, les vérifications lisent le programme comme du texte et le serveur est un double.
* Le lecteur de projets LBRN2 a été mesuré sur douze projets réels d'un fabricant de lasers et rien d'autre : les images dans un projet, les formes d'un type absent de ces projets, le sens de l'axe y et le coin arrondi d'un rectangle ne sont pas confirmés.
* Un dessin est lu dans un sous-ensemble sûr (pas de `use` d'un autre fichier, de texte, de dégradés ni de styles à sélecteurs ; pas de hachures, de texte ni de cotes dans un DXF) ; un contour plus étroit que le faisceau n'est pas découpé et le programme le dit ; le laser est celui d'un contrôleur GRBL avec `M4`/`M3`.
* Le code QR et le code-barres sont relus par des lecteurs propres au programme ; aucun lecteur optique n'a lu un symbole brûlé, et la fenêtre n'a pas été vue sur un écran par une personne.
* Les liens des préréglages restent en mémoire et non dans le fichier de réglages. L'ajustement en direct de la fenêtre n'atteint un travail en cours que par le serveur (`laser/adjust`, désactivé par défaut dans le serveur, essayé seulement sur le double). La grille de la fenêtre n'est pas enregistrée dans le projet.

**Ensuite**

* Une première épreuve sur un vrai laser et un vrai matériau, avec une personne à la machine et l'arrêt d'urgence à portée de main.
* Montrer la densité de puissance sur la carte avant de brûler (`layers` affiche déjà l'énergie d'une passe quand `laser_watts` est défini) et garder la puissance constante dans les angles d'une découpe.
* Voir la fenêtre sur un écran et la terminer.
* L'essayer avec de vrais dessins et avec les autres programmes de la suite.
* Les idées écartées volontairement sont dans [Pas encore](docs/NOT_YET.md).

## 🌍 Langues

Le README et les textes existent en anglais, espagnol, français, italien, allemand, chinois, japonais et portugais européen.

## 🔗 Projets liés

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON) : les crates partagés, dont le lecteur d'images
* [EH3D-STENCILCAM](https://github.com/JuanenRac/EH3D-STENCILCAM): les pochoirs de pâte à braser
* [EH3D-CAM-DEBUGGER](https://github.com/JuanenRac/EH3D-CAM-DEBUGGER): la vérification du G-code avant qu'il n'atteigne une machine
* [EH3D-TOOL-MANAGER](https://github.com/JuanenRac/EH3D-TOOL-MANAGER): le magasin d'outils partagé par les programmes CAM
* [EH3D-MOTIONCNC](https://github.com/JuanenRac/EH3D-PHOENIX-CNC): le programme de commande de machine
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): le centre qui trouve et lance les programmes de la suite

## 📚 Documentation

* [Journal des modifications](CHANGELOG.md)
* [Périmètre](docs/SCOPE.md): à quoi sert le programme, ce qu'il ne fera pas et ce qu'il ne décide jamais.
* [Exigences](docs/REQUIREMENTS.md): le registre des capacités, l'état de chacune et le test qui la montre.
* [État](docs/STATUS.md): ce qui existe, ce qui manque et ce qui reste ouvert.
* [Pas encore](docs/NOT_YET.md): de bonnes idées laissées de côté dans cette version.
* [Règles pour modifier le dépôt](AGENTS.md): les règles pour qui modifie le dépôt.
* [Données d'architecture et de structure](docs/architecture.json) : les données qui servent à dessiner les deux images.
* [Réglages du travail vectoriel](docs/vector-settings.md) : chaque clé du fichier de réglages avec sa valeur par défaut et sa plage.
* [La bibliothèque de matériaux](docs/materials.md) : chaque clé d'un matériau et la façon de l'appliquer

## 🤝 Contribuer et communauté

* Avant une pull request, lancez `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` et `python -I tools/ci_validate.py` : tout doit passer. Voir [CONTRIBUTING.md](CONTRIBUTING.md) et le [code de conduite](CODE_OF_CONDUCT.md).
* Le README existe en huit langues : un changement de texte se fait dans les huit fichiers, et les deux images sont dessinées depuis `docs/architecture.json` et `docs/structure.json` par `tools/make_architecture.py` et `tools/make_structure.py`.
* Signalez une vulnérabilité en privé : [SECURITY.md](SECURITY.md). Questions, idées et rapports : electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTEUR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENCE

Logiciel : GPL-3.0-or-later. Voir [LICENSE](LICENSE). Les conceptions matérielles de la suite utilisent la CERN OHL-S.
