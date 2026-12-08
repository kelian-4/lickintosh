# Exemple pas à pas : un client qui reçoit le framebuffer

On écrit un programme en C, `capture`, qui demande au plugin la scène rendue derrière un niveau de
layer-shell et l'enregistre dans une image. À la fin, tu as un fichier `/tmp/fond.ppm` contenant ce que
voit le plugin. Seule `libwayland-client` est nécessaire.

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
nouvelle image.

## Étape 0 : prérequis

- Le plugin est compilé et chargé (voir `CONFIGURATION.md`) : `hyprctl plugin list` doit le montrer.
- Les en-têtes de développement de Wayland et un compilateur C sont installés (`pkg-config --exists wayland-client` ne doit rien afficher).
- Le nom de ton moniteur : `hyprctl monitors` (la ligne `Monitor eDP-1 …`).

## Étape 1 : créer le dossier de travail

```fish
mkdir -p ~/exemple-client
cd ~/exemple-client
cp ~/lickintosh/plugin/protocol/lickintosh-blur-v1.xml .
```

Adapte le chemin si ton dépôt est ailleurs (par exemple `~/.config/lickintosh/repo/plugin/protocol/`).

## Étape 2 : générer les liaisons du protocole

```fish
wayland-scanner client-header lickintosh-blur-v1.xml lickintosh-blur-v1-client.h
wayland-scanner private-code lickintosh-blur-v1.xml lickintosh-blur-v1.c
```

Tu obtiens deux fichiers : l'en-tête avec les fonctions à appeler, et le code qui décrit le protocole.
Ne les modifie pas.

## Étape 3 : créer `main.c`, début du fichier

Crée le fichier `main.c` (avec ton éditeur : `nano main.c`) et colle ceci. Ce sont les inclusions, la
structure qui décrit un buffer reçu du plugin, et quelques variables globales.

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

struct buf {
    int      fd;
    uint32_t width, height, stride, offset;
};

static struct lickintosh_blur_manager_v1* manager;
static struct lickintosh_blur_scene_v1*   scene;
static struct buf                         bufs[4];
static const char*                        out_path;
static int                                done;
```

## Étape 4 : lire une image

À la suite de `main.c`, ajoute la fonction qui lit un buffer. Elle mappe le descripteur en mémoire,
entoure la lecture de `DMA_BUF_IOCTL_SYNC` (pour attendre la fin de l'écriture du GPU) et écrit le résultat
en PPM. Les pixels sont en `XRGB8888` : les octets sont dans l'ordre bleu, vert, rouge, inutilisé.

```c
static void save_ppm(const struct buf* b) {
    size_t len  = (size_t)b->offset + (size_t)b->stride * b->height;
    void*  map  = mmap(NULL, len, PROT_READ, MAP_SHARED, b->fd, 0);
    if (map == MAP_FAILED) {
        perror("mmap");
        done = 2;
        return;
    }
    struct dma_buf_sync sync = {.flags = DMA_BUF_SYNC_START | DMA_BUF_SYNC_READ};
    ioctl(b->fd, DMA_BUF_IOCTL_SYNC, &sync);

    FILE* f = fopen(out_path, "wb");
    if (!f) {
        perror("fopen");
        done = 2;
    } else {
        fprintf(f, "P6\n%u %u\n255\n", b->width, b->height);
        for (uint32_t y = 0; y < b->height; y++) {
            const uint8_t* row = (const uint8_t*)map + b->offset + (size_t)y * b->stride;
            for (uint32_t x = 0; x < b->width; x++) {
                uint8_t px[3] = {row[x * 4 + 2], row[x * 4 + 1], row[x * 4]};
                fwrite(px, 1, 3, f);
            }
        }
        fclose(f);
        done = 1;
    }

    sync.flags = DMA_BUF_SYNC_END | DMA_BUF_SYNC_READ;
    ioctl(b->fd, DMA_BUF_IOCTL_SYNC, &sync);
    munmap(map, len);
}
```

## Étape 5 : réagir aux événements de la scène

Toujours à la suite : les quatre fonctions appelées par le plugin.

- `on_buffer` : le plugin annonce un buffer (index, descripteur, taille, stride). On le mémorise.
- `on_frame` : un buffer contient une image. On la lit, puis on appelle `release` pour rendre le buffer.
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
    if (!done)
        save_ppm(&bufs[index]);
    lickintosh_blur_scene_v1_release(s, index);
}

static void on_failed(void* d, struct lickintosh_blur_scene_v1* s, uint32_t reason) {
    fprintf(stderr, "scene failed: %u\n", reason);
    done = 2;
}

static const struct lickintosh_blur_scene_v1_listener scene_listener = {on_reset, on_buffer, on_frame, on_failed};
```

## Étape 6 : trouver le plugin dans le registre Wayland

Ajoute ensuite le code qui cherche le global `lickintosh_blur_manager_v1`. S'il est absent, le plugin n'est
pas chargé.

```c
static void on_global(void* d, struct wl_registry* r, uint32_t name, const char* iface, uint32_t version) {
    if (!strcmp(iface, lickintosh_blur_manager_v1_interface.name))
        manager = wl_registry_bind(r, name, &lickintosh_blur_manager_v1_interface, 1);
}

static void on_global_remove(void* d, struct wl_registry* r, uint32_t name) {}

static const struct wl_registry_listener registry_listener = {on_global, on_global_remove};
```

## Étape 7 : la fonction `main`

Enfin, termine le fichier avec `main` : elle lit les arguments (moniteur, niveau, fichier de sortie), se
connecte, lie le gestionnaire, appelle `get_scene`, puis traite les événements jusqu'à la première image.

```c
int main(int argc, char** argv) {
    if (argc != 4) {
        fprintf(stderr, "usage: %s <output> <bottom|top|overlay> <file.ppm>\n", argv[0]);
        return 1;
    }
    uint32_t level = !strcmp(argv[2], "bottom") ? 0 : !strcmp(argv[2], "overlay") ? 2 : 1;
    out_path       = argv[3];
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

    scene = lickintosh_blur_manager_v1_get_scene(manager, argv[1], level);
    lickintosh_blur_scene_v1_add_listener(scene, &scene_listener, NULL);

    while (!done && wl_display_dispatch(display) != -1)
        ;
    return done == 1 ? 0 : 2;
}
```

## Étape 8 : compiler

```fish
cc -o capture main.c lickintosh-blur-v1.c (pkg-config --cflags --libs wayland-client)
```

## Étape 9 : lancer

Le plugin n'accepte par défaut que les processus nommés `quickshell` : on copie le binaire sous ce nom.

```fish
cp capture /tmp/quickshell
/tmp/quickshell eDP-1 bottom /tmp/fond.ppm
echo $status
```

Remplace `eDP-1` par ton moniteur. Le niveau est `bottom` (fond d'écran seul), `top` (fond
et fenêtres) ou `overlay` (tout sauf les layers overlay). `echo $status` doit afficher `0`.

## Étape 10 : voir le résultat

```fish
magick /tmp/fond.ppm /tmp/fond.png
```

Ou ouvre `/tmp/fond.ppm` directement dans un visionneur d'images qui lit le PPM (GIMP, `imv`, `feh`).

## Pour aller plus loin

- Autoriser un autre nom de programme : `CONFIGURATION.md`.
- Importer le buffer en texture GPU plutôt que de le copier en mémoire : `client/blurdump.c`.
- Le contrat complet du protocole : `PROTOCOLE.md`.
