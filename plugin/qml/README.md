# Lickintosh.Blur : la scène du compositeur dans QML

Module QML natif (Qt 6, backend de rendu OpenGL) qui reçoit, depuis le plugin Hyprland
du dossier parent (`plugin/`), la scène rendue derrière un niveau
de layer-shell (`bottom`, `top` ou `overlay`) et l'affiche comme texture Qt. Le shell s'en sert comme
source du flou et du verre à la place du fond d'écran + captures de fenêtres.

```qml
import Lickintosh.Blur

BlurScene {
    anchors.fill: parent
    output: "DP-1"      // nom du moniteur Hyprland
    level: "top"        // "bottom" | "top" | "overlay"
    // available, error, frames : état du flux
}
```

Le module ouvre sa propre connexion Wayland (thread dédié) : Quickshell n'a pas à connaître le protocole.
Le compositeur n'accepte que les processus autorisés (par défaut `quickshell`, voir la documentation du plugin).
Le module se reconnecte tout seul : plugin chargé après le shell, déchargé puis rechargé. Tant que la scène
n'est pas disponible, `available` est faux et `error` en donne la raison. Dans Lickintosh,
`src/components/glass/LiquidGlassBackdrop.qml` retombe alors sur l'ancienne chaîne et
`src/services/GlassSceneStatus.qml` prévient par une notification.

## Compiler et installer (fish)

```fish
cd plugin/qml
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build
sudo cmake --install build --prefix /usr    # dossier QML standard de Qt : aucun QML_IMPORT_PATH
```

Sans droits root : `-DLICKINTOSH_QML_INSTALL_DIR=$HOME/.local/lib/lickintosh/qml` à la configuration, puis
`cmake --install build` ; `src/tools/lickintosh-start` ajoute alors ce dossier à `QML_IMPORT_PATH`.
`setup.fish` fait cette installation (étape « Plugin Hyprland »).

Dépendances : Qt 6 (base, declarative), libwayland-client, EGL, `wayland-scanner`.

## Test

`plugin/qml/test-shell` : un panneau plein écran qui affiche la scène du niveau `bottom`.

```fish
env QML_IMPORT_PATH=(pwd)/build/qml quickshell -p test-shell
```

## Limites

- Backend de rendu OpenGL uniquement (`QSG_RHI_BACKEND=opengl`, défaut de Qt sous Linux) ; pas Vulkan.
- Synchronisation : le compositeur fait un `glFlush` avant `frame` (synchronisation implicite des dmabuf) ;
  le module accepte de 2 à 4 buffers et les rend dès la lecture terminée.
- Vérifié uniquement en VM (Hyprland a8a2c24c, Quickshell 0.2.1, Qt 6.10, rendu logiciel llvmpipe) :
  réception des frames et affichage correct d'une scène `bottom`. Pas testé sur GPU réel ni sous NixOS.
