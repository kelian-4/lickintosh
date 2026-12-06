# Installation et configuration

## Compiler

Prérequis : `cmake`, `ninja`, `pkg-config`, un compilateur C++ (g++, c++ ou clang++) et les
en-têtes de développement de **la version de Hyprland installée** (paquet `hyprland` et ses dépendances :
`pixman`, `libdrm`, `libinput`, `libudev`, `xkbcommon`, `wayland`, `egl`, `glesv2`, `gbm`).

```fish
cd plugin
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build
```

Le plugin est lié à la version de Hyprland : le recompiler après chaque mise à jour. Un plugin compilé
pour une autre version est refusé au chargement avec une notification.

## Charger

À chaud : `hyprctl plugin load (realpath build/lickintosh_blur.so)`.
En permanence, dans la configuration Lua : `hl.plugin.load("/chemin/vers/lickintosh_blur.so")`.
Ne jamais écraser un `.so` chargé en place : le remplacer par un renommage, puis décharger et recharger.

## Exemple minimal

Séquence vérifiée sur Hyprland (VM, rendu logiciel, moniteur `Virtual-1`). Remplace le nom du
moniteur par celui de `hyprctl monitors`.

```fish
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release; and cmake --build build
hyprctl plugin load (realpath build/lickintosh_blur.so)
cp build/blurdump /tmp/quickshell
/tmp/quickshell --output Virtual-1 --level top --frames 1 --out /tmp/scene
```

Résultat attendu, code de sortie 0 :

```
buffer idx=0 1024x640 stride=4096 fmt=XR24 mod=0x0000000000000000 flags=0
buffer idx=1 ...
buffer idx=2 ...
frame idx=0 serial=1 ... nonblack=1.0000 ...
png /tmp/scene-000.png
done frames=1 nonblack_frames=1
```

Le même binaire sous un autre nom est refusé (code 2, `DENIED unauthorized`) :

```fish
cp build/blurdump /tmp/autre; and /tmp/autre --output Virtual-1 --level top --frames 1
```

Hyprland n'envoie une image que lorsque l'écran est redessiné : sur un écran immobile, demander
plusieurs images (`--frames 5`) peut finir en délai dépassé (code 5).

## Clients autorisés

Par défaut, seuls les processus dont l'exécutable ou le `comm` est `quickshell` sont acceptés.

| Moyen | Effet |
|---|---|
| `LICKINTOSH_BLUR_ALLOW=nom1,nom2` (environnement de Hyprland) | remplace la liste par défaut |
| `hl.plugin.lickintosh_blur.allow("nom")` | ajoute un nom |
| `hl.plugin.lickintosh_blur.deny("nom")` | retire un nom |
| `hl.plugin.lickintosh_blur.status()` | décrit la liste et les flux actifs |

## Synchronisation

| Moyen | Effet |
|---|---|
| (défaut) | `glFlush`, synchronisation implicite des dmabuf |
| `LICKINTOSH_BLUR_SYNC=finish` ou `hl.plugin.lickintosh_blur.sync("finish")` | `glFinish` : attente de la fin de la copie avant `frame`, pour les pilotes sans synchronisation implicite |

## Journaux

Les messages du plugin (préfixe `[lickintosh_blur]`) n'apparaissent que si les journaux de Hyprland sont
activés :

```lua
hl.config({ debug = { disable_logs = false } })
```

## Dépannage

| Symptôme | Piste |
|---|---|
| Notification « version de Hyprland différente » | recompiler le plugin |
| `get_scene` déconnecte le client (`unauthorized`) | nom du processus absent de la liste autorisée |
| Le client reçoit `failed(unsupported)` | export dmabuf GBM impossible sur ce GPU ou pilote |
| Image noire ou en retard | essayer `sync("finish")` |
| Plantage après une mise à jour de Hyprland | plugin non recompilé |
| Rien dans les journaux | `debug:disable_logs` est vrai par défaut |
