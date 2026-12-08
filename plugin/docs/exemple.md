# Exemple : un client qui reçoit le framebuffer

Ce document construit pas à pas `client/capture.c`, un client en C qui demande au plugin la scène rendue
derrière un niveau de layer-shell et l'écrit dans un fichier PPM. Il ne dépend que de `libwayland-client`.

## Le déroulement

```
client                                    plugin (dans Hyprland)
  │── bind lickintosh_blur_manager_v1 ───▶│
  │── get_scene("eDP-1", level) ─────────▶│  crée 3 buffers dmabuf
  │◀─ buffer(index, fd, taille, format…) ─│  ×3
  │◀─ frame(index, serial, horodatage) ───│  à chaque image rendue
  │   lit le buffer `index`               │
  │── release(index) ────────────────────▶│  le buffer redevient libre
```

Le framebuffer ne transite pas par le socket : le plugin envoie un descripteur de fichier dmabuf
(`buffer`), le client le mappe ou l'importe en GPU, puis `frame` signale qu'un buffer contient une
nouvelle image.

## 1. Générer les liaisons

Le CMake du plugin le fait automatiquement. À la main :

```fish
wayland-scanner client-header protocol/lickintosh-blur-v1.xml lickintosh-blur-v1-client.h
wayland-scanner private-code protocol/lickintosh-blur-v1.xml lickintosh-blur-v1.c
```

## 2. Se connecter et lier le gestionnaire

```c
static struct lickintosh_blur_manager_v1* manager;

static void on_global(void* d, struct wl_registry* r, uint32_t name, const char* iface, uint32_t version) {
    if (!strcmp(iface, lickintosh_blur_manager_v1_interface.name))
        manager = wl_registry_bind(r, name, &lickintosh_blur_manager_v1_interface, 1);
}
static void on_global_remove(void* d, struct wl_registry* r, uint32_t name) {}
static const struct wl_registry_listener registry_listener = {on_global, on_global_remove};

struct wl_display*  display  = wl_display_connect(NULL);
struct wl_registry* registry = wl_display_get_registry(display);
wl_registry_add_listener(registry, &registry_listener, NULL);
wl_display_roundtrip(display);
```

Si `manager` est resté nul, le plugin n'est pas chargé.

## 3. Demander la scène

```c
scene = lickintosh_blur_manager_v1_get_scene(manager, "eDP-1", LICKINTOSH_BLUR_MANAGER_V1_LEVEL_TOP);
lickintosh_blur_scene_v1_add_listener(scene, &scene_listener, NULL);
```

Le nom du moniteur vient de `hyprctl monitors`. Les niveaux sont `bottom` (fond d'écran), `top` (fond,
layers bottom et fenêtres) et `overlay` (tout sauf layers overlay et popups). Le processus doit être
autorisé, sinon le compositeur le déconnecte avec l'erreur `unauthorized` (voir `CONFIGURATION.md`).

## 4. Recevoir les buffers

Le plugin annonce trois buffers. Chacun arrive avec son descripteur de fichier :

```c
struct buf {
    int      fd;
    uint32_t width, height, stride, offset;
};
static struct buf bufs[4];

static void on_buffer(void* d, struct lickintosh_blur_scene_v1* s, uint32_t index, int32_t fd, uint32_t width,
                      uint32_t height, uint32_t stride, uint32_t offset, uint32_t format, uint32_t mod_hi,
                      uint32_t mod_lo, uint32_t flags) {
    if (index >= 4) {
        close(fd);
        return;
    }
    bufs[index] = (struct buf){fd, width, height, stride, offset};
}

static void on_reset(void* d, struct lickintosh_blur_scene_v1* s) {
    for (int i = 0; i < 4; i++) {
        if (bufs[i].fd > 0)
            close(bufs[i].fd);
        bufs[i].fd = -1;
    }
}
```

`reset` annonce que les buffers vont être remplacés (changement de taille du moniteur) : il faut tout
fermer et attendre les nouveaux `buffer`.

## 5. Lire l'image à chaque `frame`

Les buffers sont linéaires, format `XRGB8888`. Le client les mappe en mémoire ; `DMA_BUF_IOCTL_SYNC`
entoure la lecture pour attendre la fin de l'écriture du GPU :

```c
static void read_frame(const struct buf* b) {
    size_t len = (size_t)b->offset + (size_t)b->stride * b->height;
    void*  map = mmap(NULL, len, PROT_READ, MAP_SHARED, b->fd, 0);

    struct dma_buf_sync sync = {.flags = DMA_BUF_SYNC_START | DMA_BUF_SYNC_READ};
    ioctl(b->fd, DMA_BUF_IOCTL_SYNC, &sync);

    for (uint32_t y = 0; y < b->height; y++) {
        const uint8_t* row = (const uint8_t*)map + b->offset + (size_t)y * b->stride;
        for (uint32_t x = 0; x < b->width; x++) {
            uint8_t blue = row[x * 4], green = row[x * 4 + 1], red = row[x * 4 + 2];
        }
    }

    sync.flags = DMA_BUF_SYNC_END | DMA_BUF_SYNC_READ;
    ioctl(b->fd, DMA_BUF_IOCTL_SYNC, &sync);
    munmap(map, len);
}

static void on_frame(void* d, struct lickintosh_blur_scene_v1* s, uint32_t index, uint32_t serial,
                     uint32_t sec_hi, uint32_t sec_lo, uint32_t nsec) {
    read_frame(&bufs[index]);
    lickintosh_blur_scene_v1_release(s, index);
}
```

`release` rend le buffer au plugin ; tant qu'il n'est pas rendu, le plugin ne l'écrase pas. Si tous les
buffers sont retenus, des images sont sautées.

Un client GPU n'utilise pas `mmap` : il importe une fois chaque descripteur en `EGLImage`
(`EGL_LINUX_DMA_BUF_EXT`, avec les champs `width`, `height`, `stride`, `offset`, `format` et le
modificateur reçus dans `buffer`), en fait une texture, puis l'échantillonne dans ses shaders.
Voir `client/blurdump.c`.

## 6. Écouter les événements

```c
static void on_failed(void* d, struct lickintosh_blur_scene_v1* s, uint32_t reason) {
    done = 1;
}

static const struct lickintosh_blur_scene_v1_listener scene_listener = {on_reset, on_buffer, on_frame, on_failed};

while (!done && wl_display_dispatch(display) != -1)
    ;
```

`failed` termine le flux : moniteur retiré, plugin déchargé, erreur GPU ou export impossible.
`done` est l'indicateur de sortie du programme.

## Compiler et lancer

Le programme complet est `client/capture.c`, compilé avec le plugin :

```fish
cd plugin
cmake -S . -B build -G Ninja; and cmake --build build
hyprctl plugin load (realpath build/lickintosh_blur.so)
cp build/capture /tmp/quickshell
/tmp/quickshell eDP-1 bottom /tmp/fond.ppm
```

Arguments : moniteur, niveau (`bottom`, `top` ou `overlay`), fichier de sortie. Le binaire porte le nom
`quickshell` parce que c'est le seul nom autorisé par défaut.
