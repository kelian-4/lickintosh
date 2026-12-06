# Analyse du code de Hyprland : ce qui est vérifié

**Référence : commit `a8a2c24c5bdcec8fc0f65eb24b2933488d90851e`** (3 nov. 2026,
« protocols/activation: send urgent-only tokens if serial is missing (#16827) »), postérieur
au tag `v0.57.0`. Le commit fait foi, pas le numéro de version ni le paquet Nix
(Nix ne gère pas les versions intermédiaires de Hyprland).
ABI chez Kelian : `a8a2c24c…_aq_0.15_hu_0.14_hg_0.5_hc_0.1_hlg_0.6` (build « dirty »).

Document historique : notes de conception prises avant l'écriture du plugin ; le fonctionnement actuel est décrit dans `ARCHITECTURE.md`.

Méthode : lecture du code uniquement. Rien n'a été compilé ni exécuté.
Tout ce qui est marqué **HYPOTHÈSE** doit être validé par un test (`TESTS.md`).

## Corrections à la note de passation

| Point de la note | Constat dans le code |
|---|---|
| Noms `primaryFB`, `mirrorFB`, `mirrorSwapFB` | Rendu refactoré : `IFramebuffer`, `CMonitorResources`, `CSceneResources`. Le flou utilise `resources()->m_blurFB` (« Monitor X blur FB »). |
| « Le buffer de flou contient la bonne scène au bon niveau » | **Faux.** `m_blurFB` est **un seul buffer par moniteur** : scène après fond d'écran + layers `bottom`, **avant** les fenêtres, floutée une fois (force 1) par `preBlurForCurrentMonitor`. Il ne contient ni fenêtres ni layers `top`/`overlay`. |
| Flou « au niveau de z-order de la surface » | Pour les surfaces au-dessus, le flou est calculé en direct depuis une capture transitoire (`beginBackdropScope` → `getWorkBuffer`), libérée juste après. Rien n'est conservé. |
| « Variantes = passes de réduction » | Ce sont des **styles de flou complets** (`eBlurType` : Dual Kawase, Frost, Ripple, Drops, Water, Fluid Jar, Prism, Heat Shimmer, Acrylic, Aurora, Haze), réglés par `decoration:blur:variant`. |
| Hooks sur `renderTextureWithBlurInternal` / `renderRectWithBlurInternal` | Ces fonctions n'existent plus. Le flou passe par `IBlurProvider::blur()` et `IHyprRenderer::blurMainFramebuffer()`. |
| Cache | Confirmé en partie : `m_blurFBDirty` / `m_blurFBShouldRender`, option `decoration:blur:new_optimizations`. Pas de rafraîchissement sans fenêtre à flouter, ni avec un client « solitaire » (`m_solitaryClient`). |

## Contraintes découvertes

1. **Le rendu est différé.** La scène est construite comme une liste d'éléments de passe
   (`addPassElement`), dessinée plus tard. Les événements `render.stage`
   (`Event::bus()->m_events.render.stage`) sont émis pendant cette construction : à ce
   moment le framebuffer **ne contient pas encore** la scène. Copier le framebuffer dans
   le gestionnaire d'étape donnerait une image vide ou périmée.
2. **HYPOTHÈSE (piste retenue)** : à l'étape voulue, ajouter un élément de passe
   personnalisé (`IPassElement`, type `EK_CUSTOM`, méthode `draw` virtuelle) qui copie le
   framebuffer courant vers une texture du plugin, dans l'ordre du rendu. À prototyper.
3. Étapes disponibles (`eRenderStage`), ordre réel dans `Renderer.cpp` :
   `RENDER_POST_WALLPAPER` → layers `bottom` → *(pré-flou)* → fenêtres →
   `RENDER_POST_WINDOWS` → layers `top` → layers `overlay` → … → `RENDER_LAST_MOMENT`.
   - derrière `bottom` : `RENDER_POST_WALLPAPER` ;
   - derrière les fenêtres : après les layers `bottom` (pas d'étape dédiée, à vérifier) ;
   - derrière `top` : `RENDER_POST_WINDOWS` ;
   - derrière `overlay` : **aucune étape entre `top` et `overlay`** ; `RENDER_LAST_MOMENT`
     est après `overlay`. Problème ouvert (hook de fonction sur `renderLayer` ou autre).
4. **Passe simplifiée et dommages partiels.** La passe ne redessine que les zones
   endommagées et écarte les éléments masqués par des surfaces opaques. Une copie peut
   donc être partielle. À tester explicitement.
5. Buffers exportables : alloués par GBM (linéaires, un plan) à partir du descripteur DRM de
   l'allocateur d'Aquamarine, importés en GL (`EGL_LINUX_DMA_BUF_EXT`) pour recevoir la copie.
   Choisi plutôt que l'export EGL de Mesa (`EGL_MESA_image_dma_buf_export`), propre à Mesa.
6. Aucun zéro-copie existant : le buffer exposé sera une copie ou une capture dédiée.

## Réponses provisoires aux questions ouvertes

1. Aucun framebuffer existant ne convient. Capturer via éléments de passe personnalisés.
   Variantes : ne pas les exposer, le client applique ses shaders sur la scène nette.
2. Un buffer par niveau (`bottom`, `top`, `overlay`) et par moniteur.
3. Protocole : à trancher après le prototype dmabuf.
4. Importeur côté client : à trancher (module C++ ou contribution Quickshell).
