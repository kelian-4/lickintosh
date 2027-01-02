#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "tinyasr.h"

static void emit(tinyasr_file *f) {
    const char *piece;
    while ((piece = tinyasr_file_next(f)) != NULL)
        puts(piece);
}

static uint32_t le32(const unsigned char *p) {
    return p[0] | p[1] << 8 | p[2] << 16 | (uint32_t)p[3] << 24;
}

int main(int argc, char **argv) {
    char err[512] = "";
    unsigned char head[12], chunk[8], raw[8192];
    float pcm[4096];

    if (argc != 5) {
        fprintf(stderr, "usage: lickintosh-asr MODEL VAD LANG WAV\n");
        return 2;
    }
    FILE *wav = fopen(argv[4], "rb");
    if (!wav || fread(head, 1, 12, wav) != 12 || memcmp(head, "RIFF", 4) || memcmp(head + 8, "WAVE", 4)) {
        fprintf(stderr, "lickintosh-asr: not a WAV file: %s\n", argv[4]);
        return 1;
    }
    for (;;) {
        if (fread(chunk, 1, 8, wav) != 8) {
            fprintf(stderr, "lickintosh-asr: no audio data\n");
            return 1;
        }
        if (!memcmp(chunk, "data", 4))
            break;
        uint32_t skip = le32(chunk + 4);
        if (fseek(wav, (long)skip + (skip & 1), SEEK_CUR))
            return 1;
    }
    tinyasr_models *models = tinyasr_load_file(argv[1], argv[2], err, sizeof err);
    if (!models) {
        fprintf(stderr, "lickintosh-asr: %s\n", err);
        return 1;
    }
    long cpus = sysconf(_SC_NPROCESSORS_ONLN);
    tinyasr_set_threads(models, cpus > 4 ? 4 : cpus > 0 ? (uint32_t)cpus : 1);
    tinyasr_file *f = tinyasr_file_new(models, argv[3], 0, err, sizeof err);
    if (!f) {
        fprintf(stderr, "lickintosh-asr: %s\n", err);
        tinyasr_free(models);
        return 1;
    }
    size_t got;
    while ((got = fread(raw, 2, sizeof raw / 2, wav)) > 0) {
        for (size_t i = 0; i < got; i++)
            pcm[i] = (int16_t)(raw[2 * i] | raw[2 * i + 1] << 8) / 32768.0f;
        tinyasr_file_push(f, pcm, got);
        emit(f);
    }
    tinyasr_file_finish(f);
    emit(f);
    tinyasr_file_free(f);
    tinyasr_free(models);
    fclose(wav);
    return 0;
}
