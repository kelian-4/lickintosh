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

static void on_global(void* d, struct wl_registry* r, uint32_t name, const char* iface, uint32_t version) {
    if (!strcmp(iface, lickintosh_blur_manager_v1_interface.name))
        manager = wl_registry_bind(r, name, &lickintosh_blur_manager_v1_interface, 1);
}

static void on_global_remove(void* d, struct wl_registry* r, uint32_t name) {}

static const struct wl_registry_listener registry_listener = {on_global, on_global_remove};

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
