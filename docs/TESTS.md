# Plan de tests

But : trouver les problèmes en un seul passage. Chaque test a un identifiant, une action,
un résultat attendu, et une gravité (**B** = bloquant, on ne continue pas ; **M** =
majeur, à corriger avant release ; **m** = mineur, noté).

Toutes les commandes sont en syntaxe **fish**. Référence Hyprland : commit
`a8a2c24c5bdcec8fc0f65eb24b2933488d90851e` (voir `ANALYSE-HYPRLAND.md`).

Principe : à chaque retour, Kelian lance `tests/collect-report.fish` et envoie le fichier
produit. Il contient déjà version, plugins, options, journaux et plantages. Cela évite les
questions de suivi.

---

## Phase A : avant le push (côté Claude, sans Hyprland)

Claude ne pousse sur `dev` qu'après ces vérifications, et indique dans le message de
commit et dans son compte rendu **ce qui a été vérifié et ce qui ne l'a pas été**.

| ID | Vérification | Gravité |
|---|---|---|
| A1 | `clang-format --dry-run -Werror` sur les sources du plugin | m |
| A2 | `cmake` configure sans erreur ; compilation contre les en-têtes du commit de référence si possible, sinon le dire clairement | B |
| A3 | Aucune API Hyprland utilisée qui n'existe pas au commit de référence (vérifié par `grep` dans le source cloné au commit exact) | B |
| A4 | Aucun secret (PAT, clés) dans l'arbre ni dans l'historique : `git grep -nE 'ghp_|github_pat_'` vide | B |
| A5 | Scripts fish : `fish -n` puis exécution contre un faux `hyprctl` et un faux processus Hyprland (chemins de succès et d'échec). Fait avec fish 3.7 ; la version de Kelian peut différer, d'où B1 | M |
| A6 | Chaque commit : message descriptif, auteur `claude`, aucun trailer, branche `dev` uniquement | B |
| A7 | Le plugin refuse proprement de se charger si le commit de Hyprland diffère de celui de compilation | B |
| A8 | Toute ressource GL/EGL créée a sa libération (relecture : création ↔ destruction) | M |

## Phase B : sur la machine de Kelian, avant de charger le plugin

À faire après `git pull` de `dev`. Aucun risque pour la session Hyprland.

| ID | Action | Attendu | Gravité |
|---|---|---|---|
| B1 | `for f in tests/*.fish; fish -n $f; end` | aucune sortie | M |
| B2 | `fish tests/00-precheck.fish` | tout `OK` ; sinon la ligne `FAIL` dit pourquoi | B |
| B3 | Compiler le plugin (même chaîne que celle qui produit le Hyprland de Kelian) | compilation sans erreur ni avertissement lié aux en-têtes | B |
| B4 | Le `.so` produit référence le commit `a8a2c24c…` | identique à `hyprctl version` | B |

## Phase C : chargement et déchargement

Faire une **sauvegarde de la session** avant (fermer les travaux non enregistrés).

| ID | Action | Attendu | Gravité |
|---|---|---|---|
| C1 | `hyprctl plugin load /chemin/plugin.so` | succès ; `hyprctl plugin list` le montre | B |
| C2 | `hyprctl plugin unload /chemin/plugin.so` | succès, Hyprland vivant, mêmes fenêtres | B |
| C3 | `fish tests/stress-load-unload.fish /chemin/plugin.so 30` | 30 cycles, même PID Hyprland, nombre de descripteurs de fichiers stable (±2) | B |
| C4 | Charger avec un Hyprland d'un autre commit (si dispo) | refus propre avec un message, pas de plantage | M |
| C5 | `hyprctl reload` plugin chargé | pas de plantage, pas de doublon d'état | M |
| C6 | Journal : `grep -iE 'error|warn|plugin' $XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/hyprland.log` sur `hyprland.log` | aucune erreur du plugin | M |

## Phase D : fonctionnel (avec le client de test, avant de toucher au shell)

Le client de test sera fourni dans `tests/client/` avec le plugin. Il ne dépend pas de
Quickshell.

| ID | Action | Attendu | Gravité |
|---|---|---|---|
| D1 | Le client liste les protocoles annoncés | le protocole du plugin est présent | B |
| D2 | Demander le buffer d'un moniteur | format DRM et modifier annoncés ; buffer reçu | B |
| D3 | Écrire le buffer en PNG | image non noire, non vide, de la taille du moniteur | B |
| D4 | Comparer au rendu réel avec `grim` (même scène, fond d'écran sans animation) | écart faible hors flou ; aucune fenêtre fantôme | B |
| D5 | Un buffer par niveau demandé (`bottom`, `top`, `overlay`) | `bottom` sans fenêtres ni barre ; `top` avec fenêtres sans barre ; `overlay` avec la barre `top` | B |
| D6 | **Dommages partiels** : ne bouger qu'un petit élément (curseur, horloge) puis capturer | l'image reste complète, pas de zones noires ni périmées | B |
| D7 | Déplacer une fenêtre pendant la capture, 100 captures de suite | aucune image déchirée ; l'erreur Wayland « invalid object » n'apparaît pas | B |
| D8 | Synchronisation : lire un buffer pendant que Hyprland rend | pas de lecture à moitié écrite (comparer 2 lectures successives) | M |
| D9 | Libération : le client relâche chaque buffer | le plugin réutilise ou libère ; la mémoire GPU ne croît pas | M |
| D10 | Deux moniteurs | un buffer par moniteur, bonnes dimensions et échelle | M |

## Phase E : robustesse

| ID | Scénario | Attendu | Gravité |
|---|---|---|---|
| E1 | Changer d'espace de travail 50 fois | aucun plantage, buffers cohérents | B |
| E2 | Plein écran / client « solitaire » (le pré-flou de Hyprland est alors sauté) | le buffer reste correct ou est signalé indisponible, jamais périmé en silence | B |
| E3 | Aucune fenêtre ouverte | buffer valide (fond d'écran) | M |
| E4 | `decoration:blur:enabled = false` | le plugin fonctionne quand même (il ne doit pas dépendre du flou de Hyprland) | M |
| E5 | Les 11 valeurs de `decoration:blur:variant` (0 à 10) | aucune différence dans les buffers exposés, aucun plantage | M |
| E6 | Changer la résolution, l'échelle, la rotation d'un moniteur | buffers redimensionnés, pas de plantage | B |
| E7 | Éteindre/rallumer un moniteur (DPMS), brancher/débrancher | pas de plantage, reprise normale | B |
| E8 | Tuer le client en pleine capture (`kill -9`) | Hyprland indemne, ressources libérées | B |
| E9 | Deux clients simultanés | les deux reçoivent, ou le second est refusé proprement | M |
| E10 | Mise en veille / reprise | reprise normale | M |
| E11 | Endurance 30 min avec le client qui capture en boucle | mémoire (RSS), descripteurs et mémoire GPU stables (±5 %) | M |

## Phase F : performance

| ID | Mesure | Attendu | Gravité |
|---|---|---|---|
| F1 | Intervalle entre images, 60 s sans plugin puis 60 s avec plugin inactif | écart négligeable (< 1 %) | M |
| F2 | Idem avec un client qui capture à chaque image | surcoût GPU et CPU relevé ; à comparer avec `ScreencopyView` actuel | M |
| F3 | Latence : retard du buffer par rapport à l'écran | 1 image ou moins | M |
| F4 | Sans client connecté, le plugin ne fait aucune copie GPU | surcoût nul | M |

## Phase G : sécurité

| ID | Action | Attendu | Gravité |
|---|---|---|---|
| G1 | Un client quelconque (pas le shell) demande le buffer | refusé | B |
| G2 | Client lancé depuis un bac à sable (Flatpak, si présent) | refusé | B |
| G3 | Le shell (processus autorisé) | accepté | B |
| G4 | Le contrôle est fait côté Hyprland, pas seulement côté client | oui | B |

## Phase H : repli et intégration au shell

| ID | Action | Attendu | Gravité |
|---|---|---|---|
| H1 | Plugin absent, shell lancé | le shell garde le chemin de capture actuel | B |
| H2 | Décharger le plugin pendant que le shell tourne | le shell ne plante pas, retour au repli | B |
| H3 | `glass.captureMode` désactivé (défaut) | comportement identique à v1.1 | B |
| H4 | Mise à jour de Hyprland vers un autre commit | refus de charger, shell en repli, message clair | M |
| H5 | Plus de fond d'écran visible au démarrage d'un popup de verre (le défaut actuel) | résolu | M |

## Phase I : après le push

| ID | Action | Attendu | Gravité |
|---|---|---|---|
| I1 | Nouveau clone propre de `dev` dans un autre dossier, compilation | identique à la phase B, sans fichier local manquant | B |
| I2 | `git log -1 --format='%an %ae %s'` | auteur `claude`, message descriptif | m |
| I3 | `git status` après compilation | arbre propre (binaires et build ignorés) | m |
| I4 | Si un CI existe : résultat du dernier run sur `dev` | vert ; sinon l'étape en échec est indiquée | M |
| I5 | Le commit poussé contient exactement les fichiers annoncés | `git show --stat` conforme | m |

## Critères pour dire « prêt à fusionner dans `main` »

Tous les tests **B** et **M** passent, `collect-report.fish` ne signale aucun plantage
(`hyprlandCrashReport*`), et Kelian a utilisé le shell avec le plugin chargé pendant
une session normale sans anomalie.
