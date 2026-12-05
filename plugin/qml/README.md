# Lickintosh.Blur : la scène du compositeur dans QML

Module QML natif (Qt 6, backend de rendu OpenGL) qui reçoit, depuis le plugin Hyprland
[lickintosh-plugin](https://github.com/kelian-4/lickintosh-plugin), la scène rendue derrière un niveau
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
Si le plugin ou le module manque, `components/glass/LiquidGlassBackdrop.qml` retombe sur l'ancienne chaîne.

## Compiler (fish)

```fish
cd tools/blur-qml
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build
mkdir -p ~/.local/lib/lickintosh/qml
cp -r build/qml/Lickintosh ~/.local/lib/lickintosh/qml/
```

Dépendances : Qt 6 (base, declarative), libwayland-client, EGL, `wayland-scanner`.
`tools/lickintosh-start` ajoute `~/.local/lib/lickintosh/qml` à `QML_IMPORT_PATH` s'il existe.

## Test

`tools/blur-qml/test-shell` : un panneau plein écran qui affiche la scène du niveau `bottom`.

```fish
env QML_IMPORT_PATH=(pwd)/build/qml quickshell -p test-shell
```

## Limites

- Backend de rendu OpenGL uniquement (`QSG_RHI_BACKEND=opengl`, défaut de Qt sous Linux) ; pas Vulkan.
- Synchronisation : le compositeur fait un `glFinish` avant `frame` ; le module rend un buffer après le suivant
  (pas de fence explicite).
- Vérifié uniquement en VM (Hyprland a8a2c24c, Quickshell 0.2.1, Qt 6.10, rendu logiciel llvmpipe) :
  réception des frames et affichage correct d'une scène `bottom`. Pas testé sur GPU réel ni sous NixOS.
