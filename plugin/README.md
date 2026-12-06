# lickintosh-plugin

Plugin Hyprland (0.57+) qui expose à des clients autorisés la scène rendue **derrière** un niveau de
layer-shell (`bottom`, `top` ou `overlay`), sous forme de dmabuf, via un protocole Wayland maison
(`lickintosh_blur_v1`). Le client applique ses propres shaders (flou, verre…) : le plugin ne dessine
aucun effet et ne connaît aucun shell en particulier. Il peut être repris tel quel dans un autre projet.

Ce dossier fait partie du dépôt Lickintosh mais n'en dépend pas.

| Dossier | Contenu |
|---|---|
| `src/` | le plugin (C++, `lickintosh_blur.so`) |
| `protocol/` | le protocole Wayland (`lickintosh-blur-v1.xml`), source unique |
| `client/` | `blurdump`, client de test en C (capture une image ou une série, sans Qt) |
| `qml/` | module QML `Lickintosh.Blur` : client prêt à l'emploi pour Quickshell/Qt (voir `qml/README.md`) |
| `docs/` | voir ci-dessous |
| `tests/` | scripts fish (`00-precheck`, `stress-load-unload`, `collect-report`) |

## Documentation

| Document | Contenu |
|---|---|
| `docs/ARCHITECTURE.md` | fonctionnement interne : points de capture, buffers, synchronisation, cycle de vie |
| `docs/PROTOCOLE.md` | le contrat du protocole (événements, niveaux, formats, sécurité) |
| `docs/CLIENT.md` | écrire un client, étape par étape |
| `docs/CONFIGURATION.md` | compilation, chargement, liste des clients, journaux, dépannage |
| `docs/TESTS.md` | plan de tests |
| `docs/ANALYSE-HYPRLAND.md` | notes d'analyse du code de Hyprland (historique de conception) |

## Compiler (fish)

Il faut les en-têtes de la version de Hyprland utilisée : le plugin est lié à sa version (ABI) et se
recompile après chaque mise à jour de Hyprland.

```fish
cd plugin
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build
hyprctl plugin load (realpath build/lickintosh_blur.so)
```

Ou, dans une config Hyprland en Lua : `hl.plugin.load("/chemin/vers/lickintosh_blur.so")`.

## Utilisation

- Clients autorisés : par défaut les processus nommés `quickshell` ; variable d'environnement
  `LICKINTOSH_BLUR_ALLOW=nom1,nom2` ou, en Lua, `hl.plugin.lickintosh_blur.allow("nom")` / `deny` / `status`.
- Les messages du plugin n'apparaissent dans le journal de Hyprland que si `debug:disable_logs = false`.
- Synchronisation : `glFlush` + synchronisation implicite des dmabuf ; `LICKINTOSH_BLUR_SYNC=finish`
  (ou `hl.plugin.lickintosh_blur.sync("finish")`) force un `glFinish` pour les pilotes qui l'exigent.
- Trois buffers sont annoncés ; un client en accepte de 2 à 4 et doit les rendre dès qu'il les a lus.

Le contrat complet (événements, buffers, formats, `y_inverted`) est dans `docs/PROTOCOLE.md`.

## Test rapide

```fish
cmake -S . -B build -G Ninja; and cmake --build build
cp build/blurdump /tmp/quickshell      # nom autorisé par défaut
/tmp/quickshell --output eDP-1 --level top --frames 1 --out /tmp/scene
```

Codes de sortie : 0 ok, 1 erreur, 2 client non autorisé, 3 scène terminée, 4 image noire, 5 délai dépassé.
