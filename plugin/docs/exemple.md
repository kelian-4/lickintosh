# Exemple : un client qui affiche la scène du plugin dans une fenêtre

Voici l'exemple d'un programme en C qui demande au plugin la scène rendue derrière un niveau de layer-shell
et l'affiche dans une fenêtre. Il ne dépend que de `libwayland-client` et du protocole `xdg-shell`.

## Comment le framebuffer arrive au client

```
client                                    plugin (dans Hyprland)
  │── bind lickintosh_blur_manager_v1 ───▶│
  │── get_scene("eDP-1", niveau) ────────▶│  crée 3 buffers dmabuf
  │◀─ buffer(index, fd, taille, format…) ─│  ×3
  │◀─ frame(index, serial, horodatage) ───│  à chaque image rendue
  │   lit le buffer `index`               │
  │── release(index) ────────────────────▶│  le buffer redevient libre
```

Le framebuffer ne passe pas par le socket Wayland : le plugin envoie un descripteur de fichier (dmabuf)
dans l'événement `buffer`. Le client le mappe en mémoire, puis `frame` indique qu'un buffer contient une
nouvelle image. Ici, chaque image est copiée dans le buffer de la fenêtre.

## Étape 0 : prérequis

- Le plugin est compilé et chargé (voir `CONFIGURATION.md`) : `hyprctl plugin list` doit le montrer.
- Un compilateur C, les en-têtes de Wayland et le paquet `wayland-protocols`.
- Le nom de ton moniteur : `hyprctl monitors` (la ligne `Monitor eDP-1 …`).

## Étape 1 : créer le dossier de travail

```fish
mkdir -p ~/exemple-client
cd ~/exemple-client
cp ~/lickintosh/plugin/protocol/lickintosh-blur-v1.xml .
cp (pkg-config --variable=pkgdatadir wayland-protocols)/stable/xdg-shell/xdg-shell.xml .
```

Adapte le premier chemin si ton dépôt est ailleurs (par exemple `~/.config/lickintosh/repo/plugin/protocol/`).

## Étape 2 : générer les liaisons des protocoles

```fish
wayland-scanner client-header lickintosh-blur-v1.xml lickintosh-blur-v1-client.h
wayland-scanner private-code lickintosh-blur-v1.xml lickintosh-blur-v1.c
wayland-scanner client-header xdg-shell.xml xdg-shell-client.h
wayland-scanner private-code xdg-shell.xml xdg-shell.c
```

Tu obtiens, pour chaque protocole, un en-tête avec les fonctions à appeler et le code qui le décrit.
Ne les modifie pas.

## Étape 3 : créer `main.c`, début du fichier

Crée le fichier `main.c` (avec ton éditeur : `nano main.c`) et colle ceci. Ce sont les inclusions, la
structure qui décrit un buffer reçu du plugin, et les variables globales (objets Wayland, buffer de la fenêtre).

```c
#define _GNU_SOURCE
#include <linux/dma-buf.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>

#include "lickintosh-blur-v1-client.h"
#include "xdg-shell-client.h"

struct buf {
    int      fd;
    uint32_t width, height, stride, offset;
};

static struct wl_compositor*              compositor;
static struct wl_shm*                     shm;
static struct xdg_wm_base*                wm_base;
static struct lickintosh_blur_manager_v1* manager;
static struct lickintosh_blur_scene_v1*   scene;
static struct wl_surface*                 surface;
static struct wl_buffer*                  window_buffer;
static uint8_t*                           window_pixels;
static size_t                             window_size;
static uint32_t                           window_width, window_height;
static int                                committed;
static struct buf                         bufs[4];
static int                                running = 1;
```

## Étape 4 : afficher une image dans la fenêtre

À la suite de `main.c`, ajoute deux fonctions.

- `make_window_buffer` crée le buffer de la fenêtre, à la taille de la scène.
- `show` lit un buffer du plugin : elle le mappe en mémoire, entoure la lecture de `DMA_BUF_IOCTL_SYNC`
  (pour attendre la fin de l'écriture du GPU), copie les pixels dans le buffer de la fenêtre et valide la
  surface si l'image a changé.

```c
static void make_window_buffer(uint32_t width, uint32_t height) {
    if (window_buffer) {
        wl_buffer_destroy(window_buffer);
        munmap(window_pixels, window_size);
    }
    window_width  = width;
    window_height = height;
    window_size   = (size_t)width * height * 4;
    int fd        = memfd_create("window", 0);
    ftruncate(fd, window_size);
    window_pixels = mmap(NULL, window_size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    memset(window_pixels, 0, window_size);
    struct wl_shm_pool* pool = wl_shm_create_pool(shm, fd, window_size);
    window_buffer = wl_shm_pool_create_buffer(pool, 0, width, height, width * 4, WL_SHM_FORMAT_XRGB8888);
    wl_shm_pool_destroy(pool);
    close(fd);
}

static void show(const struct buf* b) {
    if (b->width != window_width || b->height != window_height)
        make_window_buffer(b->width, b->height);

    size_t len = (size_t)b->offset + (size_t)b->stride * b->height;
    void*  map = mmap(NULL, len, PROT_READ, MAP_SHARED, b->fd, 0);
    if (map == MAP_FAILED)
        return;

    struct dma_buf_sync sync = {.flags = DMA_BUF_SYNC_START | DMA_BUF_SYNC_READ};
    ioctl(b->fd, DMA_BUF_IOCTL_SYNC, &sync);

    int changed = 0;
    for (uint32_t y = 0; y < b->height; y++) {
        const uint8_t* src = (const uint8_t*)map + b->offset + (size_t)y * b->stride;
        uint8_t*       dst = window_pixels + (size_t)y * b->width * 4;
        if (memcmp(dst, src, (size_t)b->width * 4)) {
            memcpy(dst, src, (size_t)b->width * 4);
            changed = 1;
        }
    }

    sync.flags = DMA_BUF_SYNC_END | DMA_BUF_SYNC_READ;
    ioctl(b->fd, DMA_BUF_IOCTL_SYNC, &sync);
    munmap(map, len);

    if (changed || !committed) {
        committed = 1;
        wl_surface_attach(surface, window_buffer, 0, 0);
        wl_surface_damage_buffer(surface, 0, 0, b->width, b->height);
        wl_surface_commit(surface);
    }
}
```

## Étape 5 : réagir aux événements de la scène

Toujours à la suite : les quatre fonctions appelées par le plugin.

- `on_buffer` : le plugin annonce un buffer (index, descripteur, taille, stride). On le mémorise.
- `on_frame` : un buffer contient une image. On l'affiche, puis `release` rend le buffer au plugin.
- `on_reset` : les buffers vont changer (taille du moniteur) : on ferme les anciens.
- `on_failed` : le flux est terminé (moniteur retiré, plugin déchargé, erreur GPU).

```c
static void on_reset(void* d, struct lickintosh_blur_scene_v1* s) {
    for (int i = 0; i < 4; i++) {
        if (bufs[i].fd > 0)
            close(bufs[i].fd);
        bufs[i].fd = -1;
    }
}

static void on_buffer(void* d, struct lickintosh_blur_scene_v1* s, uint32_t index, int32_t fd, uint32_t width,
                      uint32_t height, uint32_t stride, uint32_t offset, uint32_t format, uint32_t mod_hi,
                      uint32_t mod_lo, uint32_t flags) {
    if (index >= 4) {
        close(fd);
        return;
    }
    bufs[index] = (struct buf){fd, width, height, stride, offset};
}

static void on_frame(void* d, struct lickintosh_blur_scene_v1* s, uint32_t index, uint32_t serial,
                     uint32_t sec_hi, uint32_t sec_lo, uint32_t nsec) {
    show(&bufs[index]);
    lickintosh_blur_scene_v1_release(s, index);
}

static void on_failed(void* d, struct lickintosh_blur_scene_v1* s, uint32_t reason) {
    fprintf(stderr, "scene failed: %u\n", reason);
    running = 0;
}

static const struct lickintosh_blur_scene_v1_listener scene_listener = {on_reset, on_buffer, on_frame, on_failed};
```

## Étape 6 : réagir aux événements de la fenêtre

Ensuite, les fonctions qui font vivre la fenêtre : répondre au `ping` de Hyprland, confirmer la
configuration de la surface, et quitter à la fermeture.

```c
static void on_ping(void* d, struct xdg_wm_base* base, uint32_t serial) {
    xdg_wm_base_pong(base, serial);
}

static const struct xdg_wm_base_listener wm_base_listener = {on_ping};

static void on_surface_configure(void* d, struct xdg_surface* xs, uint32_t serial) {
    xdg_surface_ack_configure(xs, serial);
}

static const struct xdg_surface_listener xdg_surface_listener = {on_surface_configure};

static void on_toplevel_configure(void* d, struct xdg_toplevel* t, int32_t w, int32_t h, struct wl_array* states) {}

static void on_toplevel_close(void* d, struct xdg_toplevel* t) {
    running = 0;
}

static const struct xdg_toplevel_listener toplevel_listener = {on_toplevel_configure, on_toplevel_close};
```

## Étape 7 : trouver les objets Wayland dans le registre

Ajoute le code qui lie `wl_compositor`, `wl_shm`, `xdg_wm_base` et le global `lickintosh_blur_manager_v1`.
Si ce dernier est absent, le plugin n'est pas chargé.

```c
static void on_global(void* d, struct wl_registry* r, uint32_t name, const char* iface, uint32_t version) {
    if (!strcmp(iface, wl_compositor_interface.name))
        compositor = wl_registry_bind(r, name, &wl_compositor_interface, 4);
    else if (!strcmp(iface, wl_shm_interface.name))
        shm = wl_registry_bind(r, name, &wl_shm_interface, 1);
    else if (!strcmp(iface, xdg_wm_base_interface.name))
        wm_base = wl_registry_bind(r, name, &xdg_wm_base_interface, 1);
    else if (!strcmp(iface, lickintosh_blur_manager_v1_interface.name))
        manager = wl_registry_bind(r, name, &lickintosh_blur_manager_v1_interface, 1);
}

static void on_global_remove(void* d, struct wl_registry* r, uint32_t name) {}

static const struct wl_registry_listener registry_listener = {on_global, on_global_remove};
```

## Étape 8 : la fonction `main`

Termine le fichier avec `main` : elle lit le moniteur et le niveau, se connecte, crée la fenêtre, appelle
`get_scene`, puis traite les événements jusqu'à la fermeture de la fenêtre.

```c
int main(int argc, char** argv) {
    if (argc != 3) {
        fprintf(stderr, "usage: %s <output> <bottom|top|overlay>\n", argv[0]);
        return 1;
    }
    uint32_t level = !strcmp(argv[2], "bottom") ? 0 : !strcmp(argv[2], "overlay") ? 2 : 1;
    memset(bufs, 0, sizeof(bufs));

    struct wl_display* display = wl_display_connect(NULL);
    if (!display) {
        fprintf(stderr, "no wayland display\n");
        return 1;
    }
    struct wl_registry* registry = wl_display_get_registry(display);
    wl_registry_add_listener(registry, &registry_listener, NULL);
    wl_display_roundtrip(display);
    if (!manager) {
        fprintf(stderr, "plugin not loaded\n");
        return 1;
    }
    if (!compositor || !shm || !wm_base) {
        fprintf(stderr, "compositor lacks wl_compositor, wl_shm or xdg_wm_base\n");
        return 1;
    }
    xdg_wm_base_add_listener(wm_base, &wm_base_listener, NULL);

    surface                       = wl_compositor_create_surface(compositor);
    struct xdg_surface*  xdg_surf = xdg_wm_base_get_xdg_surface(wm_base, surface);
    struct xdg_toplevel* toplevel = xdg_surface_get_toplevel(xdg_surf);
    xdg_surface_add_listener(xdg_surf, &xdg_surface_listener, NULL);
    xdg_toplevel_add_listener(toplevel, &toplevel_listener, NULL);
    xdg_toplevel_set_title(toplevel, "Scene du plugin");
    wl_surface_commit(surface);
    wl_display_roundtrip(display);

    scene = lickintosh_blur_manager_v1_get_scene(manager, argv[1], level);
    lickintosh_blur_scene_v1_add_listener(scene, &scene_listener, NULL);

    while (running && wl_display_dispatch(display) != -1)
        ;
    return 0;
}
```

## Vérification : ton `main.c` complet

À ce stade, ton fichier `main.c` doit ressembler à ceci :

```c
#define _GNU_SOURCE
#include <linux/dma-buf.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>

#include "lickintosh-blur-v1-client.h"
#include "xdg-shell-client.h"

struct buf {
    int      fd;
    uint32_t width, height, stride, offset;
};

static struct wl_compositor*              compositor;
static struct wl_shm*                     shm;
static struct xdg_wm_base*                wm_base;
static struct lickintosh_blur_manager_v1* manager;
static struct lickintosh_blur_scene_v1*   scene;
static struct wl_surface*                 surface;
static struct wl_buffer*                  window_buffer;
static uint8_t*                           window_pixels;
static size_t                             window_size;
static uint32_t                           window_width, window_height;
static int                                committed;
static struct buf                         bufs[4];
static int                                running = 1;

static void make_window_buffer(uint32_t width, uint32_t height) {
    if (window_buffer) {
        wl_buffer_destroy(window_buffer);
        munmap(window_pixels, window_size);
    }
    window_width  = width;
    window_height = height;
    window_size   = (size_t)width * height * 4;
    int fd        = memfd_create("window", 0);
    ftruncate(fd, window_size);
    window_pixels = mmap(NULL, window_size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    memset(window_pixels, 0, window_size);
    struct wl_shm_pool* pool = wl_shm_create_pool(shm, fd, window_size);
    window_buffer = wl_shm_pool_create_buffer(pool, 0, width, height, width * 4, WL_SHM_FORMAT_XRGB8888);
    wl_shm_pool_destroy(pool);
    close(fd);
}

static void show(const struct buf* b) {
    if (b->width != window_width || b->height != window_height)
        make_window_buffer(b->width, b->height);

    size_t len = (size_t)b->offset + (size_t)b->stride * b->height;
    void*  map = mmap(NULL, len, PROT_READ, MAP_SHARED, b->fd, 0);
    if (map == MAP_FAILED)
        return;

    struct dma_buf_sync sync = {.flags = DMA_BUF_SYNC_START | DMA_BUF_SYNC_READ};
    ioctl(b->fd, DMA_BUF_IOCTL_SYNC, &sync);

    int changed = 0;
    for (uint32_t y = 0; y < b->height; y++) {
        const uint8_t* src = (const uint8_t*)map + b->offset + (size_t)y * b->stride;
        uint8_t*       dst = window_pixels + (size_t)y * b->width * 4;
        if (memcmp(dst, src, (size_t)b->width * 4)) {
            memcpy(dst, src, (size_t)b->width * 4);
            changed = 1;
        }
    }

    sync.flags = DMA_BUF_SYNC_END | DMA_BUF_SYNC_READ;
    ioctl(b->fd, DMA_BUF_IOCTL_SYNC, &sync);
    munmap(map, len);

    if (changed || !committed) {
        committed = 1;
        wl_surface_attach(surface, window_buffer, 0, 0);
        wl_surface_damage_buffer(surface, 0, 0, b->width, b->height);
        wl_surface_commit(surface);
    }
}

static void on_reset(void* d, struct lickintosh_blur_scene_v1* s) {
    for (int i = 0; i < 4; i++) {
        if (bufs[i].fd > 0)
            close(bufs[i].fd);
        bufs[i].fd = -1;
    }
}

static void on_buffer(void* d, struct lickintosh_blur_scene_v1* s, uint32_t index, int32_t fd, uint32_t width,
                      uint32_t height, uint32_t stride, uint32_t offset, uint32_t format, uint32_t mod_hi,
                      uint32_t mod_lo, uint32_t flags) {
    if (index >= 4) {
        close(fd);
        return;
    }
    bufs[index] = (struct buf){fd, width, height, stride, offset};
}

static void on_frame(void* d, struct lickintosh_blur_scene_v1* s, uint32_t index, uint32_t serial,
                     uint32_t sec_hi, uint32_t sec_lo, uint32_t nsec) {
    show(&bufs[index]);
    lickintosh_blur_scene_v1_release(s, index);
}

static void on_failed(void* d, struct lickintosh_blur_scene_v1* s, uint32_t reason) {
    fprintf(stderr, "scene failed: %u\n", reason);
    running = 0;
}

static const struct lickintosh_blur_scene_v1_listener scene_listener = {on_reset, on_buffer, on_frame, on_failed};

static void on_ping(void* d, struct xdg_wm_base* base, uint32_t serial) {
    xdg_wm_base_pong(base, serial);
}

static const struct xdg_wm_base_listener wm_base_listener = {on_ping};

static void on_surface_configure(void* d, struct xdg_surface* xs, uint32_t serial) {
    xdg_surface_ack_configure(xs, serial);
}

static const struct xdg_surface_listener xdg_surface_listener = {on_surface_configure};

static void on_toplevel_configure(void* d, struct xdg_toplevel* t, int32_t w, int32_t h, struct wl_array* states) {}

static void on_toplevel_close(void* d, struct xdg_toplevel* t) {
    running = 0;
}

static const struct xdg_toplevel_listener toplevel_listener = {on_toplevel_configure, on_toplevel_close};

static void on_global(void* d, struct wl_registry* r, uint32_t name, const char* iface, uint32_t version) {
    if (!strcmp(iface, wl_compositor_interface.name))
        compositor = wl_registry_bind(r, name, &wl_compositor_interface, 4);
    else if (!strcmp(iface, wl_shm_interface.name))
        shm = wl_registry_bind(r, name, &wl_shm_interface, 1);
    else if (!strcmp(iface, xdg_wm_base_interface.name))
        wm_base = wl_registry_bind(r, name, &xdg_wm_base_interface, 1);
    else if (!strcmp(iface, lickintosh_blur_manager_v1_interface.name))
        manager = wl_registry_bind(r, name, &lickintosh_blur_manager_v1_interface, 1);
}

static void on_global_remove(void* d, struct wl_registry* r, uint32_t name) {}

static const struct wl_registry_listener registry_listener = {on_global, on_global_remove};

int main(int argc, char** argv) {
    if (argc != 3) {
        fprintf(stderr, "usage: %s <output> <bottom|top|overlay>\n", argv[0]);
        return 1;
    }
    uint32_t level = !strcmp(argv[2], "bottom") ? 0 : !strcmp(argv[2], "overlay") ? 2 : 1;
    memset(bufs, 0, sizeof(bufs));

    struct wl_display* display = wl_display_connect(NULL);
    if (!display) {
        fprintf(stderr, "no wayland display\n");
        return 1;
    }
    struct wl_registry* registry = wl_display_get_registry(display);
    wl_registry_add_listener(registry, &registry_listener, NULL);
    wl_display_roundtrip(display);
    if (!manager) {
        fprintf(stderr, "plugin not loaded\n");
        return 1;
    }
    if (!compositor || !shm || !wm_base) {
        fprintf(stderr, "compositor lacks wl_compositor, wl_shm or xdg_wm_base\n");
        return 1;
    }
    xdg_wm_base_add_listener(wm_base, &wm_base_listener, NULL);

    surface                       = wl_compositor_create_surface(compositor);
    struct xdg_surface*  xdg_surf = xdg_wm_base_get_xdg_surface(wm_base, surface);
    struct xdg_toplevel* toplevel = xdg_surface_get_toplevel(xdg_surf);
    xdg_surface_add_listener(xdg_surf, &xdg_surface_listener, NULL);
    xdg_toplevel_add_listener(toplevel, &toplevel_listener, NULL);
    xdg_toplevel_set_title(toplevel, "Scene du plugin");
    wl_surface_commit(surface);
    wl_display_roundtrip(display);

    scene = lickintosh_blur_manager_v1_get_scene(manager, argv[1], level);
    lickintosh_blur_scene_v1_add_listener(scene, &scene_listener, NULL);

    while (running && wl_display_dispatch(display) != -1)
        ;
    return 0;
}
```

## Étape 9 : compiler

```fish
cc -o capture main.c lickintosh-blur-v1.c xdg-shell.c (pkg-config --cflags --libs wayland-client | string split " ")
```

## Étape 10 : lancer

Le plugin n'accepte par défaut que les processus nommés `quickshell` : on copie le binaire sous ce nom.

```fish
cp capture /tmp/quickshell
/tmp/quickshell eDP-1 bottom
```

Remplace `eDP-1` par ton moniteur. Une fenêtre « Scène du plugin » s'ouvre et affiche le fond d'écran, sans
fenêtres ni barres : c'est le niveau `bottom`. Ferme la fenêtre ou fais Ctrl+C pour quitter.

## Étape 11 : essayer les autres niveaux

```fish
/tmp/quickshell eDP-1 top
```

Avec `top`, la fenêtre montre le fond et les autres fenêtres. Déplace une fenêtre derrière : l'image se
met à jour. Avec `overlay`, elle montre tout sauf les layers overlay.

## Pour aller plus loin

- Autoriser un autre nom de programme : `CONFIGURATION.md`.
- Importer le buffer en texture GPU plutôt que de le copier en mémoire : `client/blurdump.c`.
- Le contrat complet du protocole : `PROTOCOLE.md`.
