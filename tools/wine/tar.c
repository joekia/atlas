/* A stand-in for the tar.exe that Windows brings and Wine does not: tar -xf new.zip ATLAS.exe. It reads only what update.py
 * packs, a file that is not squeezed. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>

int main(int count, char **words) {
    unsigned char head[30];
    char name[260] = "";
    if (count != 4 || strcmp(words[1], "-xf")) return fputs("tar: asked for something else than expected\n", stderr), 2;
    FILE *pack = fopen(words[2], "rb");
    if (!pack || fread(head, 1, 30, pack) != 30 || memcmp(head, "PK\3\4", 4) || head[8] || head[9]) return fputs("tar: not a zip that this reads\n", stderr), 1;
    uint32_t left = head[18] | head[19] << 8 | head[20] << 16 | (uint32_t)head[21] << 24;
    size_t named = head[26] | head[27] << 8;
    if (named >= sizeof name || fread(name, 1, named, pack) != named || strcmp(name, words[3])) return fputs("tar: Not found in archive\n", stderr), 1;
    fseek(pack, head[28] | head[29] << 8, SEEK_CUR);
    FILE *out = fopen(words[3], "wb");
    static char held[1 << 16];
    while (left) {
        size_t some = fread(held, 1, left < sizeof held ? left : sizeof held, pack);
        if (!some || !out || fwrite(held, 1, some, out) != some) return fputs("tar: could not write\n", stderr), 1;
        left -= some;
    }
    return fclose(out) != 0;
}
